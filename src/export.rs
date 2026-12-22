use crate::{
    content::Content,
    engine::{DrumProcessor, BLOCK},
    model::{meter, Project, Schedule},
    Result,
};
use ichos::io::{
    midi_file::{MidiFile, Track, TrackEvent},
    SampleFormat, WavWriter,
};
use std::{
    path::Path,
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering},
        Arc,
    },
};

/// Independent offline instance; same voices/effects as live audio. No full-file PCM allocation.
pub fn wav(
    content: Arc<Content>,
    project: &Project,
    path: &Path,
    rate: u32,
    cancel: &AtomicBool,
    progress: &AtomicU32,
) -> Result<u64> {
    if !(8000..=192000).contains(&rate) {
        return Err("Export rate must be 8–192 kHz".into());
    }
    let mut p = project.clone();
    p.looping = false;
    let schedule = Schedule::build(&p, &content)?;
    let body = (schedule.length * 15. / p.bpm * f64::from(rate)).round() as u64;
    let tail = ((p.room_decay as f64 * 2. + 1.).min(22.) * f64::from(rate)) as u64;
    let frames = body + tail;
    // Classic WAV has a 4 GiB RIFF limit. Reject before creating an output.
    if frames * 6 > u32::MAX as u64 - 128 {
        return Err("Mix exceeds classic WAV size; shorten the song or lower export rate".into());
    }
    let (mut processor, control) = DrumProcessor::new(content, &p)?;
    processor.prepare(f64::from(rate), BLOCK)?;
    // the limiter's look-ahead delays the mix: render that much longer and drop it
    let latency = processor.latency() as u64;
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    let result = (|| {
        let mut writer =
            WavWriter::new(std::io::BufWriter::new(file), rate, 2, SampleFormat::Int24)?;
        control.play();
        let mut position = 0;
        let (mut left, mut right) = ([0f32; BLOCK], [0f32; BLOCK]);
        let mut pcm = [0f32; BLOCK * 2];
        while position < frames + latency {
            if cancel.load(Ordering::Acquire) {
                return Err("Export cancelled".into());
            }
            let n = (frames + latency - position).min(BLOCK as u64) as usize;
            processor.process(&mut left[..n], &mut right[..n], &[]);
            let skip = latency.saturating_sub(position).min(n as u64) as usize;
            let mut out = 0;
            for i in skip..n {
                if !left[i].is_finite() || !right[i].is_finite() {
                    return Err("Nonfinite audio during export".into());
                }
                pcm[out] = left[i].clamp(-1., 1.);
                pcm[out + 1] = right[i].clamp(-1., 1.);
                out += 2;
            }
            writer.write_interleaved(&pcm[..out])?;
            position += n as u64;
            progress.store(
                (position.saturating_sub(latency) * 1000 / frames) as u32,
                Ordering::Relaxed,
            );
        }
        writer.finish()?;
        Ok(frames)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(path);
    }
    result
}

/// Type-0 SMF, GM channel 10, tempo and song signature changes, 480 PPQ.
pub fn midi(content: &Content, project: &Project, path: &Path) -> Result<usize> {
    let schedule = Schedule::build(project, content)?;
    let mut track = Track::default();
    track.push(TrackEvent::tempo(0, project.bpm));
    let mut at = 0.;
    let patterns: Vec<_> = if project.song_mode && !project.song.is_empty() {
        project
            .song
            .iter()
            .flat_map(|c| std::iter::repeat_n(&project.patterns[c.pattern], c.repeats as usize))
            .collect()
    } else {
        vec![project.pattern()]
    };
    for pattern in patterns {
        let (n, d) = meter(&pattern.signature).ok_or("Invalid meter")?;
        track.push(TrackEvent::time_signature(
            (at * 120f64).round() as u64,
            n as u8,
            d as u8,
        ));
        at += pattern.length();
    }
    for hit in &schedule.hits {
        let tick = (hit.step * 120.).round() as u64;
        let note = project.midi[hit.lane];
        track.push(TrackEvent::note_on(tick, 9, note, hit.velocity));
        track.push(TrackEvent::note_off(tick + 30, 9, note));
    }
    track.end = (schedule.length * 120.).round() as u64;
    let bytes = MidiFile::new(480, vec![track]).to_bytes()?;
    // Read it back before publishing any MIDI file.
    MidiFile::parse(&bytes)?;
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    file.write_all(&bytes)?;
    Ok(schedule.hits.len())
}
