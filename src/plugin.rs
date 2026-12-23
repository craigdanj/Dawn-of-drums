//! Dawn of Drums as an Ichos [`Plugin`]: the engine the audio device plays.
//!
//! The kit ([`DrumProcessor`]) is built and prepared off the audio thread,
//! then handed over through a queue, so a rebuilt kit (new samples, tuning
//! or EQ) replaces the old one without stopping the audio. The old one
//! comes back through a second queue to be freed off the audio thread.
use crate::engine::DrumProcessor;
use ichos::params::NoParams;
use ichos::prelude::*;
use std::sync::atomic::{AtomicU64, Ordering};

/// Kits waiting to play, and the ones they replaced.
const QUEUE: usize = 4;

/// The format the plugin was last prepared for, so kits can be built to match.
#[derive(Default)]
pub struct Format {
    sample_rate: AtomicU64,
    max_block: AtomicU64,
    latency: AtomicU64,
}
impl Format {
    /// `(sample rate, largest block)`, once the plugin has been prepared.
    pub fn get(&self) -> Option<(f64, usize)> {
        let rate = f64::from_bits(self.sample_rate.load(Ordering::Acquire));
        (rate > 0.).then(|| (rate, self.max_block.load(Ordering::Acquire) as usize))
    }
    /// Frames the playing kit delays its output by.
    pub fn latency(&self) -> usize {
        self.latency.load(Ordering::Relaxed) as usize
    }
}

/// The UI's side of the plugin: sends kits in, frees the ones replaced.
pub struct Rack {
    incoming: rtrb::Producer<Box<DrumProcessor>>,
    retired: rtrb::Consumer<Box<DrumProcessor>>,
    pub format: Arc<Format>,
}
impl Rack {
    /// Queues `kit` to replace the playing one. It must already be
    /// prepared for [`Format::get`]. Gives it back if the queue is full.
    pub fn install(&mut self, kit: Box<DrumProcessor>) -> Result<(), Box<DrumProcessor>> {
        self.collect();
        self.incoming
            .push(kit)
            .map_err(|rtrb::PushError::Full(k)| k)
    }
    /// Frees replaced kits.
    pub fn collect(&mut self) {
        while self.retired.pop().is_ok() {}
    }
}

pub struct IronRoomPlugin {
    kit: Option<Box<DrumProcessor>>,
    incoming: rtrb::Consumer<Box<DrumProcessor>>,
    retired: rtrb::Producer<Box<DrumProcessor>>,
    format: Arc<Format>,
    params: Arc<NoParams>,
}

impl IronRoomPlugin {
    /// The plugin and the rack that feeds it kits.
    pub fn new() -> (Self, Rack) {
        let (ip, ic) = rtrb::RingBuffer::new(QUEUE);
        let (rp, rc) = rtrb::RingBuffer::new(QUEUE * 2);
        let format = Arc::new(Format::default());
        (
            Self {
                kit: None,
                incoming: ic,
                retired: rp,
                format: format.clone(),
                params: Arc::new(NoParams),
            },
            Rack {
                incoming: ip,
                retired: rc,
                format,
            },
        )
    }
}

impl Default for IronRoomPlugin {
    /// A plugin with no rack: it stays silent. Apps use [`IronRoomPlugin::new`].
    fn default() -> Self {
        Self::new().0
    }
}

impl Plugin for IronRoomPlugin {
    const INFO: PluginInfo = PluginInfo {
        name: "Dawn of Drums",
        vendor: "Dawn of Drums",
        id: "audio.ironroom.drums",
        ..PluginInfo::instrument()
    };
    type Params = NoParams;

    fn params(&self) -> Arc<NoParams> {
        self.params.clone()
    }

    fn prepare(&mut self, config: &ProcessConfig) -> bool {
        if config.output_channels != 2 {
            return false;
        }
        let max_block = config.max_block_frames;
        if let Some(kit) = &mut self.kit {
            if kit.prepare(config.sample_rate, max_block).is_err() {
                return false;
            }
        }
        self.format
            .sample_rate
            .store(config.sample_rate.to_bits(), Ordering::Release);
        self.format
            .max_block
            .store(max_block as u64, Ordering::Release);
        true
    }

    fn reset(&mut self) {
        if let Some(kit) = &mut self.kit {
            kit.reset();
        }
    }

    fn latency_samples(&self) -> u32 {
        self.kit.as_ref().map_or(0, |k| k.latency() as u32)
    }

    fn tail(&self) -> Tail {
        Tail::Infinite
    }

    fn process(&mut self, buffer: &mut Buffer, context: &mut ProcessContext) -> ProcessStatus {
        if !self.retired.is_full() {
            if let Ok(next) = self.incoming.pop() {
                if let Some(old) = self.kit.replace(next) {
                    let _ = self.retired.push(old);
                }
                if let Some(kit) = &self.kit {
                    self.format
                        .latency
                        .store(kit.latency() as u64, Ordering::Relaxed);
                }
            }
        }
        let mut channels = buffer.channels_mut();
        let (Some(left), Some(right)) = (channels.next(), channels.next()) else {
            return ProcessStatus::Normal;
        };
        match &mut self.kit {
            Some(kit) if kit.is_prepared_for(context.sample_rate, left.len()) => {
                kit.process(left, right, context.events);
            }
            _ => {
                left.fill(0.);
                right.fill(0.);
            }
        }
        ProcessStatus::Normal
    }
}
