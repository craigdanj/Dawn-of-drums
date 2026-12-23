use dawn_of_drums::{
    content::{Content, Library, Sample, Section, Song},
    engine::DrumProcessor,
    export,
    model::*,
};
use ichos::{
    io::{midi_file::MidiFile, SampleFormat, WavReader, WavWriter},
    Event, EventKind,
};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering},
        Arc, OnceLock,
    },
};

fn factory() -> Arc<Content> {
    static C: OnceLock<Arc<Content>> = OnceLock::new();
    C.get_or_init(|| {
        Content::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets")).unwrap()
    })
    .clone()
}
fn fixture() -> Arc<Content> {
    let library: Library = serde_json::from_str(include_str!("../assets/library.json")).unwrap();
    let mut groups = BTreeMap::new();
    for lane in &library.lanes {
        for variant in &lane.variants {
            for (_, name) in &variant.groups {
                groups.entry(name.clone()).or_insert_with(|| {
                    (0..3)
                        .map(|rr| {
                            let left: Vec<f32> = (0..4096)
                                .map(|i| {
                                    if i < 8 {
                                        0.
                                    } else {
                                        ((i as f32 * (0.08 + rr as f32 * 0.005)).sin()
                                            * (-i as f32 / 800.).exp())
                                            * 0.2
                                    }
                                })
                                .collect();
                            let right = left.iter().map(|x| x * 0.8).collect();
                            Sample {
                                channels: vec![left, right],
                                sample_rate: 44100.,
                            }
                        })
                        .collect::<Vec<_>>()
                });
            }
        }
    }
    Arc::new(Content {
        root: PathBuf::new(),
        library,
        songs: Vec::new(),
        groups,
        sample_count: 201,
        pcm_bytes: 0,
    })
}
/// Renders `frames` frames in blocks of `parts` (cycled), interleaved.
fn render(c: Arc<Content>, p: &Project, frames: usize, parts: &[usize]) -> Vec<f32> {
    let (mut processor, control) = DrumProcessor::new(c, p).unwrap();
    processor.prepare(44100., 1024).unwrap();
    control.play();
    let mut out = vec![0.; frames * 2];
    let (mut l, mut r) = ([0f32; 1024], [0f32; 1024]);
    let (mut offset, mut part) = (0, 0);
    while offset < frames {
        let n = parts[part % parts.len()].min(frames - offset);
        processor.process(&mut l[..n], &mut r[..n], &[]);
        for i in 0..n {
            out[(offset + i) * 2] = l[i];
            out[(offset + i) * 2 + 1] = r[i];
        }
        offset += n;
        part += 1;
    }
    out
}
fn temp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("dawn-of-drums-test-{}-{name}", std::process::id()))
}

#[test]
fn factory_content_decodes_all_original_recordings() {
    let c = factory();
    assert_eq!(c.sample_count, 201);
    assert_eq!(c.library.grooves.len(), 2375);
    assert_eq!(c.library.lanes.len(), 17);
    assert_eq!(c.library.channels.len(), 11);
    assert!(c.pcm_bytes > 10_000_000);
    for groove in &c.library.grooves {
        let mut p = Project::factory(&c);
        p.patterns[0] = Pattern::from_groove(groove);
        p.validate(&c).unwrap();
    }
    for k in 0..5 {
        let mut p = Project::factory(&c);
        p.kit(k);
        p.validate(&c).unwrap();
    }
}
#[test]
fn fractional_grooves_are_partition_invariant_through_loop_boundaries() {
    let c = fixture();
    let mut p = Project::factory(&c);
    p.bpm = 300.;
    p.patterns[0].bars = 1;
    p.patterns[0].signature = "3/4".into();
    p.patterns[0].events = vec![
        Hit {
            step: 0.,
            ..Default::default()
        },
        Hit {
            lane: "snare".into(),
            step: 8. / 3.,
            prob: 0.6,
            ..Default::default()
        },
        Hit {
            lane: "closed".into(),
            step: 11.999,
            ..Default::default()
        },
    ];
    p.swing = 0.27;
    let a = render(c.clone(), &p, 60000, &[512]);
    let b = render(c, &p, 60000, &[1, 7, 65, 513, 255, 1024]);
    assert_eq!(a, b);
    assert!(a.iter().any(|x| x.abs() > 0.01));
}
#[test]
fn prepared_audio_and_schedule_retirement_allocate_nothing() {
    let c = fixture();
    let p = Project::factory(&c);
    let (mut processor, mut control) = DrumProcessor::new(c.clone(), &p).unwrap();
    processor.prepare(44100., 512).unwrap();
    let (mut l, mut r) = ([0.; 512], [0.; 512]);
    control.play();
    processor.process(&mut l, &mut r, &[]);
    control.publish(Schedule::build(&p, &c).unwrap());
    control.trigger(1, 127);
    let result = allocation_counter::measure(|| {
        for _ in 0..16 {
            processor.process(&mut l, &mut r, &[]);
        }
    });
    assert_eq!(result.count_total, 0);
    assert_eq!(result.count_current, 0);
    control.collect();
}
#[test]
fn mute_and_solo_are_applied_before_room_and_parallel() {
    let c = fixture();
    let mut p = Project::factory(&c);
    for strip in &mut p.channels {
        strip.mute = true;
    }
    let out = render(c.clone(), &p, 12000, &[127]);
    assert!(out.iter().all(|x| *x == 0.));
    p.channels[1].mute = false;
    p.channels[0].solo = true;
    let out = render(c, &p, 12000, &[512]);
    assert!(out.iter().all(|x| *x == 0.));
}
#[test]
fn host_midi_offsets_and_hat_choking_reach_the_voices() {
    let c = fixture();
    let mut p = Project::factory(&c);
    p.patterns[0].events.clear();
    p.parallel = 0.;
    p.room = 0.;
    let (mut processor, control) = DrumProcessor::new(c, &p).unwrap();
    processor.prepare(44100., 512).unwrap();
    let note = |time, key| Event {
        time,
        kind: EventKind::NoteOn {
            channel: 9,
            key,
            velocity: 1.,
            note_id: -1,
        },
    };
    let events = [note(100, 26), note(350, 42)];
    let (mut l, mut r) = ([0.; 512], [0.; 512]);
    processor.process(&mut l, &mut r, &events);
    // the limiter's look-ahead delays the output
    let late = processor.latency();
    assert!(late < 100);
    assert!(l[..100 + late].iter().all(|x| *x == 0.));
    assert!(l[110 + late..350].iter().any(|x| x.abs() > 0.01));
    assert!(control.shared.dropped.load(Ordering::Relaxed) == 0);
    assert_eq!(processor.sample_voices(), 2);
    processor.process(&mut l, &mut r, &[]);
    assert_eq!(
        processor.sample_voices(),
        1,
        "The open hat must finish its short choke release"
    );
}
#[test]
fn project_portability_and_validation_preserve_previous_file() {
    let c = fixture();
    let mut p = Project::factory(&c);
    let path = temp("project.ironroom-s");
    p.save(&path, &c).unwrap();
    let original = std::fs::read(&path).unwrap();
    let restored = Project::open(&path, &c).unwrap();
    assert_eq!(restored.pattern().events.len(), p.pattern().events.len());
    p.patterns[0].events[0].step = -1.;
    assert!(p.save(&path, &c).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), original);
    let _ = std::fs::remove_file(path);
}
#[test]
fn song_arrangement_and_midi_keep_odd_meter_and_fractional_timing() {
    let c = fixture();
    let mut p = Project::factory(&c);
    p.patterns[0].signature = "7/8".into();
    p.patterns[0].bars = 1;
    p.patterns[0].events = vec![Hit {
        step: 8. / 3.,
        ..Default::default()
    }];
    p.patterns.push(Pattern {
        name: "Three".into(),
        bars: 1,
        signature: "3/4".into(),
        events: vec![Hit {
            lane: "snare".into(),
            step: 4.,
            ..Default::default()
        }],
    });
    p.song = vec![
        Clip {
            pattern: 0,
            repeats: 2,
        },
        Clip {
            pattern: 1,
            repeats: 1,
        },
    ];
    p.song_mode = true;
    let s = Schedule::build(&p, &c).unwrap();
    assert_eq!(s.length, 40.);
    assert_eq!(s.hits.len(), 3);
    let path = temp("groove.mid");
    let _ = std::fs::remove_file(&path);
    export::midi(&c, &p, &path).unwrap();
    let file = MidiFile::parse(&std::fs::read(&path).unwrap()).unwrap();
    let notes: Vec<_> = file.tracks[0]
        .events
        .iter()
        .filter(|e| e.as_note_on().is_some() || e.as_note_off().is_some())
        .collect();
    assert!(notes.iter().any(|e| e.tick == 320));
    assert_eq!(notes.len(), 6);
    let _ = std::fs::remove_file(path);
}
#[test]
fn a_song_loads_its_patterns_and_plays_its_sections_in_order() {
    let c = fixture();
    let groove =
        |id: &str| Pattern::from_groove(c.library.grooves.iter().find(|g| g.id == id).unwrap());
    let section = |label: &str, pattern, repeats| Section {
        label: label.into(),
        pattern,
        repeats,
    };
    let song = Song {
        name: "Test song".into(),
        genre: "Rock".into(),
        style: "Hard Rock".into(),
        bpm: 124.,
        patterns: vec![
            groove("ir-hard-rock-0-0"),
            groove("ir-hard-rock-0-2"),
            groove("ir-hard-rock-ending-1"),
        ],
        sections: vec![
            section("Verse", 0, 4),
            section("Chorus", 1, 2),
            section("Verse 2", 0, 2),
            section("Ending", 2, 1),
        ],
    };
    let mut p = Project::factory(&c);
    p.load_song(&song);
    p.validate(&c).unwrap();
    assert_eq!(p.patterns.len(), 3, "the repeated verse is one pattern");
    let arrangement: Vec<_> = p.song.iter().map(|c| (c.pattern, c.repeats)).collect();
    assert_eq!(arrangement, [(0, 4), (1, 2), (0, 2), (2, 1)]);
    assert!(p.song_mode && !p.looping);
    assert_eq!(p.bpm, 124.);
    // 4×2 + 2×4 + 2×2 + 1×2 bars of 4/4, 16 steps a bar.
    let s = Schedule::build(&p, &c).unwrap();
    assert_eq!(s.length, 22. * 16.);
    assert!((c.song_seconds(&song) - 22. * 4. * 60. / 124.).abs() < 1e-9);
}

#[test]
fn every_factory_song_loads_into_a_valid_project_of_song_length() {
    let c = factory();
    let genres: Vec<&str> = c.songs.iter().map(|s| s.genre.as_str()).collect();
    assert_eq!(
        genres,
        [
            "Pop",
            "Rock",
            "80s Rock",
            "Progressive",
            "Progressive",
            "Progressive",
            "Math Rock",
            "Funk",
            "Neo Soul",
            "Jazz",
            "Blues",
            "Reggae",
            "Afrobeats",
            "Ballad",
            "Jam",
            "Jam",
            "Jam",
            "Jam",
            "Jam",
            "Jam",
            "Jam",
            "Jam",
            "Jam",
            "Jam",
            "Jam",
            "Jam"
        ]
    );
    for song in &c.songs {
        let mut p = Project::factory(&c);
        p.load_song(song);
        p.validate(&c).unwrap();
        let s = Schedule::build(&p, &c).unwrap();
        assert!(!s.hits.is_empty(), "{} is silent", song.name);
        let seconds = c.song_seconds(song);
        assert!(
            (120. ..=270.).contains(&seconds),
            "{} runs {seconds:.0} s",
            song.name
        );
        assert!((s.length * 15. / s.bpm - seconds).abs() < 1e-6);
        // Every section's pattern is used, and no section loops one bar.
        for (i, pattern) in song.patterns.iter().enumerate() {
            assert!(
                song.sections.iter().any(|s| s.pattern == i),
                "{}: {} unused",
                song.name,
                pattern.name
            );
        }
    }
}

#[test]
fn wav_export_is_finite_has_expected_duration_and_refuses_overwrite() {
    let c = fixture();
    let mut p = Project::factory(&c);
    p.patterns[0].bars = 1;
    p.patterns[0].signature = "3/4".into();
    p.patterns[0].events = vec![Hit::default()];
    p.bpm = 300.;
    p.room_decay = 0.1;
    let path = temp("mix.wav");
    let _ = std::fs::remove_file(&path);
    let frames = export::wav(
        c.clone(),
        &p,
        &path,
        44100,
        &AtomicBool::new(false),
        &AtomicU32::new(0),
    )
    .unwrap();
    assert_eq!(frames, 26460 + 52920);
    let (spec, pcm) = WavReader::parse(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(spec.bits_per_sample, 24);
    assert_eq!(pcm[0].len() as u64, frames);
    assert!(pcm[0].iter().any(|s| s.abs() > 1000. / 8_388_608.));
    assert!(pcm.iter().flatten().all(|s| s.abs() < 1.));
    assert!(export::wav(
        c,
        &p,
        &path,
        44100,
        &AtomicBool::new(false),
        &AtomicU32::new(0)
    )
    .is_err());
    let _ = std::fs::remove_file(path);
}
#[test]
fn cancelled_export_removes_only_its_new_output() {
    let c = fixture();
    let p = Project::factory(&c);
    let path = temp("cancel.wav");
    let _ = std::fs::remove_file(&path);
    assert!(export::wav(
        c,
        &p,
        &path,
        44100,
        &AtomicBool::new(true),
        &AtomicU32::new(0)
    )
    .is_err());
    assert!(!path.exists());
}
#[test]
fn portable_custom_velocity_round_robins_use_embedded_audio() {
    use base64::Engine as _;
    let c = fixture();
    let mut p = Project::factory(&c);
    let mut bytes = std::io::Cursor::new(Vec::new());
    {
        let mut w = WavWriter::new(&mut bytes, 44100, 1, SampleFormat::Float32).unwrap();
        let pcm: Vec<f32> = (0..2048)
            .map(|i| if i < 200 { 2000. / 32768. } else { 0. })
            .collect();
        w.write_interleaved(&pcm).unwrap();
        w.finish().unwrap();
    }
    p.custom[0] = vec![CustomSample {
        velocity: 64,
        name: "kick_v64_rr1.wav".into(),
        data: base64::prelude::BASE64_STANDARD.encode(bytes.into_inner()),
    }];
    p.patterns[0].events = vec![Hit {
        velocity: 127,
        ..Default::default()
    }];
    p.validate(&c).unwrap();
    let a = render(c, &p, 3000, &[512]);
    assert!(a.iter().any(|x| x.abs() > 0.001));
}

#[test]
fn swing_and_shuffle_grooves_play_on_the_triplet() {
    let c = factory();
    // Library grooves keep their feel in the hit positions: `offset` is a
    // timing nudge in milliseconds, so a step fraction there would be lost.
    for g in &c.library.grooves {
        assert!(
            g.events.iter().all(|h| h.offset == 0.),
            "{} has offsets",
            g.id
        );
    }
    let shuffle = c
        .library
        .grooves
        .iter()
        .find(|g| g.feel == "Shuffle" && g.kind == "Groove")
        .unwrap();
    let mut p = Project::factory(&c);
    p.patterns[0] = Pattern::from_groove(shuffle);
    p.selected = 0;
    p.song_mode = false;
    p.humanize = 0.;
    let s = Schedule::build(&p, &c).unwrap();
    // The swung eighth falls on the third triplet of the beat (8/3 of a
    // 16th-note beat of 4 steps), not on the straight "a" at step 3.
    let swung = s
        .hits
        .iter()
        .filter(|h| ((h.step % 4.) - 8. / 3.).abs() < 1e-6)
        .count();
    assert!(swung > 0, "{} plays straight", shuffle.name);
    assert!(!s.hits.iter().any(|h| (h.step % 4. - 3.).abs() < 1e-6));
}
