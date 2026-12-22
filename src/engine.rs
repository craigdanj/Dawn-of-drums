//! One audio owner: Ichos sample voices, EQ, compression, room and limiting.
//! Prepared schedules cross bounded SPSC queues; retired schedules are freed by UI.
use crate::{
    content::{decode, Content, Sample},
    model::*,
    Result,
};
use base64::Engine as _;
use ichos::dsp::{Compressor, EqBand, EqShape, Limiter, Reverb};
use ichos::sampler::{
    player::{Bank, Region, Sampler},
    SampleData,
};
use ichos::{Event, EventKind};
use std::sync::{
    atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
    Arc,
};

/// The block size offline renders use, and the most frames `process` takes at once.
pub const BLOCK: usize = 512;
/// Voices per articulation.
const VOICES: usize = 16;
/// Events one articulation can take per block.
const LANE_EVENTS: usize = 1024;
/// The limiter's look-ahead.
const LOOKAHEAD_MS: f32 = 1.0;

#[derive(Clone, Copy)]
pub struct Trigger {
    pub lane: usize,
    pub velocity: u8,
}
#[derive(Clone, Copy)]
pub struct RecordedHit {
    pub step: f64,
    pub lane: usize,
    pub velocity: u8,
}
pub struct Shared {
    pub running: AtomicBool,
    pub restart: AtomicBool,
    pub panic: AtomicBool,
    pub record: AtomicBool,
    pub position: AtomicU64,
    pub cycle: AtomicU64,
    pub peaks: [AtomicU32; CHANNELS],
    pub peak: AtomicU32,
    pub dropped: AtomicU64,
    pub voices: AtomicU64,
}
impl Default for Shared {
    fn default() -> Self {
        Self {
            running: AtomicBool::new(false),
            restart: AtomicBool::new(false),
            panic: AtomicBool::new(false),
            record: AtomicBool::new(false),
            position: AtomicU64::new(0),
            cycle: AtomicU64::new(0),
            peaks: std::array::from_fn(|_| AtomicU32::new(0)),
            peak: AtomicU32::new(0),
            dropped: AtomicU64::new(0),
            voices: AtomicU64::new(0),
        }
    }
}
pub struct Control {
    pub shared: Arc<Shared>,
    schedule: rtrb::Producer<Box<Schedule>>,
    retired: rtrb::Consumer<Box<Schedule>>,
    triggers: rtrb::Producer<Trigger>,
    pub recorded: rtrb::Consumer<RecordedHit>,
}
impl Control {
    pub fn collect(&mut self) {
        while self.retired.pop().is_ok() {}
    }
    pub fn publish(&mut self, s: Box<Schedule>) -> bool {
        self.collect();
        self.schedule.push(s).is_ok()
    }
    pub fn trigger(&mut self, lane: usize, velocity: u8) -> bool {
        self.triggers.push(Trigger { lane, velocity }).is_ok()
    }
    pub fn play(&self) {
        self.shared.running.store(true, Ordering::Release);
    }
    pub fn stop(&self) {
        self.shared.running.store(false, Ordering::Release);
        self.shared.panic.store(true, Ordering::Release);
        self.shared.restart.store(true, Ordering::Release);
    }
}

/// What happens to one articulation at a frame of the block.
#[derive(Clone, Copy)]
enum LaneEvent {
    /// Release the gated voices (hats and cymbals choke).
    Choke,
    Hit {
        key: u8,
        velocity: u8,
    },
}
struct LaneVoice {
    sampler: Sampler,
    events: Vec<(usize, LaneEvent)>,
    channel: usize,
}
struct ChannelFx {
    /// High-pass, low shelf, mid bell, high shelf; one set per side.
    eq: [[EqBand; 4]; 2],
    compressor: Compressor,
    gain: f32,
    pan: f32,
}
pub struct DrumProcessor {
    lanes: Vec<LaneVoice>,
    channels: Vec<ChannelFx>,
    schedule: Box<Schedule>,
    incoming: rtrb::Consumer<Box<Schedule>>,
    retired: rtrb::Producer<Box<Schedule>>,
    triggers: rtrb::Consumer<Trigger>,
    recorded: rtrb::Producer<RecordedHit>,
    pub shared: Arc<Shared>,
    /// Each mixer channel's stereo bus, and each articulation's voices before it.
    scratch: Vec<[Vec<f32>; 2]>,
    lane_pcm: [Vec<f32>; 2],
    room: Reverb,
    parallel: Compressor,
    limiter: Limiter,
    room_pcm: [Vec<f32>; 2],
    parallel_pcm: [Vec<f32>; 2],
    sample_rate: f64,
    max_block: usize,
    position: u64,
    cycle: u64,
    master_gain: f32,
    room_return: f32,
    parallel_return: f32,
    pedal: Option<u8>,
    prepared_project: Project,
}
impl DrumProcessor {
    pub fn new(content: Arc<Content>, project: &Project) -> Result<(Self, Control)> {
        let schedule = Schedule::build(project, &content)?;
        let (sp, sc) = rtrb::RingBuffer::new(4);
        let (rp, rc) = rtrb::RingBuffer::new(8);
        let (tp, tc) = rtrb::RingBuffer::new(256);
        let (ip, ic) = rtrb::RingBuffer::new(2048);
        let shared = Arc::new(Shared::default());
        let mut lanes = Vec::new();
        for (i, lane) in content.library.lanes.iter().enumerate() {
            let ch = content.channel_index(i);
            let strip = project.channels[ch];
            let mut samples = Vec::new();
            let mut regions = Vec::new();
            if !project.custom[i].is_empty() {
                let mut layers = project.custom[i].clone();
                layers.sort_by_key(|s| s.velocity);
                for item in &layers {
                    let bytes = base64::prelude::BASE64_STANDARD.decode(&item.data)?;
                    let sample = decode(&bytes)?;
                    let low = layers
                        .iter()
                        .filter(|s| s.velocity < item.velocity)
                        .map(|s| s.velocity)
                        .max()
                        .map_or(1, |v| v + 1);
                    let high = if item.velocity == layers.last().unwrap().velocity {
                        127
                    } else {
                        item.velocity
                    };
                    let n = samples.len();
                    samples.push(prepare_sample(&sample, strip));
                    regions.push(Region::new(n, 60).velocities(low, high));
                }
            } else {
                for (variant, v) in lane.variants.iter().enumerate() {
                    let mut low = 1;
                    for (high, group) in &v.groups {
                        for source in &content.groups[group] {
                            let n = samples.len();
                            samples.push(prepare_sample(source, strip));
                            regions.push(
                                Region::new(n, 60 + variant as u8)
                                    .velocities(low, *high)
                                    .round_robin(variant as u16),
                            );
                        }
                        low = high.saturating_add(1);
                    }
                }
            }
            // Hats/cymbals are gated so short release events can choke them.
            if (4..=7).contains(&i) || i >= 10 {
                regions = regions.into_iter().map(Region::gated).collect();
            }
            let bank = Bank::new(samples, regions);
            if bank.bytes() > 256 * 1024 * 1024 {
                return Err(format!("Articulation {} exceeds 256 MiB", lane.name).into());
            }
            let mut sampler = Sampler::new(Arc::new(bank), VOICES);
            sampler.set_envelope(0., 5.);
            lanes.push(LaneVoice {
                sampler,
                events: Vec::with_capacity(LANE_EVENTS),
                channel: ch,
            });
        }
        let channels = project
            .channels
            .iter()
            .map(|s| {
                let audible = !s.mute && (!project.channels.iter().any(|c| c.solo) || s.solo);
                ChannelFx {
                    eq: Default::default(),
                    compressor: Compressor::new(48_000., 2, 0.),
                    gain: if audible { s.volume } else { 0. },
                    pan: s.pan,
                }
            })
            .collect();
        let control = Control {
            shared: shared.clone(),
            schedule: sp,
            retired: rc,
            triggers: tp,
            recorded: ic,
        };
        let mut room = Reverb::default();
        room.set(project.room_decay.clamp(0.1, 15.), 1., 6000., 15., 0.7, 0.3)?;
        let processor = Self {
            lanes,
            channels,
            schedule,
            incoming: sc,
            retired: rp,
            triggers: tc,
            recorded: ip,
            shared,
            scratch: vec![[vec![], vec![]]; CHANNELS],
            lane_pcm: [vec![], vec![]],
            room,
            parallel: Compressor::new(48_000., 2, 0.),
            limiter: Limiter::new(48_000., 2, LOOKAHEAD_MS),
            room_pcm: [vec![], vec![]],
            parallel_pcm: [vec![], vec![]],
            sample_rate: 0.,
            max_block: 0,
            position: 0,
            cycle: 0,
            master_gain: project.master,
            room_return: project.room,
            parallel_return: project.parallel,
            pedal: None,
            prepared_project: project.clone(),
        };
        Ok((processor, control))
    }
    /// Sets up every voice and effect for `sample_rate`, taking blocks of up
    /// to `max_block` frames. Allocates: call off the audio thread.
    pub fn prepare(&mut self, sample_rate: f64, max_block: usize) -> Result<()> {
        if !(8000. ..=384_000.).contains(&sample_rate) || max_block == 0 || max_block > 8192 {
            return Err("Unsupported sample rate or block size".into());
        }
        self.sample_rate = sample_rate;
        self.max_block = max_block;
        for l in &mut self.lanes {
            l.sampler.prepare(sample_rate);
        }
        for (fx, s) in self
            .channels
            .iter_mut()
            .zip(&self.prepared_project.channels)
        {
            for side in &mut fx.eq {
                side[0].set(EqShape::HighPass, s.hpf, 0.707, 0., sample_rate);
                side[1].set(EqShape::LowShelf, 100., 0.707, s.low, sample_rate);
                side[2].set(EqShape::Bell, 1500., 0.8, s.mid, sample_rate);
                side[3].set(EqShape::HighShelf, 8000., 0.707, s.high, sample_rate);
            }
            let mut c = Compressor::new(sample_rate, 2, 0.);
            c.set_threshold_db(s.threshold);
            c.set_ratio(s.ratio);
            c.set_knee_db(6.);
            c.set_attack_ms(s.attack);
            c.set_release_ms(s.release);
            c.set_makeup_db(s.makeup);
            fx.compressor = c;
        }
        let block = || [vec![0.; max_block], vec![0.; max_block]];
        for pcm in &mut self.scratch {
            *pcm = block();
        }
        self.lane_pcm = block();
        self.room_pcm = block();
        self.parallel_pcm = block();
        self.room.prepare(sample_rate, 2);
        let mut parallel = Compressor::new(sample_rate, 2, 0.);
        parallel.set_threshold_db(-28.);
        parallel.set_ratio(8.);
        parallel.set_knee_db(6.);
        parallel.set_attack_ms(8.);
        parallel.set_release_ms(120.);
        parallel.set_makeup_db(6.);
        self.parallel = parallel;
        let mut limiter = Limiter::new(sample_rate, 2, LOOKAHEAD_MS);
        limiter.set_ceiling_db(-0.5);
        limiter.set_release_ms(80.);
        self.limiter = limiter;
        self.reset();
        Ok(())
    }
    pub fn is_prepared_for(&self, sample_rate: f64, max_block: usize) -> bool {
        self.sample_rate == sample_rate && self.max_block >= max_block
    }
    /// Frames the limiter's look-ahead delays the output by.
    pub fn latency(&self) -> usize {
        self.limiter.latency()
    }
    pub fn reset(&mut self) {
        for l in &mut self.lanes {
            l.sampler.reset();
        }
        for c in &mut self.channels {
            for side in &mut c.eq {
                for band in side {
                    band.reset();
                }
            }
            c.compressor.reset();
        }
        self.room.reset();
        self.parallel.reset();
        self.limiter.reset();
        self.position = 0;
        self.cycle = 0;
        self.shared.position.store(0, Ordering::Relaxed);
    }
    pub fn sample_voices(&self) -> usize {
        self.lanes.iter().map(|l| l.sampler.active_voices()).sum()
    }
    fn push(&mut self, lane: usize, frame: usize, event: LaneEvent) {
        if self.lanes[lane].events.len() < LANE_EVENTS {
            self.lanes[lane].events.push((frame, event));
        } else {
            self.shared.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }
    fn fire(
        &mut self,
        lane: usize,
        velocity: u8,
        frame: usize,
        variant: Option<usize>,
        record: bool,
    ) {
        if lane >= LANES || velocity == 0 || velocity > 127 {
            return;
        }
        // The closed hat and the pedal choke every hat.
        if lane == 4 || lane == 7 {
            for i in 4..=7 {
                self.push(i, frame, LaneEvent::Choke);
            }
        }
        let v = if self.prepared_project.custom[lane].is_empty() {
            variant.unwrap_or(self.schedule.variants[lane])
        } else {
            0
        };
        self.push(
            lane,
            frame,
            LaneEvent::Hit {
                key: 60 + v as u8,
                velocity,
            },
        );
        if record
            && self.shared.record.load(Ordering::Relaxed)
            && self.shared.running.load(Ordering::Relaxed)
        {
            let step = (self.position + frame as u64) as f64 * self.schedule.bpm
                / (self.sample_rate * 15.);
            if self
                .recorded
                .push(RecordedHit {
                    step: step % self.schedule.length,
                    lane,
                    velocity,
                })
                .is_err()
            {
                self.shared.dropped.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
    fn on_channel(&self, channel: u8) -> bool {
        self.schedule.midi_channel == 0 || channel + 1 == self.schedule.midi_channel
    }
    fn midi(&mut self, event: &Event, frames: usize) {
        let frame = (event.time as usize).min(frames.saturating_sub(1));
        let (channel, note, velocity) = match event.kind {
            EventKind::NoteOn {
                channel,
                key,
                velocity,
                ..
            } => (channel, key, (velocity.clamp(0., 1.) * 127.).round() as u8),
            EventKind::ControlChange {
                channel,
                cc: 4,
                value,
            } => {
                if self.on_channel(channel) {
                    let value = (value.clamp(0., 1.) * 127.).round() as u8;
                    self.pedal = Some(if self.schedule.pedal_closed_high {
                        127 - value
                    } else {
                        value
                    });
                }
                return;
            }
            EventKind::ControlChange { cc: 120 | 123, .. } => {
                for l in &mut self.lanes {
                    l.sampler.reset();
                }
                return;
            }
            EventKind::PolyPressure { key, pressure, .. } if pressure > 0. => {
                if let Some(l) = self.schedule.midi.iter().position(|n| *n == key) {
                    self.push(l, frame, LaneEvent::Choke);
                }
                return;
            }
            _ => return,
        };
        if velocity == 0 || !self.on_channel(channel) {
            return;
        }
        if let Some(mut lane) = self.schedule.midi.iter().position(|n| *n == note) {
            let mut variant = None;
            if (4..=6).contains(&lane) {
                if let Some(open) = self.pedal {
                    if open < 16 {
                        lane = 4;
                    } else if open > 112 {
                        lane = 6;
                    } else {
                        lane = 5;
                        variant = Some(((open - 16) as usize * 7 / 97).min(6));
                    }
                }
            }
            self.fire(lane, velocity, frame, variant, true);
        }
    }
    fn scheduled(&mut self, frames: usize) {
        let rate = self.sample_rate;
        let loop_frames = (self.schedule.length * rate * 15. / self.schedule.bpm)
            .round()
            .max(1.) as u64;
        let mut cursor = 0usize;
        while cursor < frames {
            if self.position >= loop_frames {
                if self.schedule.looping {
                    self.position = 0;
                    self.cycle += 1;
                } else {
                    self.shared.running.store(false, Ordering::Release);
                    break;
                }
            }
            let count = (frames - cursor).min((loop_frames - self.position) as usize);
            let start_step = self.position as f64 * self.schedule.bpm / (rate * 15.);
            let tolerance = 0.51 * self.schedule.bpm / (rate * 15.);
            let begin = self
                .schedule
                .hits
                .partition_point(|h| h.step < start_step - tolerance);
            let mut i = begin;
            while i < self.schedule.hits.len() {
                let h = self.schedule.hits[i];
                let at = (h.step * rate * 15. / self.schedule.bpm).round() as u64;
                if at >= self.position + count as u64 {
                    break;
                }
                if at >= self.position {
                    let hash = (h.index as u64)
                        .wrapping_add(self.cycle.wrapping_mul(0x9e3779b97f4a7c15))
                        .wrapping_mul(0xbf58476d1ce4e5b9);
                    if h.probability >= 1.
                        || (hash >> 32) as f64 / (u32::MAX as f64) < h.probability as f64
                    {
                        self.fire(
                            h.lane,
                            h.velocity,
                            cursor + (at - self.position) as usize,
                            None,
                            false,
                        );
                    }
                }
                i += 1;
            }
            self.position += count as u64;
            cursor += count;
        }
    }
    /// Renders one block into `left` and `right` (the same length, at most
    /// the prepared block size), playing `events` (MIDI from the host,
    /// sorted by time). Real-time safe.
    pub fn process(&mut self, left: &mut [f32], right: &mut [f32], events: &[Event]) {
        let frames = left.len().min(right.len());
        left.fill(0.);
        right.fill(0.);
        if self.sample_rate == 0. || frames > self.max_block {
            return;
        }
        if !self.retired.is_full() {
            if let Ok(next) = self.incoming.pop() {
                let old = std::mem::replace(&mut self.schedule, next);
                let _ = self.retired.push(old);
            }
        }
        if self.shared.restart.swap(false, Ordering::AcqRel) {
            self.position = 0;
            self.cycle = 0;
        }
        if self.shared.panic.swap(false, Ordering::AcqRel) {
            for l in &mut self.lanes {
                l.sampler.reset();
            }
            self.room.reset();
            self.parallel.reset();
            self.limiter.reset();
        }
        for l in &mut self.lanes {
            l.events.clear();
        }
        for e in events {
            self.midi(e, frames);
        }
        for _ in 0..256 {
            match self.triggers.pop() {
                Ok(t) => self.fire(t.lane, t.velocity, 0, None, true),
                Err(_) => break,
            }
        }
        if self.shared.running.load(Ordering::Acquire) {
            self.scheduled(frames);
        }
        for pcm in &mut self.scratch {
            pcm[0][..frames].fill(0.);
            pcm[1][..frames].fill(0.);
        }
        let [lane_l, lane_r] = &mut self.lane_pcm;
        for l in &mut self.lanes {
            // chokes first within a frame, so a hit isn't released at once
            l.events
                .sort_unstable_by_key(|(f, e)| (*f, matches!(e, LaneEvent::Hit { .. })));
            lane_l[..frames].fill(0.);
            lane_r[..frames].fill(0.);
            let mut cursor = 0;
            for &(frame, event) in &l.events {
                if frame > cursor {
                    l.sampler
                        .render(&mut lane_l[cursor..frame], &mut lane_r[cursor..frame]);
                    cursor = frame;
                }
                match event {
                    LaneEvent::Choke => l.sampler.release_all(),
                    LaneEvent::Hit { key, velocity } => l.sampler.note_on(key, velocity),
                }
            }
            l.sampler
                .render(&mut lane_l[cursor..frames], &mut lane_r[cursor..frames]);
            let [bus_l, bus_r] = &mut self.scratch[l.channel];
            for (out, x) in bus_l[..frames].iter_mut().zip(&lane_l[..frames]) {
                *out += *x;
            }
            for (out, x) in bus_r[..frames].iter_mut().zip(&lane_r[..frames]) {
                *out += *x;
            }
        }
        self.room_pcm[0][..frames].fill(0.);
        self.room_pcm[1][..frames].fill(0.);
        let any_solo = self.schedule.channels.iter().any(|s| s.solo);
        let smoothing = 1. - (-1. / (self.sample_rate as f32 * 0.005)).exp();
        for (i, (fx, pcm)) in self.channels.iter_mut().zip(&mut self.scratch).enumerate() {
            let s = self.schedule.channels[i];
            let [bus_l, bus_r] = pcm;
            let (bus_l, bus_r) = (&mut bus_l[..frames], &mut bus_r[..frames]);
            for (side, bus) in fx.eq.iter_mut().zip([&mut *bus_l, &mut *bus_r]) {
                for band in side {
                    band.process_block(bus);
                }
            }
            fx.compressor.process_stereo(bus_l, bus_r);
            let target = if s.mute || (any_solo && !s.solo) {
                0.
            } else {
                s.volume
            };
            let mut peak = 0f32;
            for f in 0..frames {
                fx.gain += (target - fx.gain) * smoothing;
                fx.pan += (s.pan - fx.pan) * smoothing;
                let angle = (fx.pan + 1.) * std::f32::consts::FRAC_PI_4;
                let g = fx.gain * if s.polarity { -1. } else { 1. };
                let l = bus_l[f] * angle.cos() * std::f32::consts::SQRT_2 * g;
                let r = bus_r[f] * angle.sin() * std::f32::consts::SQRT_2 * g;
                left[f] += l;
                right[f] += r;
                self.room_pcm[0][f] += l * s.room;
                self.room_pcm[1][f] += r * s.room;
                peak = peak.max(l.abs()).max(r.abs());
            }
            self.shared.peaks[i].store(peak.to_bits(), Ordering::Relaxed);
        }
        let [par_l, par_r] = &mut self.parallel_pcm;
        par_l[..frames].copy_from_slice(&left[..frames]);
        par_r[..frames].copy_from_slice(&right[..frames]);
        self.parallel
            .process_stereo(&mut par_l[..frames], &mut par_r[..frames]);
        let [room_l, room_r] = &mut self.room_pcm;
        self.room
            .process(&mut [&mut room_l[..frames], &mut room_r[..frames]]);
        for f in 0..frames {
            self.master_gain += (self.schedule.master - self.master_gain) * smoothing;
            self.room_return += (self.schedule.room - self.room_return) * smoothing;
            self.parallel_return += (self.schedule.parallel - self.parallel_return) * smoothing;
            left[f] = (left[f] + par_l[f] * self.parallel_return + room_l[f] * self.room_return)
                * self.master_gain;
            right[f] = (right[f] + par_r[f] * self.parallel_return + room_r[f] * self.room_return)
                * self.master_gain;
        }
        self.limiter
            .process_stereo(&mut left[..frames], &mut right[..frames]);
        let peak = left[..frames]
            .iter()
            .chain(&right[..frames])
            .fold(0f32, |a, x| a.max(x.abs()));
        self.shared.peak.store(peak.to_bits(), Ordering::Relaxed);
        self.shared
            .voices
            .store(self.sample_voices() as u64, Ordering::Relaxed);
        self.shared.position.store(
            (self.position as f64 * self.schedule.bpm / (self.sample_rate * 15.)).to_bits(),
            Ordering::Relaxed,
        );
        self.shared.cycle.store(self.cycle, Ordering::Relaxed);
    }
}
/// The recording with the strip's decay shortening applied, tuned by
/// playing it as if recorded at a shifted rate.
fn prepare_sample(source: &Sample, strip: Strip) -> SampleData {
    let frames = source.frames();
    let mut channels = source.channels.clone();
    if strip.decay < 0.9999 {
        let k = -8. * (1. / strip.decay - 1.) / frames.max(1) as f32;
        for c in &mut channels {
            for (i, s) in c.iter_mut().enumerate() {
                *s *= (k * i as f32).exp();
            }
        }
    }
    SampleData::new(
        &channels,
        source.sample_rate * 2f64.powf(strip.tune as f64 / 12.),
    )
}
