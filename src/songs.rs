//! The factory songs, written out by hand as drum tab.
//!
//! Each bar is a list of `(lane, row)` pairs. A row is a grid of cells
//! spread evenly across the bar: 16 cells is a 16th-note grid in 4/4, 12 a
//! triplet grid (swing and shuffle), 14 a 16th grid in 7/8, 20 in 5/4.
//! `|` is only for reading. Cells:
//!
//! - `1` to `9` how hard: 1-2 ghost notes, 3-4 soft, 5-6 medium, 7-9 hard
//! - `f` a flam: a soft grace note just before a hard hit
//! - `-` rest
//!
//! The nine levels sit inside the kit's recorded velocity layers, so small
//! variations never flip a hit to another recording. Each song also has a
//! [`Feel`]: how its drummer sits against the grid.

use crate::content::{Section, Song};
use crate::model::{meter, Hit, Pattern};

mod jams;

type Bar = &'static [(&'static str, &'static str)];

const K: &str = "kick";
const S: &str = "snare";
const X: &str = "stick";
const H: &str = "closed";
const SE: &str = "semi";
const O: &str = "open";
const F: &str = "foot";
const R: &str = "ride";
const B: &str = "bell";
const C1: &str = "crash1";
const C2: &str = "crash2";
const T1: &str = "tomhi";
const T2: &str = "tomlo";
const CH: &str = "china";
const SP: &str = "splash";
const CB: &str = "cowbell";

/// A bar of silence, to let the last hit ring.
const REST: Bar = &[];

/// Velocities of the levels 1 to 9.
const LEVELS: [i32; 9] = [12, 22, 34, 50, 71, 89, 106, 114, 122];
/// How far ahead of its main stroke a flam's grace note falls.
const FLAM_MS: f64 = 24.;

/// The factory songs, in browser order.
pub fn all() -> Vec<Song> {
    let mut songs = vec![
        pop(),
        rock(),
        eighties(),
        progressive(),
        lighthouse(),
        glass(),
        math_rock(),
        funk(),
        neo_soul(),
        jazz(),
        blues(),
        reggae(),
        afrobeats(),
        ballad(),
    ];
    songs.extend(jams::all());
    songs
}

/// How a song's drummer sits against the grid, in milliseconds; positive
/// is late.
#[derive(Clone, Copy)]
struct Feel {
    kick: f64,
    /// Snare, cross-stick and toms.
    snare: f64,
    cymbals: f64,
    /// Extra delay on the second and fourth 16th of each beat.
    swing: f64,
    /// Every hit strays up to this much either way.
    loose: f64,
}

struct Writer {
    song: Song,
    feel: Feel,
}

impl Writer {
    fn new(name: &str, genre: &str, style: &str, bpm: f64, feel: Feel) -> Self {
        Self {
            song: Song {
                name: name.into(),
                genre: genre.into(),
                style: style.into(),
                bpm,
                patterns: Vec::new(),
                sections: Vec::new(),
            },
            feel,
        }
    }
    /// Adds a pattern made of `bars`; returns its index.
    fn pattern(&mut self, name: &str, signature: &str, bars: &[Bar]) -> usize {
        let pattern = tab(name, signature, bars, self.song.bpm, self.feel);
        self.song.patterns.push(pattern);
        self.song.patterns.len() - 1
    }
    fn play(&mut self, label: &str, pattern: usize) {
        self.song.sections.push(Section {
            label: label.into(),
            pattern,
            repeats: 1,
        });
    }
    /// Adds a pattern and plays it next.
    fn section(&mut self, name: &str, signature: &str, bars: &[Bar]) -> usize {
        let pattern = self.pattern(name, signature, bars);
        self.play(name, pattern);
        pattern
    }
}

/// Reads tab into a pattern. Panics on a bad cell or uneven rows: the songs
/// are fixed, and the tests build every one.
fn tab(name: &str, signature: &str, bars: &[Bar], bpm: f64, feel: Feel) -> Pattern {
    let (n, d) = meter(signature).expect("song signature");
    let bar_steps = f64::from(n * 16 / d);
    let mut events = Vec::new();
    for (b, bar) in bars.iter().enumerate() {
        let mut width = None;
        for &(lane, row) in bar.iter() {
            let cells: Vec<char> = row.chars().filter(|c| *c != '|').collect();
            assert!(
                *width.get_or_insert(cells.len()) == cells.len(),
                "{name}: bar {} has rows of different lengths",
                b + 1
            );
            for (i, c) in cells.iter().enumerate() {
                let level = match c {
                    '1'..='9' => LEVELS[*c as usize - '1' as usize],
                    'f' => LEVELS[7],
                    '-' => continue,
                    other => panic!("{name}: unknown cell {other:?}"),
                };
                let at = i as f64 * bar_steps / cells.len() as f64;
                let step = b as f64 * bar_steps + at;
                let mut offset = match lane {
                    K => feel.kick,
                    S | X | T1 | T2 => feel.snare,
                    _ => feel.cymbals,
                };
                if at % 2. == 1. {
                    offset += feel.swing;
                }
                offset += feel.loose * stray(name, b, lane, i, 1);
                let hit = |step: f64, velocity: f64| Hit {
                    lane: lane.into(),
                    step,
                    velocity: velocity.round() as u8,
                    prob: 1.,
                    offset,
                };
                if *c == 'f' {
                    let grace = step - FLAM_MS * bpm / 15000.;
                    assert!(grace > 0., "{name}: flam on the first beat");
                    events.push(hit(grace, f64::from(LEVELS[1])));
                }
                let spread = if level < 30 { 3. } else { 4. };
                let velocity = f64::from(level) + spread * stray(name, b, lane, i, 2);
                events.push(hit(step, velocity));
            }
        }
    }
    events.sort_by(|a, b| a.step.total_cmp(&b.step));
    Pattern {
        name: name.into(),
        bars: bars.len() as u32,
        signature: signature.into(),
        events,
    }
}

/// A fixed "random" value in -1..=1 for one hit, so a bar that comes back
/// isn't an exact copy and the song still plays the same every time.
fn stray(name: &str, bar: usize, lane: &str, cell: usize, salt: u8) -> f64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in name
        .bytes()
        .chain(lane.bytes())
        .chain([bar as u8, cell as u8, salt])
    {
        h = (h ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }
    h = (h ^ (h >> 32)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    (h >> 32) as f64 / f64::from(u32::MAX) * 2. - 1.
}

/// Hold Your Breath: soft floor-tom and cross-stick opening, verses that breathe,
/// a tom pre-chorus that stops dead, and choruses that push the crash onto
/// the "and" of four.
#[rustfmt::skip]
fn pop() -> Song {
    let feel = Feel { kick: 0., snare: 5., cymbals: 0., swing: 4., loose: 3. };
    let mut w = Writer::new("Hold Your Breath", "Pop", "Pop", 104., feel);

    // Intro: a heartbeat on kick and floor tom, the hats fading in.
    let i1: Bar = &[(K, "6---|---4|--5-|----"), (T2, "----|--3-|----|--34"), (F, "----|4---|----|4---")];
    let i2: Bar = &[(K, "6---|---4|--5-|---4"), (T2, "----|--3-|----|--3-"), (X, "----|5---|----|5---"), (F, "----|4---|----|4---")];
    let i3: Bar = &[(H, "3-2-|3-2-|4-2-|4-23"), (X, "----|5---|----|5---"), (K, "7---|---5|--6-|----")];
    let i4: Bar = &[(H, "5-3-|5-3-|5---|----"), (X, "----|5---|----|----"), (S, "----|----|--23|4-58"), (K, "7---|---5|--6-|--7-")];
    w.section("Intro", "4/4", &[i1, i2, i3, i4]);

    // Verse: the kick talks around a steady cross-stick.
    let v0: Bar = &[(SP, "5---|----|----|----"), (H, "--3-|5-3-|6-3-|5-34"), (X, "----|6---|----|6---"), (K, "7---|---5|--7-|----")];
    let v1: Bar = &[(H, "6-3-|5-35|6-3-|5-3-"), (X, "----|6---|---3|6---"), (K, "7--5|----|--7-|---4")];
    let v2: Bar = &[(H, "6-3-|5-3-|6-3-|5-34"), (X, "----|6---|----|6---"), (K, "7---|---5|--7-|----")];
    let v3: Bar = &[(H, "6-3-|5-3-|6---|----"), (X, "----|6---|--5-|-5--"), (T2, "----|----|----|---5"), (K, "7---|---5|6---|--5-")];
    let v4: Bar = &[(H, "6-3-|5-3-|6-3-|5---"), (O, "----|----|----|--5-"), (X, "----|6---|----|6---"), (K, "7--5|--5-|--7-|----")];
    let v7: Bar = &[(H, "6-3-|5-3-|6---|----"), (X, "----|6---|----|----"), (S, "----|----|--2-|34-7"), (T1, "----|----|---5|--6-"), (K, "7---|---5|--7-|----")];
    w.section("Verse 1", "4/4", &[v0, v1, v2, v3, v2, v1, v4, v7]);

    // Pre-chorus: off the hats onto the floor tom, a swell, then a hole.
    let p1: Bar = &[(T2, "6-3-|4-3-|6-3-|4-3-"), (S, "----|6---|----|6---"), (K, "7---|--5-|7---|--5-")];
    let p2: Bar = &[(T2, "6-34|5-3-|6-34|5-3-"), (S, "----|7---|----|7---"), (K, "7---|--5-|7--5|--6-")];
    let p3: Bar = &[(S, "2323|3434|4545|5656"), (K, "7---|7---|7---|7---")];
    let p4: Bar = &[(C2, "8---|----|----|----"), (S, "8---|----|----|--78"), (K, "8---|----|----|----"), (F, "----|4---|4---|4---")];
    let pre = w.section("Pre-chorus", "4/4", &[p1, p2, p3, p4]);

    // Chorus: loose hats, and bar 4 throws its crash ahead of the barline.
    let c0: Bar = &[(C1, "9---|----|----|----"), (SE, "--4-|7-4-|7-4-|7-4-"), (S, "----|9---|----|9--2"), (K, "9--7|--7-|--8-|----")];
    let c1: Bar = &[(SE, "7-4-|7-4-|7-4-|7---"), (O, "----|----|----|--6-"), (S, "----|9--2|-2--|9---"), (K, "8---|--7-|7-7-|---5")];
    let c2: Bar = &[(H, "7-4-|----|----|----"), (SE, "----|7-4-|7-4-|7-4-"), (S, "----|9---|--2-|9-2-"), (K, "8--7|--7-|--8-|--5-")];
    let c3: Bar = &[(SE, "7-4-|7-4-|7-4-|7---"), (C2, "----|----|----|--9-"), (S, "----|9---|----|9---"), (K, "8---|--7-|7-7-|--9-")];
    let c4: Bar = &[(SE, "--4-|7-4-|7-4-|7-4-"), (S, "----|9---|----|9--2"), (K, "----|--7-|--8-|---6")];
    let fill1: Bar = &[(SE, "7-4-|7-4-|----|----"), (S, "----|9---|7-57|----"), (T1, "----|----|-6--|57--"), (T2, "----|----|----|--78"), (K, "8---|--7-|7---|7---")];
    let fill2: Bar = &[(S, "9-33|--7-|33--|7-89"), (T1, "----|7---|--7-|----"), (T2, "----|----|---7|-7--"), (K, "8---|--7-|7---|7---")];
    w.section("Chorus", "4/4", &[c0, c1, c2, c3, c4, c1, c2, fill1]);

    // Verse 2: full snare now, with ghost notes around it.
    let w0: Bar = &[(C1, "7---|----|----|----"), (H, "--3-|5-35|6-3-|5-3-"), (S, "----|8--2|-2--|8---"), (K, "7---|---5|--7-|----")];
    let w1: Bar = &[(H, "6-3-|5-3-|6-35|5-3-"), (S, "--2-|8---|-2-2|8---"), (K, "7--5|----|--7-|---4")];
    let w2: Bar = &[(H, "6-3-|5-35|6-3-|5-3-"), (S, "----|8--2|-2--|8--2"), (K, "7---|--5-|--7-|-5--")];
    let w3: Bar = &[(H, "6-3-|5-3-|6---|----"), (S, "----|8---|--7-|-22-"), (T2, "----|----|----|---6"), (K, "7---|---5|6---|--6-")];
    let w4: Bar = &[(H, "6-3-|5-3-|6-3-|5---"), (O, "----|----|----|--5-"), (S, "----|8--2|----|8---"), (K, "7--5|--5-|--7-|----")];
    let w7: Bar = &[(H, "6-3-|5-3-|----|----"), (S, "----|8---|3-4-|5678"), (K, "7---|---5|7---|7---")];
    w.section("Verse 2", "4/4", &[w0, w1, w2, w3, w2, w1, w4, w7]);
    w.play("Pre-chorus", pre);
    w.section("Chorus 2", "4/4", &[c0, c1, c2, c3, c4, c2, c1, fill2]);

    // Bridge: half time and plenty of air.
    let b0: Bar = &[(C2, "8---|----|----|----"), (R, "----|5---|5-3-|5---"), (S, "----|----|8---|----"), (K, "8---|----|----|--5-")];
    let b1: Bar = &[(R, "5---|5-3-|5---|5-3-"), (S, "----|----|8---|---2"), (K, "7-5-|----|---6|----")];
    let b2: Bar = &[(R, "5-3-|5---|5-3-|5---"), (S, "----|---2|8---|-2--"), (T2, "----|----|----|---4"), (K, "7---|--5-|----|--5-")];
    let b3: Bar = &[(R, "5---|5---|----|----"), (S, "----|----|8---|----"), (T1, "----|----|---5|-5--"), (T2, "----|----|----|--6-"), (K, "7---|---5|----|5---")];
    w.section("Bridge", "4/4", &[b0, b1, b2, b3, b1, b2, p3, p4]);

    // Last chorus: the kick goes to four on the floor under off-beat hats.
    let l0: Bar = &[(C1, "9---|----|----|----"), (O, "--6-|--6-|--6-|--6-"), (H, "----|6---|6---|6---"), (S, "----|9---|----|9--2"), (K, "9---|8---|8---|8---")];
    let l1: Bar = &[(O, "--6-|--6-|--6-|--6-"), (H, "6---|6---|6---|6---"), (S, "----|9---|-2-2|9---"), (K, "8---|8---|8---|8-6-")];
    let l2: Bar = &[(O, "--6-|--6-|--6-|--6-"), (H, "6---|6---|6---|6---"), (S, "---2|9--2|----|9--2"), (K, "8---|8---|8--6|8---")];
    w.section("Last chorus", "4/4", &[l0, l1, l2, c3, c4, l1, l2, fill2]);

    let out: Bar = &[(SE, "7-4-|7-4-|----|----"), (S, "----|9---|5678|----"), (T1, "----|----|----|77--"), (T2, "----|----|----|--89"), (K, "8---|--7-|7---|7---")];
    let end: Bar = &[(C1, "9---|----|----|----"), (C2, "8---|----|----|----"), (K, "9---|----|----|----")];
    w.section("Outro", "4/4", &[c0, c2, c1, c3, c4, l1, l2, out]);
    w.section("Ending", "4/4", &[end, REST]);
    w.song
}

/// Kick the Door In: a 3-3-2 floor-tom call, a riff that stops and answers
/// itself, crash-ridden choruses, a heavy half-time bridge.
#[rustfmt::skip]
fn rock() -> Song {
    let feel = Feel { kick: 0., snare: 3., cymbals: -2., swing: 0., loose: 3. };
    let mut w = Writer::new("Kick the Door In", "Rock", "Hard Rock", 132., feel);

    let i1: Bar = &[(T2, "8--6|--7-|8--6|--7-"), (K, "8---|----|8---|----")];
    let i2: Bar = &[(T2, "8--6|--7-|8-66|--7-"), (T1, "----|----|----|6---"), (K, "8---|----|8---|----")];
    let i3: Bar = &[(T2, "8--6|--7-|8--6|--7-"), (S, "----|8---|----|8---"), (K, "8---|--6-|8---|--6-")];
    let i4: Bar = &[(S, "8---|33--|f---|5678"), (T2, "--7-|--77|--7-|----"), (K, "8---|8---|8---|8---")];
    w.section("Intro", "4/4", &[i1, i2, i3, i4]);

    // Riff: two bars of drive, a variation, then a stop and an answer.
    let r0: Bar = &[(C1, "9---|----|----|----"), (SE, "--4-|7-4-|7-4-|7-4-"), (S, "----|9---|----|9---"), (K, "9---|--8-|-8--|--7-")];
    let r1: Bar = &[(SE, "7-4-|7-4-|7-4-|7-4-"), (S, "----|9---|---2|9---"), (K, "8-7-|---7|--8-|----")];
    let r2: Bar = &[(SE, "7-4-|7-4-|7-4-|7-4-"), (S, "----|9---|----|9-2-"), (K, "8---|--8-|-8--|---7")];
    let r3: Bar = &[(C1, "8---|--8-|----|----"), (S, "----|----|8-33|----"), (T1, "----|----|----|77--"), (T2, "----|----|----|--88"), (K, "8---|--8-|----|8---")];
    let r4: Bar = &[(SE, "7-4-|7-4-|7-4-|7-4-"), (S, "----|9---|--8-|-8--"), (K, "8---|--8-|8---|--8-")];
    let fill1: Bar = &[(SE, "7-4-|7-4-|----|----"), (S, "----|9---|f-3-|----"), (T1, "----|----|---7|7---"), (T2, "----|----|----|-788"), (K, "8---|--8-|8---|8---")];
    w.section("Riff", "4/4", &[r0, r1, r2, r3, r0, r1, r4, fill1]);

    // Verse: tight hats, and holes in the kick for the guitar.
    let v0: Bar = &[(C1, "7---|----|----|----"), (H, "--3-|6-3-|6-3-|6-3-"), (S, "----|8---|----|8---"), (K, "8---|---7|--7-|----")];
    let v1: Bar = &[(H, "6-3-|6-3-|6-3-|6-3-"), (S, "----|8---|-2--|8---"), (K, "8---|----|7--7|--5-")];
    let v2: Bar = &[(H, "6-3-|6-3-|6-3-|6-3-"), (S, "----|8--2|----|8---"), (K, "8-6-|---7|--7-|----")];
    let v3: Bar = &[(H, "6-3-|6-3-|6---|6---"), (O, "----|----|--6-|----"), (S, "----|8---|----|8-22"), (K, "8---|---7|--7-|----")];
    let v7: Bar = &[(H, "6-3-|6-3-|----|----"), (S, "----|8---|3456|7f--"), (T2, "----|----|----|--88"), (K, "8---|---7|7---|7-7-")];
    w.section("Verse 1", "4/4", &[v0, v1, v2, v3, v2, v1, v3, v7]);

    // Chorus: riding the crash in quarters.
    let h0: Bar = &[(C1, "9---|6---|7---|6---"), (S, "----|9---|----|9---"), (K, "9---|--8-|8-8-|----")];
    let h1: Bar = &[(C1, "7---|6---|7---|6---"), (S, "----|9---|----|9---"), (K, "8--7|--8-|--8-|---7")];
    let h2: Bar = &[(C1, "7---|6---|7---|6---"), (S, "----|9---|---2|9---"), (K, "8-8-|---7|8---|--8-")];
    let h3: Bar = &[(C1, "7---|6---|7---|----"), (C2, "----|----|----|--9-"), (S, "----|9---|----|9---"), (K, "8---|--8-|8-8-|--9-")];
    let h4: Bar = &[(C1, "----|6---|7---|6---"), (S, "----|9---|----|9--2"), (K, "----|--8-|-8--|--7-")];
    let fill2: Bar = &[(S, "8-33|8---|33--|9-9-"), (T1, "----|--77|----|----"), (T2, "----|----|--88|----"), (C1, "----|----|----|9-9-"), (K, "8---|8---|8---|9-9-")];
    w.section("Chorus", "4/4", &[h0, h1, h2, h3, h4, h1, h2, fill1]);
    w.section("Riff 2", "4/4", &[r0, r1, r4, r3]);

    // Verse 2: busier hats and ghosted snare.
    let x1: Bar = &[(H, "6-3-|6-35|6-3-|6-3-"), (S, "--2-|8---|-2--|8--2"), (K, "8--7|----|--7-|-5--")];
    let x2: Bar = &[(H, "6-35|6-3-|6-3-|6-35"), (S, "----|8--2|-2-2|8---"), (K, "8---|--7-|7--7|----")];
    w.section("Verse 2", "4/4", &[v0, x1, x2, v3, x2, x1, v2, v7]);
    w.section("Chorus 2", "4/4", &[h0, h2, h1, h3, h4, h2, h1, fill2]);

    // Bridge: half time over a floor-tom pulse, then a climb.
    let b0: Bar = &[(C1, "9---|----|----|----"), (T2, "--4-|6-4-|6-4-|6-46"), (S, "----|----|9---|----"), (K, "9---|---6|----|--7-")];
    let b1: Bar = &[(T2, "7-4-|6-46|6-4-|6-4-"), (S, "----|----|9---|----"), (K, "8--7|----|--7-|----")];
    let b2: Bar = &[(T2, "7-4-|6-4-|6-4-|6-4-"), (S, "----|----|9---|---5"), (K, "8---|---6|---7|----")];
    let b3: Bar = &[(T2, "7-4-|6---|----|----"), (S, "----|----|9--3|3---"), (T1, "----|----|----|-77-"), (K, "8---|----|7---|---7")];
    let b6: Bar = &[(S, "4-4-|5-5-|5-5-|6-6-"), (T2, "4-4-|5-5-|5-5-|6-6-"), (K, "8---|8---|8---|8---")];
    let b7: Bar = &[(S, "5566|6677|7788|8899"), (K, "8-8-|8-8-|8-8-|8-8-")];
    w.section("Bridge", "4/4", &[b0, b1, b2, b3, b1, b2, b6, b7]);

    // Solo: ride bell, moving to the off-beats to lift the second half.
    let s0: Bar = &[(C1, "9---|----|----|----"), (B, "----|6---|7---|6---"), (R, "--4-|--4-|--4-|--4-"), (S, "----|9---|-2--|9---"), (K, "9--7|--7-|--8-|----")];
    let s1: Bar = &[(B, "7---|6---|7---|6---"), (R, "--4-|--4-|--4-|--4-"), (S, "----|9---|----|9--2"), (K, "8---|--77|8---|--7-")];
    let s2: Bar = &[(R, "5---|5---|5---|5---"), (B, "--7-|--7-|--7-|--7-"), (S, "----|9---|--2-|9---"), (K, "8-7-|---7|--8-|---7")];
    let s3: Bar = &[(R, "6---|6---|----|----"), (S, "----|9---|8-33|8-33"), (T2, "----|----|-7--|-7--"), (K, "8---|--7-|7---|7---")];
    let s4: Bar = &[(C2, "9---|----|----|----"), (R, "----|5---|5---|5---"), (B, "--7-|--7-|--7-|--7-"), (S, "----|9---|----|9---"), (K, "8---|--77|--8-|---7")];
    w.section("Guitar solo", "4/4", &[s0, s1, r2, s3, s4, s2, s1, fill2]);

    w.section("Last chorus", "4/4", &[h0, h1, h2, h3, h4, h2, r4, fill2]);
    let stabs: Bar = &[(C1, "9--9|--9-|----|----"), (S, "9--9|--9-|5678|----"), (T1, "----|----|----|77--"), (T2, "----|----|----|--99"), (K, "9--9|--9-|7---|7---")];
    let end: Bar = &[(C1, "9---|----|----|----"), (C2, "9---|----|----|----"), (K, "9---|----|----|----")];
    w.section("Outro", "4/4", &[r0, r1, r4, stabs]);
    w.section("Ending", "4/4", &[end, REST]);
    w.song
}

/// Orbit in Seven: 7/8 verses counted 2+2+3 with a linear answer bar, a
/// half-time 4/4 chorus, a melodic 5/4 bridge, china hits in threes, and a
/// solo where the ride plays threes across the bar.
#[rustfmt::skip]
fn progressive() -> Song {
    let feel = Feel { kick: 0., snare: 2., cymbals: -1., swing: 0., loose: 2. };
    let mut w = Writer::new("Orbit in Seven", "Progressive", "Progressive 7/8", 138., feel);

    let i1: Bar = &[(T2, "7-4-|6-4-|6-4-5-"), (K, "8---|----|7-----")];
    let i2: Bar = &[(T2, "7-4-|--4-|6-4---"), (T1, "----|6---|----6-"), (K, "8---|--6-|7-----")];
    let i3: Bar = &[(T2, "7-44|--4-|6-44--"), (T1, "----|6---|----66"), (K, "8---|--6-|7--6--")];
    let vfill: Bar = &[(H, "6-3-|6---|------"), (S, "----|8-33|7-----"), (T1, "----|----|-77---"), (T2, "----|----|---788"), (K, "8---|--7-|7--7--")];
    w.section("Intro", "7/8", &[i1, i2, i3, vfill]);

    let v0: Bar = &[(C1, "8---|----|------"), (H, "--3-|6-3-|6-3-5-"), (S, "----|8---|----8-"), (K, "8---|--7-|7-----")];
    let v1: Bar = &[(H, "6-3-|6-34|6-3-5-"), (S, "---2|8---|-2--8-"), (K, "8--7|----|7--7--")];
    let v2: Bar = &[(H, "6-3-|6-3-|6-3-5-"), (S, "----|8--2|----8-"), (K, "8---|---7|7-7---")];
    // Linear: no two limbs together.
    let v3: Bar = &[(H, "-63-|-6-3|-6----"), (S, "----|8---|--2-8-"), (K, "8--7|--7-|7--7-7")];
    let v5: Bar = &[(H, "6-3-|6-3-|6-3---"), (O, "----|----|----5-"), (S, "----|8---|-2--8-"), (K, "8-7-|---7|7-----")];
    w.section("Verse 1", "7/8", &[v0, v1, v2, v3, v2, v1, v5, vfill]);

    let c0: Bar = &[(C1, "9---|----|----|----"), (R, "----|6-4-|6-4-|6-4-"), (S, "----|----|9---|----"), (K, "9--8|--8-|---7|--7-")];
    let c1: Bar = &[(B, "7--7|--7-|----|7---"), (R, "----|----|6-4-|--4-"), (S, "----|---2|9---|-2-2"), (K, "8---|--8-|-7--|--7-")];
    let c2: Bar = &[(C2, "8---|----|----|----"), (R, "--4-|6-4-|6-4-|6-4-"), (S, "----|----|9--2|----"), (K, "8--8|--8-|----|-88-")];
    let c3: Bar = &[(R, "6-4-|6-4-|6---|----"), (SP, "----|----|----|--6-"), (S, "----|----|9-33|7---"), (K, "8---|--8-|-7--|--8-")];
    let cfill: Bar = &[(R, "6-4-|6-4-|----|----"), (S, "----|----|9-66|----"), (T1, "----|----|----|766-"), (T2, "----|----|----|---8"), (K, "8---|--8-|-7--|7---")];
    w.section("Chorus", "4/4", &[c0, c1, c2, c3, c0, c1, c2, cfill]);

    let q0: Bar = &[(C2, "7---|----|------"), (R, "--4-|--4-|--4-4-"), (B, "----|7---|7-----"), (S, "----|8--2|----8-"), (K, "8---|--7-|7-7---")];
    let q1: Bar = &[(B, "7---|7---|7-----"), (R, "--4-|--4-|--4-4-"), (S, "----|8--2|-2--8-"), (K, "8--7|---7|--7--7")];
    let q2: Bar = &[(B, "7---|7---|7-----"), (R, "--4-|--4-|--4-4-"), (S, "--2-|8---|-2--8-"), (K, "8---|--7-|7-7---")];
    // The ride and kick in threes over the seven.
    let q3: Bar = &[(R, "6--6|--6-|-6--6-"), (S, "----|8--2|----8-"), (K, "8--8|--8-|-8----")];
    w.section("Verse 2", "7/8", &[q0, q1, v3, q3, q2, q1, v3, vfill]);
    w.section("Chorus 2", "4/4", &[c0, c2, c1, c3, c0, c2, c1, cfill]);

    // Bridge in five, 3+2: a ride groove answered by a tom melody.
    let b0: Bar = &[(C1, "8---|----|----|----|----"), (R, "--4-|6-4-|6-4-|--4-|6-4-"), (B, "----|----|----|7---|----"), (S, "----|----|8---|----|8---"), (K, "8---|--7-|----|7---|--5-")];
    let b1: Bar = &[(R, "6-4-|6-4-|6-4-|--4-|6-4-"), (B, "----|----|----|7---|----"), (S, "---2|-2--|8--2|----|8-2-"), (K, "8--7|----|--7-|7---|----")];
    let b2: Bar = &[(F, "4---|4---|4---|4---|4---"), (T1, "----|6---|----|--6-|----"), (T2, "--6-|--6-|--5-|6---|--66"), (S, "----|----|8---|----|8---"), (K, "8---|----|7---|----|7---")];
    let b3: Bar = &[(F, "4---|4---|4---|4---|4---"), (T1, "--5-|6-6-|----|6---|----"), (T2, "----|----|--6-|--6-|--5-"), (S, "----|----|8---|----|8---"), (K, "8---|--6-|----|7---|----")];
    let bfill: Bar = &[(R, "6-4-|6-4-|6---|----|----"), (S, "----|----|8---|7-33|----"), (T1, "----|----|----|-7--|77--"), (T2, "----|----|----|----|--88"), (K, "8---|--7-|----|7---|7---")];
    w.section("Bridge in 5", "5/4", &[b0, b1, b2, b1, b0, b3, b2, bfill]);

    // Unison hits, 3+3+3+3+2+2, with ghost notes filling the gaps.
    let u1: Bar = &[(CH, "9--9|--9-|-9--|9-9-"), (K, "9--9|--9-|-9--|9-9-")];
    let u2: Bar = &[(CH, "9--9|--9-|-9--|9-9-"), (K, "9--9|--9-|-9--|9-9-"), (S, "-22-|22-2|2-22|-2-2")];
    let u3: Bar = &[(CH, "9--9|--9-|-9--|----"), (K, "9--9|--9-|-9--|7-7-"), (S, "-33-|33-3|3-33|7f78")];
    let u4: Bar = &[(CH, "9--9|--9-|----|----"), (K, "9--9|--9-|7---|7---"), (S, "-22-|22-2|5566|7789")];
    w.section("Unison hits", "4/4", &[u1, u2, u3, u4]);
    w.section("Solo", "7/8", &[q0, q1, q2, q3, q1, q2, v3, vfill, q0, q2, q3, q1, v5, q3, v3, vfill]);

    // Last chorus: half time once more, then the backbeat doubles up.
    let z0: Bar = &[(C1, "9---|6---|7---|6---"), (S, "----|9---|----|9---"), (K, "9--8|--8-|--88|--8-")];
    let z1: Bar = &[(C1, "7---|6---|7---|6---"), (S, "----|9---|----|9--2"), (K, "8-88|--8-|8--8|--7-")];
    let z2: Bar = &[(C1, "7---|6---|7---|----"), (CH, "----|----|----|--9-"), (S, "----|9---|-2--|9---"), (K, "8--8|--8-|--8-|--9-")];
    w.section("Last chorus", "4/4", &[c0, c1, c2, c3, c0, c2, c1, cfill, z0, z1, z0, z2, z1, z0, z1, u4]);
    let end: Bar = &[(C1, "9---|----|----|----"), (CH, "9---|----|----|----"), (K, "9---|----|----|----")];
    w.section("Ending", "4/4", &[end, REST]);
    w.song
}

/// Late for Dinner: lightly swung 16ths, whispered ghost notes, backbeats that
/// slip off the beat every other bar, and a break built on displacement.
#[rustfmt::skip]
fn funk() -> Song {
    let feel = Feel { kick: 0., snare: 6., cymbals: 0., swing: 11., loose: 3. };
    let mut w = Writer::new("Late for Dinner", "Funk", "Funk", 98., feel);

    let i1: Bar = &[(H, "6343|5343|6343|5343"), (K, "8--7|----|--8-|----")];
    let a: Bar = &[(H, "6343|5343|6343|5343"), (S, "----|9--2|-2--|9--2"), (K, "8--7|----|--8-|-7--")];
    // The second backbeat lands a 16th late, the hat barks after it.
    let b: Bar = &[(H, "6343|5343|6343|5---"), (O, "----|----|----|--6-"), (S, "----|9--2|-2-2|-9--"), (K, "8-7-|---7|--8-|8---")];
    let c: Bar = &[(H, "6-43|5-43|6-43|5-43"), (S, "--2-|9--2|-2-2|9---"), (K, "8--7|--7-|---7|--7-")];
    let d: Bar = &[(H, "6-4-|5-4-|6-4-|5---"), (S, "----|9-2-|2-9-|-2-9"), (K, "8---|---7|-7--|7---")];
    let fill1: Bar = &[(H, "6343|5343|----|----"), (S, "----|9--2|7--7|---8"), (T1, "----|----|-6--|6---"), (T2, "----|----|----|-7--"), (K, "8--7|----|--8-|--8-")];
    // A fill that is mostly a gap: flam, breath, open hat.
    let fill2: Bar = &[(H, "6343|5343|6343|----"), (O, "----|----|----|---7"), (S, "----|9--2|-2-2|f---"), (K, "8--7|----|--8-|---8")];
    w.section("Intro", "4/4", &[i1, a, b, fill2]);
    w.section("Verse 1", "4/4", &[a, b, c, d, a, b, c, fill1]);

    // Chorus: off-beat open hats traded with a cowbell line.
    let h0: Bar = &[(C1, "8---|----|----|----"), (O, "--6-|--6-|--6-|--6-"), (H, "----|6---|6---|6---"), (S, "----|9--2|-2--|9---"), (K, "8---|--7-|-8--|--7-")];
    let h1: Bar = &[(O, "--6-|--6-|--6-|--6-"), (H, "6---|6---|6---|6---"), (S, "---2|9--2|-2-2|9--2"), (K, "8--7|---7|--8-|---7")];
    let h2: Bar = &[(CB, "7--5|--6-|7--5|--6-"), (F, "--4-|--4-|--4-|--4-"), (S, "----|9--2|-2--|9---"), (K, "8---|--7-|-8--|--7-")];
    let h3: Bar = &[(H, "6343|5---|----|----"), (C1, "----|----|--8-|-8--"), (S, "----|9--2|--8-|-8--"), (K, "8--7|----|--9-|-9--")];
    let h4: Bar = &[(CB, "7--5|--6-|-5-7|--5-"), (F, "--4-|--4-|--4-|--4-"), (S, "---2|9---|2--2|9---"), (K, "8--7|----|--8-|-7--")];
    w.section("Chorus", "4/4", &[h0, h1, h2, h3, h0, h1, h4, fill2]);

    let e1: Bar = &[(H, "6-43|5-43|6-43|5-43"), (S, "-2-2|9--2|-2-2|9-2-"), (K, "8-78|----|--8-|-7--")];
    let e2: Bar = &[(H, "6343|5-43|6343|5---"), (O, "----|----|----|--6-"), (S, "--2-|9--2|2--9|-2--"), (K, "8--7|--7-|-8--|7---")];
    w.section("Verse 2", "4/4", &[e1, b, c, e2, a, d, e1, fill1]);
    w.section("Chorus 2", "4/4", &[h0, h1, h2, h3, h0, h4, h1, fill1]);

    // Break: displaced backbeats, a tom answer, a stop, and back from nothing.
    let k1: Bar = &[(H, "6-4-|6-4-|6-4-|6-4-"), (S, "---2|-9-2|2--9|-22-"), (K, "8-8-|---7|-88-|----")];
    let k2: Bar = &[(H, "6-4-|6-4-|6-4-|6---"), (S, "---2|9---|-2-9|--92"), (K, "8---|--8-|8-7-|----")];
    let k3: Bar = &[(F, "4---|4---|4---|4---"), (T1, "----|--6-|----|-6--"), (T2, "--7-|---7|--7-|--77"), (S, "----|9---|----|9---"), (K, "8---|----|8--7|----")];
    let k4: Bar = &[(F, "----|4---|4---|4---"), (C2, "8---|----|----|----"), (S, "9---|----|----|---2"), (K, "9---|----|----|----")];
    let d1: Bar = &[(F, "--4-|--4-|--4-|--4-"), (X, "----|6---|----|6---"), (K, "7---|----|--7-|----")];
    let d2: Bar = &[(H, "3-2-|3-2-|3-2-|3-23"), (X, "----|6---|---4|6---"), (K, "7--5|----|--7-|-5--")];
    let d3: Bar = &[(H, "5343|5343|6343|6343"), (S, "----|7--2|-2--|7--2"), (K, "8--7|----|--8-|-7--")];
    let d4: Bar = &[(S, "2233|4455|5667|78--"), (T2, "----|----|----|--89"), (K, "8---|8---|8---|8---")];
    w.section("Drum break", "4/4", &[k1, k2, k3, k4, d1, d2, d3, d4]);
    w.section("Last chorus", "4/4", &[h0, h1, h2, h3, h0, h2, h4, fill1]);

    let hits: Bar = &[(H, "6343|5---|----|----"), (C1, "----|--8-|-8--|8---"), (S, "----|9---|-8--|8---"), (K, "8--7|--9-|-9--|9---")];
    let end: Bar = &[(C1, "9---|----|----|----"), (S, "9---|----|----|----"), (K, "9---|----|----|----")];
    w.section("Outro", "4/4", &[a, c, e2, hits]);
    w.section("Ending", "4/4", &[end, REST]);
    w.song
}

/// Quarter Past Midnight: a 32-bar AABA tune. The ride phrase itself keeps
/// changing, the bass drum is feathered, snare and kick comp in
/// conversation, the band figure returns in bar 4 of every A, and the
/// traded fours develop a motif.
#[rustfmt::skip]
fn jazz() -> Song {
    let feel = Feel { kick: 3., snare: 6., cymbals: -3., swing: 0., loose: 5. };
    let mut w = Writer::new("Quarter Past Midnight", "Jazz", "Jazz Swing", 168., feel);

    let t1: Bar = &[(R, "4--|4-3|4--|4-3"), (F, "---|4--|---|4--"), (K, "1--|1--|1--|1--")];
    let t2: Bar = &[(R, "4--|4--|4-3|4--"), (F, "---|4--|---|4--"), (K, "1--|1--|1--|1--"), (S, "---|--3|---|---")];
    let t3: Bar = &[(R, "4--|4-3|4--|4-3"), (F, "---|4--|---|4--"), (K, "1--|1--|1--|1-4"), (S, "---|---|--4|---")];
    let t4: Bar = &[(R, "4-3|4--|4--|4-3"), (F, "---|4--|---|4--"), (K, "1--|1--|1--|1--"), (S, "---|-2-|---|--4")];
    let t5: Bar = &[(R, "4--|4-3|4-3|4--"), (F, "---|4--|---|4--"), (K, "1--|1-5|---|1--"), (S, "---|---|---|--3")];
    let t6: Bar = &[(R, "4--|4--|4--|4--"), (F, "---|4--|---|4--"), (K, "1--|--4|1--|--4"), (S, "-23|---|-23|---")];
    let t7: Bar = &[(R, "4--|4-3|4--|4-3"), (F, "---|4--|---|4--"), (K, "1--|1--|--5|---"), (S, "---|--4|---|---")];
    let top: Bar = &[(C1, "4--|---|---|---"), (R, "---|4-3|4--|4-3"), (F, "---|4--|---|4--"), (K, "4--|1--|1--|1--")];
    // The band figure: snare, then kick and crash into the next bar.
    let fig: Bar = &[(R, "4--|4-3|4--|4--"), (C2, "---|---|---|--4"), (F, "---|4--|---|4--"), (S, "---|---|--6|---"), (K, "1--|1--|---|--6")];
    let turn: Bar = &[(R, "4--|4--|4-3|4--"), (F, "---|4--|---|4--"), (S, "---|---|-35|-35"), (K, "1--|1--|4--|4--")];
    let turn2: Bar = &[(R, "4--|4-3|4--|---"), (F, "---|4--|---|4--"), (S, "---|---|---|345"), (K, "1--|1--|1--|--6")];
    let fill1: Bar = &[(R, "4--|4-3|---|---"), (F, "---|4--|---|4--"), (S, "---|---|345|---"), (T1, "---|---|---|56-"), (T2, "---|---|---|--6"), (K, "1--|1--|---|---")];
    let fill2: Bar = &[(F, "---|4--|---|4--"), (S, "5-3|-5-|3-5|---"), (T2, "---|5-5|-5-|--6"), (K, "4--|---|---|5--")];
    w.section("Intro", "4/4", &[t1, t2, t4, fill1]);

    let head_a = w.section("Head A A", "4/4", &[top, t2, t1, fig, t4, t2, t3, turn, t1, t4, t2, fig, t5, t2, t7, turn2]);

    // The bridge drops to closed hats and cross-stick.
    let b0: Bar = &[(H, "4--|4-3|4--|4-3"), (X, "---|---|---|4--"), (K, "4--|1--|1--|1--")];
    let b1: Bar = &[(H, "4--|4-3|4-3|4--"), (X, "---|--4|---|4--"), (K, "1--|1--|1--|1--")];
    let b2: Bar = &[(H, "4-3|4--|4--|4-3"), (X, "---|---|--4|---"), (K, "1--|1--|1--|1-4")];
    let b3: Bar = &[(H, "4--|4-3|4--|4-3"), (X, "--4|---|4--|---"), (K, "1--|1-4|---|1--")];
    let head_b = w.section("Head B A", "4/4", &[b0, b1, b2, b3, b0, b2, b1, fill1, top, t4, t3, fig, t2, t5, t4, turn]);

    // Solos: busier comping, triplets split between hands and foot.
    let y1: Bar = &[(R, "4--|4-3|4--|4-3"), (F, "---|4--|---|4--"), (K, "1--|1--|1--|1--"), (S, "---|-34|---|-34")];
    let y2: Bar = &[(R, "4--|4--|4--|4-3"), (F, "---|4--|---|4--"), (K, "1-5|---|1-5|---"), (S, "---|--5|---|--5")];
    let y3: Bar = &[(R, "4--|4-3|4--|4-3"), (F, "---|4--|---|4--"), (K, "1--|1--|1--|1-5"), (S, "4--|-4-|--4|---")];
    let y4: Bar = &[(R, "4--|4--|---|4-3"), (F, "---|4--|---|4--"), (K, "4-4|---|---|1--"), (S, "---|4-4|---|---"), (T2, "---|---|4-4|---")];
    w.section("Solo chorus 1", "4/4", &[top, t4, t2, t5, t1, t7, t3, turn, t2, t6, t4, t1, t5, t3, t7, fill1]);
    w.section("Solo chorus 1b", "4/4", &[top, t3, t6, t2, t7, t4, t5, turn2, t1, y1, t2, t6, t3, t5, t4, turn]);
    w.section("Solo chorus 2", "4/4", &[top, y1, t5, y3, t2, y2, t6, turn2, t4, y1, y4, t3, t7, y3, y2, fill1]);
    w.section("Solo chorus 2b", "4/4", &[top, y2, t4, y4, y3, t6, y1, turn, y2, t7, y3, y4, t1, y2, y1, fill2]);

    // Fours: a two-beat idea, moved to the toms, broken up and resolved.
    let s1: Bar = &[(F, "---|4--|---|4--"), (S, "6-3|-35|---|5-3"), (K, "---|---|5--|---")];
    let s2: Bar = &[(F, "---|4--|---|4--"), (S, "6-3|-35|---|---"), (T1, "---|---|---|6-4"), (K, "---|---|5--|---")];
    let s3: Bar = &[(F, "---|4--|---|4--"), (S, "-3-|-3-|-3-|-3-"), (T1, "6-4|---|6-4|---"), (T2, "---|6-4|---|6-4")];
    let s4: Bar = &[(F, "---|4--|---|4--"), (S, "345|345|456|7--"), (C1, "---|---|---|--7"), (K, "---|---|---|--7")];
    let u1: Bar = &[(F, "---|4--|---|4--"), (S, "---|---|--5|---"), (T2, "---|--5|---|---"), (K, "6--|---|---|6--")];
    let u2: Bar = &[(F, "---|4--|---|4--"), (S, "5-5|---|5-5|---"), (T2, "---|5-5|---|5-5")];
    let u3: Bar = &[(F, "---|4--|---|4--"), (S, "456|-5-|456|-5-"), (K, "---|5-5|---|5-5")];
    let u4: Bar = &[(F, "---|4--|---|4--"), (S, "567|---|---|f--"), (T1, "---|567|---|---"), (T2, "---|---|567|---"), (K, "5--|---|---|6--")];
    w.section("Trading fours", "4/4", &[top, t4, y1, fig, s1, s2, s3, s4, t1, y2, t7, turn, u1, u2, u3, u4]);

    w.play("Head out A A", head_a);
    w.play("Head out B A", head_b);
    let end: Bar = &[(C1, "6--|---|---|---"), (S, "6--|---|---|---"), (K, "7--|---|---|---")];
    w.section("Ending", "4/4", &[t1, turn, turn2, end, REST]);
    w.song
}

/// Mud on My Boots: a laid-back 12-bar shuffle. The kick walks into the IV
/// and V, the second solo digs into a double shuffle, and the stop-time
/// chorus answers its own hits.
#[rustfmt::skip]
fn blues() -> Song {
    let feel = Feel { kick: 2., snare: 10., cymbals: 0., swing: 0., loose: 4. };
    let mut w = Writer::new("Mud on My Boots", "Blues", "Blues Shuffle", 116., feel);

    let top: Bar = &[(C1, "8--|---|---|---"), (H, "--3|5-3|6-3|5-3"), (S, "---|9--|---|9--"), (K, "8--|---|7-5|---")];
    let a: Bar = &[(H, "6-3|5-3|6-3|5-3"), (S, "---|9--|---|9--"), (K, "8--|---|7-5|---")];
    let b: Bar = &[(H, "6-3|5-3|6-3|5-3"), (S, "---|9-2|--2|9--"), (K, "8--|--6|7--|---")];
    let c: Bar = &[(H, "6-3|5-3|6-3|5-3"), (S, "--2|9--|--2|9-2"), (K, "8--|---|7--|--6")];
    let d: Bar = &[(H, "6-3|5-3|6-3|5--"), (O, "---|---|---|--6"), (S, "---|9--|---|9--"), (K, "8-6|---|7-5|---")];
    let g: Bar = &[(H, "6-3|5-3|6-3|5-3"), (S, "---|9--|-2-|9-2"), (K, "8--|--6|--7|---")];
    // Bar 4: walks into the IV chord.
    let e: Bar = &[(H, "6-3|5-3|6--|---"), (S, "---|9--|-35|7--"), (T2, "---|---|---|--6"), (K, "8--|--6|7--|---")];
    let iv: Bar = &[(C2, "6--|---|---|---"), (H, "--3|5-3|6-3|5-3"), (S, "---|9--|---|9-2"), (K, "8--|--6|7--|--5")];
    let five: Bar = &[(C1, "7--|---|---|---"), (H, "--3|5-3|6-3|5-3"), (S, "---|9--|--2|9--"), (K, "8-6|---|7--|--6")];
    let turn1: Bar = &[(H, "6-3|5-3|---|---"), (S, "---|9--|7-5|---"), (T1, "---|---|---|7-5"), (K, "8--|---|7--|7--")];
    let turn2: Bar = &[(H, "6-3|5-3|---|---"), (S, "---|9--|345|678"), (K, "8--|---|7--|7--")];
    let turn3: Bar = &[(H, "6-3|5--|---|---"), (S, "---|9-3|---|f-5"), (T2, "---|---|7-5|---"), (K, "8--|---|---|7--")];
    w.section("Intro", "4/4", &[five, b, d, turn2]);
    w.section("Head", "4/4", &[top, b, a, e, iv, c, a, d, five, g, b, turn1]);
    w.section("Head 2", "4/4", &[top, c, g, e, iv, b, c, d, five, b, g, turn3]);

    // First solo: ride, with the hi-hat foot on two and four.
    let r0: Bar = &[(C1, "8--|---|---|---"), (R, "--3|5-3|5-3|5-3"), (F, "---|4--|---|4--"), (S, "---|9--|---|9--"), (K, "8--|--6|7--|---")];
    let r1: Bar = &[(R, "5-3|5-3|5-3|5-3"), (F, "---|4--|---|4--"), (S, "---|9-2|---|9--"), (K, "8--|---|7-5|--6")];
    let r2: Bar = &[(R, "5-3|5-3|5-3|5-3"), (F, "---|4--|---|4--"), (S, "--2|9--|--2|9-2"), (K, "8-6|---|7--|---")];
    let r3: Bar = &[(R, "5-3|5-3|5--|---"), (F, "---|4--|---|4--"), (S, "---|9--|---|7-5"), (T2, "---|---|-57|---"), (K, "8--|--6|7--|7--")];
    let r4: Bar = &[(C2, "7--|---|---|---"), (R, "--3|5-3|5-3|5-3"), (F, "---|4--|---|4--"), (S, "---|9--|-2-|9-2"), (K, "8--|---|7-5|---")];
    w.section("Guitar solo", "4/4", &[r0, r1, r2, r3, r4, r2, r1, r2, r0, r1, r2, turn1]);

    // Second solo: double shuffle on the snare, bell on the beat.
    let q0: Bar = &[(C1, "9--|---|---|---"), (B, "---|6--|6--|6--"), (F, "---|4--|---|4--"), (S, "--2|9-2|2-2|9-2"), (K, "9--|6--|8--|6--")];
    let q1: Bar = &[(B, "6--|6--|6--|6--"), (F, "---|4--|---|4--"), (S, "2-2|9-2|2-2|9-2"), (K, "8--|6--|8--|6--")];
    let q2: Bar = &[(B, "6--|6--|6--|6--"), (F, "---|4--|---|4--"), (S, "2-2|9-2|2-3|9-3"), (K, "8--|6-6|8--|6-6")];
    let q3: Bar = &[(B, "6--|6--|---|---"), (S, "2-2|9-2|7-5|7-5"), (T2, "---|---|-5-|-5-"), (K, "8--|6--|8--|8--")];
    let q4: Bar = &[(C2, "8--|---|---|---"), (B, "---|6--|6--|6--"), (F, "---|4--|---|4--"), (S, "--2|9-2|2-2|9-2"), (K, "8--|6--|8-6|6--")];
    w.section("Guitar solo 2", "4/4", &[q0, q1, q2, q3, q4, q1, q2, q1, q0, q2, q1, turn2]);

    // Stop time: hits, each answered a little more.
    let s1: Bar = &[(C1, "8--|---|---|---"), (S, "8--|---|---|---"), (K, "8--|---|---|---"), (F, "---|4--|4--|4--")];
    let s2: Bar = &[(C1, "8--|---|---|---"), (S, "8--|---|---|-24"), (K, "8--|---|---|---"), (F, "---|4--|4--|4--")];
    let s3: Bar = &[(C1, "8--|---|---|--8"), (S, "8--|---|---|--8"), (K, "8--|---|---|--8"), (F, "---|4--|4--|4--")];
    let s4: Bar = &[(F, "4--|4--|---|---"), (S, "---|--3|-35|789"), (K, "---|---|7--|7--")];
    w.section("Stop time", "4/4", &[s1, s2, s3, s4, r0, r2, r1, r3, r4, r2, r1, turn3]);

    let run: Bar = &[(H, "6--|---|---|---"), (S, "---|787|---|---"), (T1, "---|---|787|---"), (T2, "---|---|---|789"), (K, "8--|7--|7--|7--")];
    let end: Bar = &[(C1, "9--|---|---|---"), (C2, "8--|---|---|---"), (K, "9--|---|---|---")];
    w.section("Head out", "4/4", &[top, b, c, e, iv, g, b, d, five, c, g, run]);
    w.section("Ending", "4/4", &[end, REST]);
    w.song
}

/// Chrome and Neon: arena rock. A tom fanfare, plain verses that leave the
/// room to the snare, a pre-chorus that doubles up and cuts out, and
/// choruses on open hats.
#[rustfmt::skip]
fn eighties() -> Song {
    let feel = Feel { kick: 0., snare: 4., cymbals: 0., swing: 0., loose: 2. };
    let mut w = Writer::new("Chrome and Neon", "80s Rock", "Arena Rock", 126., feel);

    let i1: Bar = &[(T2, "9---|9---|----|8-88"), (T1, "----|----|8-8-|----"), (K, "9---|9---|9---|9---")];
    let i2: Bar = &[(T2, "8-8-|----|8-8-|--88"), (S, "----|9---|----|9---"), (K, "9---|8---|9---|8---")];
    let i3: Bar = &[(T1, "8-8-|----|---8|8-8-"), (T2, "----|8-88|8---|----"), (K, "9---|8---|9---|8---")];
    let i4: Bar = &[(S, "9---|9-9-|7788|----"), (T2, "----|----|----|9---"), (C1, "----|----|----|--9-"), (K, "9---|8---|8---|8-9-")];
    w.section("Intro", "4/4", &[i1, i2, i3, i4]);

    // Verse: nothing fancy, a big two and four.
    let v0: Bar = &[(C1, "9---|----|----|----"), (H, "--5-|6-5-|6-5-|6-5-"), (S, "----|9---|----|9---"), (K, "9---|----|8-8-|----")];
    let v1: Bar = &[(H, "6-5-|6-5-|6-5-|6-5-"), (S, "----|9---|----|9---"), (K, "8---|--7-|8-8-|----")];
    let v2: Bar = &[(H, "6-5-|6-5-|6-5-|6-5-"), (S, "----|9---|----|9---"), (K, "8---|----|8---|--7-")];
    let v3: Bar = &[(H, "6-5-|6-5-|6-5-|6---"), (O, "----|----|----|--7-"), (S, "----|9---|----|9---"), (K, "8-7-|----|8-8-|----")];
    let v4: Bar = &[(H, "6-5-|6-5-|6---|----"), (S, "----|9---|--8-|8---"), (T2, "----|----|----|--88"), (K, "8---|--7-|8---|8---")];
    let v7: Bar = &[(H, "6-5-|6---|----|----"), (S, "----|9---|8-88|----"), (T1, "----|----|----|8-8-"), (K, "8---|--7-|8---|8---")];
    w.section("Verse 1", "4/4", &[v0, v1, v2, v3, v1, v2, v1, v4]);

    let p1: Bar = &[(T2, "6-6-|6-6-|6-6-|6-6-"), (S, "----|8---|----|8---"), (K, "8---|8---|8---|8---")];
    let p2: Bar = &[(T2, "7-6-|7-6-|7-6-|7-6-"), (S, "----|8---|--7-|8---"), (K, "8---|8---|8---|8---")];
    let p3: Bar = &[(S, "7-6-|7-6-|7-7-|8-8-"), (T2, "7---|7---|7---|7---"), (K, "8---|8---|8---|8---")];
    // Four beats of build, a slam on three, and air.
    let p4: Bar = &[(S, "7778|8889|9---|----"), (C2, "----|----|9---|----"), (K, "8---|8---|9---|--8-")];
    let pre = w.section("Pre-chorus", "4/4", &[p1, p2, p3, p4]);

    let c0: Bar = &[(C1, "9---|----|----|----"), (O, "--7-|--7-|--7-|--7-"), (H, "----|5---|5---|5---"), (S, "----|9---|----|9---"), (K, "9---|8---|9---|8---")];
    let c1: Bar = &[(O, "--7-|--7-|--7-|--7-"), (H, "5---|5---|5---|5---"), (S, "----|9---|----|9---"), (K, "9---|8---|9-7-|8---")];
    let c2: Bar = &[(O, "--7-|--7-|--7-|--7-"), (H, "5---|5---|5---|5---"), (S, "----|9---|--7-|9---"), (K, "9---|8-7-|9---|8---")];
    let c3: Bar = &[(O, "--7-|--7-|--7-|----"), (H, "5---|5---|5---|5---"), (C2, "----|----|----|--9-"), (S, "----|9---|----|9---"), (K, "9---|8---|9---|8-9-")];
    let c4: Bar = &[(O, "--7-|--7-|--7-|--7-"), (H, "----|5---|5---|5---"), (S, "----|9---|----|9---"), (K, "----|8---|9-7-|8---")];
    let fill1: Bar = &[(H, "5---|5---|----|----"), (O, "--7-|----|----|----"), (S, "----|9--8|--8-|----"), (T1, "----|----|8---|8---"), (T2, "----|----|----|--99"), (K, "9---|8---|9---|8---")];
    let fill2: Bar = &[(S, "9-88|--88|----|9999"), (T1, "----|8---|8-88|----"), (K, "9---|8---|9---|8---")];
    w.section("Chorus", "4/4", &[c0, c1, c2, c3, c4, c1, c2, fill1]);
    w.section("Verse 2", "4/4", &[v0, v2, v1, v3, v2, v1, v3, v7]);
    w.play("Pre-chorus", pre);
    w.section("Chorus 2", "4/4", &[c0, c2, c1, c3, c4, c2, c1, fill2]);

    // Bridge: kick and rim under held chords, the toms creeping back.
    let b0: Bar = &[(C2, "8---|----|----|----"), (X, "----|----|7---|----"), (F, "----|4---|4---|4---"), (K, "8---|----|----|--6-")];
    let b1: Bar = &[(X, "----|----|7---|----"), (F, "4---|4---|4---|4---"), (K, "7---|----|----|----"), (T2, "----|----|----|--56")];
    let b2: Bar = &[(X, "----|----|7---|--5-"), (F, "4---|4---|4---|4---"), (K, "7---|--6-|----|----")];
    let b3: Bar = &[(X, "----|----|7---|----"), (F, "4---|4---|4---|4---"), (T1, "----|----|--5-|5---"), (T2, "----|----|----|-66-"), (K, "7---|----|----|7---")];
    w.section("Bridge", "4/4", &[b0, b1, b2, b3, p1, p2, p3, p4]);

    let s0: Bar = &[(C1, "9---|----|----|----"), (B, "----|7---|7---|7---"), (R, "--5-|--5-|--5-|--5-"), (S, "----|9---|----|9---"), (K, "9---|--7-|8-8-|----")];
    let s1: Bar = &[(B, "7---|7---|7---|7---"), (R, "--5-|--5-|--5-|--5-"), (S, "----|9---|----|9---"), (K, "8---|--8-|--8-|---7")];
    let s2: Bar = &[(B, "7-7-|7-7-|7-7-|7-7-"), (S, "----|9---|----|9--2"), (K, "8---|--7-|8-8-|----")];
    let s3: Bar = &[(B, "7---|7---|----|----"), (S, "----|9---|8--8|--8-"), (T2, "----|----|-88-|-8-8"), (K, "8---|--7-|8---|8---")];
    w.section("Guitar solo", "4/4", &[s0, s1, s2, s1, s0, s2, s1, s3]);
    w.section("Last chorus", "4/4", &[c0, c1, c2, c3, c4, c2, c1, fill1, c0, c2, c1, c3, c4, c1, c2, fill2]);

    let out: Bar = &[(C1, "9---|--9-|----|----"), (S, "9---|--9-|7788|8899"), (K, "9---|--9-|8---|8---")];
    let end: Bar = &[(C1, "9---|----|----|----"), (C2, "9---|----|----|----"), (K, "9---|----|----|----")];
    w.section("Outro", "4/4", &[v0, v3, i2, out]);
    w.section("Ending", "4/4", &[end, REST]);
    w.song
}

/// The Lighthouse Keeper: a slow-burning epic. Mallet toms and ride in
/// 12/8, a theme in 9/8 counted 2+2+2+3, a half-time chorus, a near-silent
/// middle, and a galloping 4/4 finale.
#[rustfmt::skip]
fn lighthouse() -> Song {
    let feel = Feel { kick: 0., snare: 5., cymbals: 0., swing: 0., loose: 4. };
    let mut w = Writer::new("The Lighthouse Keeper", "Progressive", "Symphonic Prog", 126., feel);

    let i1: Bar = &[(T2, "5--|--4|5--|---"), (F, "---|4--|---|4--"), (K, "6--|---|6--|---")];
    let i2: Bar = &[(T2, "5--|-4-|5--|---"), (T1, "---|--4|---|4--"), (F, "---|4--|---|4--"), (K, "6--|---|6--|---")];
    let i3: Bar = &[(R, "4--|4--|4--|4--"), (T2, "5-4|--4|5--|-4-"), (T1, "---|4--|--4|--4"), (K, "6--|---|6--|---")];
    let i4: Bar = &[(R, "4-3|4-3|4-3|4--"), (T2, "5--|--4|5--|--5"), (T1, "---|4--|---|-4-"), (F, "---|4--|---|4--"), (K, "6--|--5|6--|---")];
    let swell: Bar = &[(S, "222|333|344|456"), (K, "6--|6--|6--|6--")];
    w.section("Intro", "12/8", &[i1, i2, i1, i2, i3, i4, i3, swell]);

    let v0: Bar = &[(C2, "6--|---|---|---"), (R, "--4|5-4|5-4|5-4"), (X, "---|6--|---|6--"), (F, "---|4--|---|4--"), (K, "7--|--5|7--|---")];
    let v1: Bar = &[(R, "5-4|5-4|5-4|5-4"), (X, "---|6--|--4|6--"), (F, "---|4--|---|4--"), (K, "7-5|---|-6-|---")];
    let v2: Bar = &[(R, "5-4|54-|5-4|5-4"), (X, "---|6-4|---|6--"), (F, "---|4--|---|4--"), (K, "7--|--6|7--|--5")];
    let v3: Bar = &[(R, "5-4|5--|5--|---"), (X, "---|6--|---|---"), (S, "---|---|-34|---"), (T1, "---|---|---|55-"), (T2, "---|---|---|--6"), (K, "7--|---|6--|6--")];
    let v4: Bar = &[(R, "5-4|5-4|5-4|5--"), (SP, "---|---|---|--5"), (X, "---|6--|-4-|6--"), (F, "---|4--|---|4--"), (K, "7--|--5|7-5|---")];
    w.section("Verse 1", "12/8", &[v0, v1, v2, v4, v1, v2, v1, v3]);

    // Theme: 2+2+2+3.
    let n0: Bar = &[(C1, "9-|--|--|---"), (SE, "--|7-|7-|7-4"), (S, "--|8-|--|8--"), (K, "9-|-7|8-|--7")];
    let n1: Bar = &[(SE, "7-|7-|7-|7-4"), (S, "--|8-|--|8--"), (K, "8-|-7|8-|--7")];
    let n2: Bar = &[(SE, "74|7-|74|7-4"), (S, "--|8-|-2|8--"), (K, "87|--|87|-7-")];
    let n3: Bar = &[(SE, "7-|7-|--|---"), (S, "--|8-|77|---"), (T1, "--|--|--|77-"), (T2, "--|--|--|--8"), (K, "8-|-7|8-|8--")];
    let n4: Bar = &[(SE, "7-|7-|7-|7--"), (O, "--|--|--|--7"), (S, "--|8-|--|82-"), (K, "8-|-7|87|---")];
    let theme = w.section("Theme in 9", "9/8", &[n0, n2, n1, n4, n0, n1, n2, n3]);

    let h0: Bar = &[(C1, "9--|6--|7--|6--"), (S, "---|---|9--|---"), (K, "9--|--8|---|-78")];
    let h1: Bar = &[(C1, "7--|6--|7--|6--"), (S, "---|---|9--|--2"), (K, "8-8|---|--7|---")];
    let h2: Bar = &[(C1, "7--|6--|7--|6--"), (S, "---|--2|9--|---"), (K, "8--|-88|---|8--")];
    let h3: Bar = &[(C1, "7--|6--|---|---"), (S, "---|---|9-6|---"), (T1, "---|---|---|77-"), (T2, "---|---|---|--8"), (K, "8--|--8|-7-|8--")];
    let chorus = w.section("Chorus", "12/8", &[h0, h1, h2, h1, h0, h2, h1, h3]);

    let x1: Bar = &[(R, "5-4|5-4|5-4|5-4"), (S, "---|7--|-22|7--"), (F, "---|4--|---|4--"), (K, "7--|--6|7--|---")];
    let x2: Bar = &[(R, "5-4|54-|5-4|54-"), (S, "--2|7-2|---|7-2"), (F, "---|4--|---|4--"), (K, "7-6|---|-7-|---")];
    let x3: Bar = &[(R, "5-4|5-4|---|---"), (S, "---|7--|556|---"), (T1, "---|---|---|6--"), (T2, "---|---|---|-67"), (K, "7--|--6|7--|7--")];
    w.section("Verse 2", "12/8", &[v0, x1, x2, x1, v4, x2, x1, x3]);
    w.play("Theme in 9", theme);

    // Interlude: a bell across the water, then the long climb back.
    let q1: Bar = &[(B, "4--|---|---|---"), (F, "---|3--|---|3--"), (K, "5--|---|--4|---")];
    let q2: Bar = &[(B, "4--|---|--4|---"), (F, "---|3--|---|3--"), (T2, "---|---|---|--3"), (K, "5--|---|---|---")];
    let q3: Bar = &[(R, "4--|4--|4--|4--"), (X, "---|---|5--|---"), (F, "---|3--|---|3--"), (K, "5--|--5|---|---")];
    let q4: Bar = &[(R, "4-3|4-3|4-3|4-3"), (X, "---|---|5--|--4"), (F, "---|3--|---|3--"), (K, "6--|--5|--5|---")];
    let l1: Bar = &[(S, "3-3|4-3|4-4|5-4"), (T2, "3--|3--|4--|4--"), (K, "6--|6--|6--|6--")];
    let l2: Bar = &[(S, "445|556|667|788"), (K, "7--|7--|8--|8--")];
    w.section("Interlude", "12/8", &[q1, q2, q1, q2, q3, q4, l1, l2]);
    w.play("Chorus", chorus);

    let g0: Bar = &[(C1, "9---|----|----|----"), (SE, "----|7-4-|7-4-|7-4-"), (S, "----|9---|----|9---"), (K, "9-77|--77|8-77|--77")];
    let g1: Bar = &[(SE, "7-4-|7-4-|7-4-|7-4-"), (S, "----|9---|----|9--2"), (K, "8-77|--7-|8-77|--77")];
    let g2: Bar = &[(B, "7-5-|7-5-|7-5-|7-5-"), (S, "----|9---|--2-|9---"), (K, "8-77|--77|--77|---7")];
    let g3: Bar = &[(S, "8-33|8-33|8---|----"), (T1, "----|----|--77|----"), (T2, "----|----|----|7788"), (K, "8---|8---|8---|8---")];
    let g4: Bar = &[(B, "7-5-|7-5-|7-5-|7---"), (C2, "----|----|----|--9-"), (S, "----|9---|----|9---"), (K, "8-77|--77|8---|--9-")];
    let g5: Bar = &[(B, "--5-|7-5-|7-5-|7-5-"), (S, "----|9---|----|9--2"), (K, "----|--77|8-77|--7-")];
    w.section("Finale", "4/4", &[g0, g1, g0, g3, g0, g2, g4, g5, g2, g1, g0, g3, g0, g4, g5, g3]);
    let end: Bar = &[(C1, "9--|---|---|---"), (C2, "9--|---|---|---"), (K, "9--|---|---|---")];
    w.section("Ending", "12/8", &[end, REST]);
    w.song
}

/// Glass Machinery: modern prog. Ghost-note verses in 5/4, a heavy riff
/// whose kick phrase is five 16ths long under a steady china, a groove one
/// 16th short of 4/4, and a drum solo over a fixed foot pattern.
#[rustfmt::skip]
fn glass() -> Song {
    let feel = Feel { kick: 0., snare: 2., cymbals: -1., swing: 0., loose: 2. };
    let mut w = Writer::new("Glass Machinery", "Progressive", "Modern Prog", 112., feel);

    let i1: Bar = &[(H, "5-34|5-3-|5-34|5-3-|5-3-"), (X, "----|----|6---|----|---4"), (K, "7---|---6|----|--6-|----")];
    let i2: Bar = &[(H, "5-3-|5-34|5-3-|5-34|5---"), (O, "----|----|----|----|--5-"), (X, "----|---4|6---|-4--|----"), (K, "7--6|----|--6-|----|-6--")];
    let i4: Bar = &[(H, "5-34|5-3-|5---|----|----"), (X, "----|----|6---|----|----"), (S, "----|----|----|2233|4567"), (K, "7---|---6|----|7---|7---")];
    w.section("Intro", "5/4", &[i1, i2, i1, i4]);

    let v0: Bar = &[(C1, "7---|----|----|----|----"), (H, "--34|5-34|5-34|5-34|5-34"), (S, "----|8--2|-2--|--2-|8-2-"), (K, "8--7|----|--7-|7---|---7")];
    let v1: Bar = &[(H, "6-34|5-34|6-34|5-34|6-34"), (S, "-2--|8--2|-2-2|----|8--2"), (K, "8-7-|---7|----|7-7-|----")];
    let v2: Bar = &[(H, "6-3-|6-3-|6-3-|6-3-|6---"), (O, "----|----|----|----|--6-"), (S, "---2|8-2-|---8|-2--|8---"), (K, "8--7|----|7---|--7-|-7--")];
    let v3: Bar = &[(H, "6-3-|6---|----|----|----"), (S, "----|8-22|7-7-|---2|----"), (T1, "----|----|---7|7---|----"), (T2, "----|----|----|--7-|7-88"), (K, "8---|---7|-7--|-7--|-7--")];
    let v4: Bar = &[(H, "6-34|5-3-|6-34|5-3-|6-34"), (S, "----|8--2|--2-|2--2|8---"), (K, "8--7|--7-|----|-7--|--7-")];
    w.section("Verse 1", "5/4", &[v0, v1, v4, v2, v0, v4, v1, v3]);

    // Heavy: the kick turns over every five 16ths, the china stays put.
    let m1: Bar = &[(CH, "9---|7---|7---|7---"), (S, "----|----|9---|----"), (K, "9-88|-8-8|8-8-|88-8")];
    let m2: Bar = &[(CH, "7---|7---|7---|7---"), (S, "----|----|9---|---2"), (K, "-88-|8-88|-8-8|8-8-")];
    let m3: Bar = &[(CH, "7---|7---|7---|7---"), (S, "----|----|9---|----"), (K, "88-8|-88-|8-88|-8-8")];
    let m4: Bar = &[(CH, "7---|7---|7---|7---"), (S, "----|----|9---|-2-2"), (K, "8-8-|88-8|-88-|8-88")];
    let m8: Bar = &[(CH, "7---|7---|----|----"), (S, "----|----|9-66|7---"), (T2, "----|----|----|-788"), (K, "8-8-|88-8|8---|8---")];
    let heavy = w.section("Heavy riff", "4/4", &[m1, m2, m3, m4, m1, m2, m3, m8]);

    // 15/16: every fourth beat comes up a 16th short.
    let e0: Bar = &[(C2, "8---|----|----|---"), (R, "--4-|6-4-|6-4-|6-4"), (S, "----|8--2|----|8--"), (K, "8--7|----|7-7-|--7")];
    let e1: Bar = &[(R, "6-4-|6-4-|6-4-|6-4"), (S, "----|8--2|-2--|8--"), (K, "8--7|----|7-7-|--7")];
    let e2: Bar = &[(R, "6-4-|6-4-|6-4-|6--"), (S, "--2-|8---|-2-2|8--"), (K, "8---|--7-|7--7|-7-")];
    let e3: Bar = &[(R, "6-4-|6-4-|6---|---"), (S, "----|8---|--77|---"), (T2, "----|----|----|788"), (K, "8--7|----|7---|7--")];
    w.section("One short", "15/16", &[e0, e1, e2, e1, e0, e2, e1, e3]);

    let c0: Bar = &[(C1, "9---|6---|7---|6---"), (S, "----|9---|----|9---"), (K, "9--8|---8|--8-|---7")];
    let c1: Bar = &[(C1, "7---|6---|7---|6---"), (S, "----|9--2|-2--|9---"), (K, "8---|--8-|8--8|--8-")];
    let c2: Bar = &[(C2, "7---|6---|7---|6---"), (S, "----|9---|--2-|9---"), (K, "8--8|--8-|---8|-8--")];
    let c3: Bar = &[(C1, "7---|6---|----|----"), (S, "----|9-33|8-33|8---"), (T2, "----|----|----|-788"), (K, "8--8|---8|8---|8---")];
    let c4: Bar = &[(C1, "7---|6---|7---|----"), (CH, "----|----|----|-9--"), (S, "----|9--2|----|9---"), (K, "8--8|--8-|8---|-9--")];
    w.section("Chorus", "4/4", &[c0, c1, c2, c4, c0, c2, c1, c3]);
    w.section("Verse 2", "5/4", &[v0, v4, v2, v1, v4, v0, v2, v3]);
    w.play("Heavy riff", heavy);
    w.section("Chorus 2", "4/4", &[c0, c2, c1, c4, c0, c1, c2, c3]);

    // Solo: the feet keep one figure, the hands say more each bar.
    let d0: Bar = &[(X, "6---|--5-|-5--|5---|--5-"), (F, "4---|4---|4---|4---|4---"), (K, "7--7|--7-|----|7---|--7-")];
    let d1: Bar = &[(S, "----|--2-|7-22|-7--|2-7-"), (F, "4---|4---|4---|4---|4---"), (K, "7--7|--7-|----|7---|--7-")];
    let d2: Bar = &[(T1, "--6-|----|-6--|----|6---"), (T2, "----|6--6|----|--6-|--66"), (F, "4---|4---|4---|4---|4---"), (K, "7--7|--7-|----|7---|--7-")];
    let d3: Bar = &[(S, "--7-|22-7|-22-|7-22|-7--"), (T1, "----|----|6---|----|--6-"), (F, "4---|4---|4---|4---|4---"), (K, "7--7|--7-|----|7---|--7-")];
    let d4: Bar = &[(S, "7-33|7-33|7-33|----|----"), (T1, "----|----|----|7-66|----"), (T2, "----|----|----|----|7-66"), (F, "4---|4---|4---|4---|4---"), (K, "7--7|--7-|----|7---|--7-")];
    let d5: Bar = &[(S, "733-|733-|733-|733-|733-"), (T1, "---7|----|---7|----|---7"), (T2, "----|---7|----|---7|----"), (F, "4---|4---|4---|4---|4---"), (K, "7---|7---|7---|7---|7---")];
    let d6: Bar = &[(S, "5656|6767|7878|f---|8899"), (K, "8---|8---|8---|8---|8---")];
    w.section("Drum solo", "5/4", &[d0, d1, d0, d2, d3, d4, d5, d6]);
    w.section("Last chorus", "4/4", &[c0, c1, c2, c4, c0, c2, c1, c3, m1, m2, m3, m4]);
    let end: Bar = &[(C1, "9---|----|----|----"), (CH, "9---|----|----|----"), (K, "9---|----|----|----")];
    w.section("Ending", "4/4", &[end, REST]);
    w.song
}

/// Long Division: dry and restless. An 11/8 riff counted 3+3+3+2 with a bar
/// where no two limbs ever meet, fives on the ride, a hushed half-time
/// middle, and unison stops with real silence in them.
#[rustfmt::skip]
fn math_rock() -> Song {
    let feel = Feel { kick: 0., snare: 1., cymbals: -1., swing: 0., loose: 2. };
    let mut w = Writer::new("Long Division", "Math Rock", "Math Rock 11/8", 152., feel);

    let i1: Bar = &[(B, "6-----|6-----|6-----|6---"), (X, "----5-|--5---|----5-|--5-"), (K, "7-----|----6-|--7---|----")];
    let i2: Bar = &[(B, "6-----|6-----|6-----|6---"), (X, "--4-5-|--5---|----5-|--5-"), (K, "7--6--|----6-|--7---|----")];
    let i4: Bar = &[(B, "6-----|6-----|------|----"), (X, "----5-|--5---|------|----"), (S, "------|------|3-4-55|6677"), (K, "7-----|----6-|7-----|7---")];
    w.section("Intro", "11/8", &[i1, i2, i1, i4]);

    let v0: Bar = &[(C1, "8-----|------|------|----"), (H, "--4-4-|6-4-4-|6-4-4-|6-4-"), (S, "----8-|--2---|8---2-|--8-"), (K, "8--7--|7---7-|--7--7|7---")];
    let v1: Bar = &[(H, "6-4-4-|6-4-4-|6-4-4-|6-4-"), (S, "----8-|--2---|8---2-|--8-"), (K, "8--7--|7---7-|--7--7|7---")];
    let v2: Bar = &[(H, "6-4-43|6-4-4-|6-434-|6---"), (O, "------|------|------|--6-"), (S, "--2-8-|-2----|8--2--|8---"), (K, "8-7---|7--7--|-7--7-|--7-")];
    // Linear: one limb at a time, no gaps.
    let v3: Bar = &[(H, "-6-6--|6--6--|-6--6-|-6--"), (S, "----8-|-2--2-|--8--2|2-8-"), (K, "8-7--7|--7--7|7--7--|---7")];
    let v4: Bar = &[(H, "6-4-4-|6-----|------|----"), (S, "----8-|--7-66|7---66|----"), (T1, "------|------|--77--|----"), (T2, "------|------|------|7788"), (K, "8--7--|7-----|7-----|7---")];
    let v5: Bar = &[(H, "6-4-4-|6-434-|6-4-4-|6-4-"), (S, "----8-|---2--|8--2-2|--8-"), (K, "8-----|7-7---|--7---|7--7")];
    w.section("Riff in 11", "11/8", &[v0, v2, v1, v3, v5, v2, v3, v4]);

    // Chorus in four, the kick still thinking in threes.
    let c1: Bar = &[(C1, "9---|7---|7---|7---"), (S, "----|9---|----|9---"), (K, "9--8|--8-|-8--|8---")];
    let c2: Bar = &[(C1, "7---|7---|7---|7---"), (S, "----|9---|---8|--8-"), (K, "8--8|--8-|8---|8---")];
    let c3: Bar = &[(C1, "7--7|--7-|-7--|7---"), (S, "----|8---|----|8---"), (K, "8--8|--8-|-8--|---7")];
    let c4: Bar = &[(S, "9-66|9-66|9-66|----"), (T2, "----|----|----|7788"), (K, "8---|8---|8---|8---")];
    let c5: Bar = &[(C1, "7---|7---|7---|7---"), (S, "----|9--2|-2--|9---"), (K, "8-8-|---8|--8-|-8--")];
    w.section("Chorus", "4/4", &[c1, c2, c5, c3, c1, c5, c2, c4]);

    let f1: Bar = &[(R, "6-4-4-|6-4-"), (S, "----8-|--2-"), (K, "8--7--|7---")];
    let f2: Bar = &[(R, "6-4-4-|6-4-"), (S, "--2-8-|---2"), (K, "8-----|7-7-")];
    let f3: Bar = &[(R, "6-44--|6---"), (S, "----8-|--8-"), (K, "8--7--|7--7")];
    let f4: Bar = &[(R, "6-4---|----"), (S, "---778|----"), (T1, "------|77--"), (T2, "------|--88"), (K, "8-----|8---")];
    let f5: Bar = &[(B, "7--7--|7-7-"), (S, "----8-|---2"), (K, "8--7--|--7-")];
    let fives = w.section("Fives", "5/8", &[f1, f2, f1, f3, f2, f5, f2, f3, f1, f5, f1, f3, f2, f5, f3, f4]);
    w.section("Riff in 11 again", "11/8", &[v0, v3, v5, v2, v1, v3, v2, v4]);
    w.section("Chorus 2", "4/4", &[c1, c5, c2, c3, c1, c2, c5, c4]);

    // Hushed: hats in threes over one cross-stick a bar.
    let q1: Bar = &[(H, "4--4|--4-|-4--|4-4-"), (X, "----|----|6---|----"), (K, "7---|----|---6|----")];
    let q2: Bar = &[(H, "4--4|--4-|-4--|4-4-"), (X, "----|----|6---|---4"), (K, "7--6|----|----|--6-")];
    let q3: Bar = &[(H, "-4--|4--4|--4-|-4-4"), (X, "----|----|6---|----"), (K, "7---|---6|----|-6--")];
    let q4: Bar = &[(S, "2-2-|2-33|3-44|5566"), (K, "7---|7---|7---|7---")];
    w.section("Hush", "4/4", &[q1, q2, q3, q1, q2, q3, q2, q4]);

    let s1: Bar = &[(C1, "9--9|----|--9-|----"), (S, "9--9|----|--9-|----"), (K, "9--9|----|--9-|----")];
    let s2: Bar = &[(C1, "9--9|----|----|----"), (S, "9--9|--55|7-55|7---"), (K, "9--9|----|7---|7---")];
    let s3: Bar = &[(C1, "9-9-|-9--|--9-|----"), (S, "9-9-|-9--|--9-|----"), (K, "9-9-|-9--|--9-|----")];
    let s4: Bar = &[(S, "5566|6677|7788|8899"), (K, "8---|8---|8---|8---")];
    w.section("Stops", "4/4", &[s1, s2, s3, s4]);
    w.section("Riff in 11, last time", "11/8", &[v0, v5, v3, v2, v5, v1, v3, v4]);
    w.play("Fives", fives);
    w.section("Last chorus", "4/4", &[c1, c2, c5, c3, c1, c5, c2, c4, c1, c5, c3, c2, c1, s3, s1, s4]);
    let end: Bar = &[(C1, "9---|----|----|----"), (S, "9---|----|----|----"), (K, "9---|----|----|----")];
    w.section("Ending", "4/4", &[end, REST]);
    w.song
}

/// Slow Honey: a deep, drunken pocket. The kick drags, the snare lands a
/// touch early, the 16ths swing hard, and the ghost notes do the talking.
#[rustfmt::skip]
fn neo_soul() -> Song {
    let feel = Feel { kick: 14., snare: -5., cymbals: 2., swing: 22., loose: 5. };
    let mut w = Writer::new("Slow Honey", "Neo Soul", "Neo Soul", 82., feel);

    let i1: Bar = &[(H, "4-3-|4-3-|4-34|4-3-"), (X, "----|5---|----|5---"), (K, "6---|----|---5|----")];
    let i2: Bar = &[(H, "4-3-|4--3|4-3-|4---"), (O, "----|----|----|--4-"), (X, "----|5---|---3|5---"), (K, "6--5|----|--6-|----")];
    let i3: Bar = &[(H, "4-34|4-3-|4-3-|4-34"), (X, "----|5---|----|5--3"), (K, "6---|---5|--6-|-5--")];
    let i4: Bar = &[(H, "4-3-|4---|----|----"), (X, "----|5---|--4-|-4--"), (S, "----|----|----|---2"), (K, "6---|---5|----|--6-")];
    w.section("Intro", "4/4", &[i1, i2, i3, i4]);

    let v0: Bar = &[(SP, "5---|----|----|----"), (H, "--34|5-3-|5-34|5-3-"), (S, "----|7--2|-2--|7--2"), (K, "7--6|----|--7-|---5")];
    let v1: Bar = &[(H, "5-34|5-3-|5-34|5-3-"), (S, "----|7--2|-2--|7--2"), (K, "7--6|----|--7-|---5")];
    let v2: Bar = &[(H, "5-3-|5-34|5-3-|5---"), (O, "----|----|----|--5-"), (S, "--2-|7---|-2-2|7---"), (K, "7---|---6|-6--|----")];
    let v3: Bar = &[(H, "5-34|5-3-|5--4|5-3-"), (S, "----|7--2|----|7-2-"), (K, "7--6|--6-|---7|----")];
    let v4: Bar = &[(H, "5-3-|5-3-|5---|----"), (S, "----|7--2|-2-5|--6-"), (T2, "----|----|----|---5"), (K, "7---|---6|--7-|-6--")];
    let v7: Bar = &[(H, "5-3-|5---|----|----"), (S, "----|7-22|-3-4|5---"), (T1, "----|----|5-5-|----"), (T2, "----|----|----|-55-"), (K, "7---|---6|----|7---")];
    w.section("Verse 1", "4/4", &[v0, v2, v3, v4, v1, v2, v3, v7]);

    let c0: Bar = &[(C2, "6---|----|----|----"), (R, "--3-|5-3-|5-34|5-3-"), (S, "----|8--2|-2--|8--2"), (F, "----|4---|----|4---"), (K, "8--6|--6-|--7-|-6--")];
    let c1: Bar = &[(R, "5-34|5-3-|5-3-|5-34"), (S, "--2-|8---|-2-2|8---"), (F, "----|4---|----|4---"), (K, "7---|---6|-7--|---6")];
    let c2: Bar = &[(R, "5-3-|5-34|5---|5-3-"), (B, "----|----|--5-|----"), (S, "----|8--2|---2|8-2-"), (F, "----|4---|----|4---"), (K, "7--6|----|--7-|----")];
    let c3: Bar = &[(R, "5-3-|5-3-|----|----"), (SP, "----|----|----|--5-"), (S, "----|8---|2-5-|-6--"), (T2, "----|----|---5|----"), (K, "7---|--6-|-7--|--6-")];
    let c4: Bar = &[(R, "5-3-|5-3-|5-34|5-3-"), (S, "---2|8-2-|-2--|8--2"), (F, "----|4---|----|4---"), (K, "7-6-|---6|--7-|----")];
    w.section("Chorus", "4/4", &[c0, c1, c2, c3, c0, c4, c1, v7]);

    // Verse 2: the second backbeat sometimes slides a 16th late.
    let w1: Bar = &[(H, "5-34|5-3-|5-34|5-3-"), (S, "----|7--2|-2--|-7--"), (K, "7-6-|---6|--7-|---6")];
    let w2: Bar = &[(H, "5-3-|5-34|5-3-|5-34"), (S, "-2--|7-2-|2--2|7---"), (K, "7--6|-6--|--7-|----")];
    let w3: Bar = &[(H, "5-3-|5---|--3-|5-3-"), (O, "----|--5-|----|----"), (S, "----|7---|-2-2|7--2"), (K, "7--6|----|-7--|--6-")];
    w.section("Verse 2", "4/4", &[v0, w1, w2, v4, w3, w1, w2, v7]);
    w.section("Chorus 2", "4/4", &[c0, c2, c4, c3, c0, c1, c4, v7]);

    // Bridge: hats closed by the foot, rim and low toms whispering.
    let b1: Bar = &[(F, "--3-|--3-|--3-|--3-"), (X, "----|5---|----|5--4"), (K, "6--5|----|--6-|----")];
    let b2: Bar = &[(F, "--3-|--3-|--3-|--3-"), (X, "---4|5---|-4--|5---"), (T2, "----|----|--4-|---4"), (K, "6---|---5|-5--|----")];
    let b3: Bar = &[(F, "--3-|--3-|--3-|--3-"), (X, "----|5--4|--4-|5---"), (T1, "----|----|----|--43"), (K, "6--5|--5-|----|-5--")];
    let b4: Bar = &[(S, "1122|2233|3344|4455"), (K, "6---|6---|6---|6---")];
    w.section("Bridge", "4/4", &[b1, b2, b1, b3, b2, b1, b3, b4]);
    w.section("Last chorus", "4/4", &[c0, c1, c4, c3, c0, c2, c1, c3]);
    let end: Bar = &[(R, "5---|----|----|----"), (S, "2---|----|----|----"), (K, "6---|----|----|----")];
    w.section("Outro", "4/4", &[v1, w1, i3, i4]);
    w.section("Ending", "4/4", &[end, REST]);
    w.song
}

/// Shade Tree: one-drop verses with beat one left empty, choruses that step
/// on all four, and a dub break that keeps pulling the drums away.
#[rustfmt::skip]
fn reggae() -> Song {
    let feel = Feel { kick: 4., snare: 9., cymbals: 0., swing: 26., loose: 4. };
    let mut w = Writer::new("Shade Tree", "Reggae", "One Drop", 76., feel);

    let pickup: Bar = &[(S, "----|----|7--7|--5-"), (T1, "----|----|----|7---"), (T2, "----|----|----|---8"), (K, "----|----|----|8---")];
    let v0: Bar = &[(C2, "6---|----|----|----"), (H, "--34|6-3-|5-34|6-3-"), (X, "----|7---|----|7---"), (K, "----|8---|----|8---")];
    let v1: Bar = &[(H, "5-34|6-3-|5-34|6-3-"), (X, "----|7---|----|7---"), (K, "----|8---|----|8---")];
    let v2: Bar = &[(H, "5-3-|6-34|5-3-|6---"), (O, "----|----|----|--5-"), (X, "---4|7---|--4-|7---"), (K, "----|8---|----|8---")];
    let v3: Bar = &[(H, "5-34|6-3-|5-3-|6-34"), (X, "----|7--4|-4--|7---"), (K, "----|8---|----|8---")];
    let v4: Bar = &[(H, "5-3-|6-34|5---|----"), (SP, "----|----|----|--5-"), (X, "----|7---|--5-|75--"), (K, "----|8---|----|8---")];
    let v5: Bar = &[(H, "5-33|6-34|5-33|6-3-"), (X, "----|7---|-4-4|7---"), (K, "----|8---|----|8-5-")];
    let v7: Bar = &[(H, "5-34|6---|----|----"), (X, "----|7---|----|----"), (S, "----|----|7-57|----"), (T1, "----|----|----|6-6-"), (T2, "----|----|----|---7"), (K, "----|8---|----|8---")];
    w.section("Intro", "4/4", &[pickup, v0, v2, v4]);
    w.section("Verse 1", "4/4", &[v1, v2, v3, v4, v5, v3, v2, v7]);

    // Chorus: steppers, the kick on every beat.
    let c0: Bar = &[(C2, "7---|----|----|----"), (H, "--34|6-34|5-34|6-34"), (S, "----|8---|----|8---"), (K, "8---|7---|8---|7---")];
    let c1: Bar = &[(H, "5-34|6-3-|5-34|6---"), (O, "----|----|----|--6-"), (S, "---2|8---|-2--|8--2"), (K, "8---|7---|8---|7---")];
    let c2: Bar = &[(H, "5-3-|6-34|5-3-|6-34"), (S, "----|8--3|--3-|8---"), (K, "8---|7---|8---|7-5-")];
    let c3: Bar = &[(H, "5-34|6---|----|----"), (S, "----|8---|7--7|--7-"), (T2, "----|----|-66-|-6-7"), (K, "8---|7---|8---|7---")];
    let c4: Bar = &[(H, "5-34|6-3-|5---|----"), (S, "----|8--2|--7-|--77"), (T1, "----|----|----|7---"), (K, "8---|7---|8---|7---")];
    w.section("Chorus", "4/4", &[c0, c1, c2, c4, c0, c2, c1, c3]);

    // Verse 2: rockers, the kick filling the empty one now and then.
    let r1: Bar = &[(H, "5-34|6-3-|5-34|6-34"), (X, "----|7---|----|7---"), (K, "7---|8-5-|--6-|8---")];
    let r2: Bar = &[(H, "5-3-|6-34|5-3-|6-3-"), (X, "----|7---|---4|7--4"), (K, "----|8---|7--5|8---")];
    let r3: Bar = &[(H, "5-34|6-3-|5-34|6---"), (O, "----|----|----|--5-"), (X, "--4-|7---|----|7---"), (K, "7--5|8---|----|8---")];
    w.section("Verse 2", "4/4", &[v0, r1, v3, r2, v5, r3, r1, v7]);
    w.section("Chorus 2", "4/4", &[c0, c2, c1, c4, c0, c1, c2, c3]);

    // Dub: one thing at a time, and the gaps are the point.
    let d1: Bar = &[(H, "5---|----|----|----"), (X, "----|7---|----|----"), (K, "----|8---|----|----")];
    let d2: Bar = &[(H, "----|--5-|-5--|5---"), (X, "----|7---|----|7---"), (K, "----|8---|----|8---")];
    let d3: Bar = &[(T1, "----|----|6--6|--6-"), (X, "----|7---|----|----"), (K, "----|8---|----|8---")];
    let d4: Bar = &[(CB, "6--5|--5-|----|----"), (S, "----|----|--7-|-7-7"), (K, "----|8---|----|----")];
    let d5: Bar = &[(F, "--4-|--4-|--4-|--4-"), (K, "8---|8---|8---|8---")];
    let d6: Bar = &[(F, "--4-|--4-|--4-|--4-"), (X, "----|----|---5|--5-"), (K, "8---|8---|8---|8---")];
    let d7: Bar = &[(F, "--4-|--4-|--4-|--4-"), (X, "---5|--5-|---5|--5-"), (T2, "----|----|----|-5-5"), (K, "8---|8---|8---|8---")];
    w.section("Dub break", "4/4", &[d1, d2, d3, d4, d5, d6, d7, pickup]);
    w.section("Last chorus", "4/4", &[c0, c1, c2, c4, c0, c2, c1, c3]);
    let end: Bar = &[(C2, "7---|----|----|----"), (S, "8---|----|----|----"), (K, "8---|----|----|----")];
    w.section("Outro", "4/4", &[v0, v3, v2, pickup]);
    w.section("Ending", "4/4", &[end, REST]);
    w.song
}

/// Lagos After Dark: a soft four on the floor with the rim pulling threes
/// against it, toms that talk like hand drums, cowbell choruses and a
/// low-tom melody for the break.
#[rustfmt::skip]
fn afrobeats() -> Song {
    let feel = Feel { kick: 0., snare: 4., cymbals: 0., swing: 9., loose: 4. };
    let mut w = Writer::new("Lagos After Dark", "Afrobeats", "Afrobeats", 108., feel);

    let i1: Bar = &[(H, "3-34|3-34|3-34|3-34"), (X, "---6|--6-|---6|--6-")];
    let i2: Bar = &[(H, "3-34|3-34|3-34|3-3-"), (X, "---6|--6-|---6|--6-"), (T2, "5---|----|----|-5-5")];
    let i3: Bar = &[(H, "3-34|3-34|3-34|3-34"), (X, "---6|--6-|---6|--6-"), (K, "7---|7---|7---|7---")];
    let i4: Bar = &[(H, "3-34|3-34|3---|----"), (X, "---6|--6-|---6|----"), (S, "----|----|----|5-77"), (K, "7---|7---|7---|----")];
    let i5: Bar = &[(H, "3-34|3-3-|3-34|3-3-"), (X, "---6|--6-|---6|--6-"), (T1, "----|---4|----|-4--"), (K, "7---|7---|7---|7---")];
    w.section("Intro", "4/4", &[i1, i2, i1, i2, i3, i5, i3, i4]);

    let v0: Bar = &[(SP, "5---|----|----|----"), (H, "-334|4334|4334|4334"), (X, "---6|--6-|---6|--6-"), (K, "8---|7---|8---|7---")];
    let v1: Bar = &[(H, "4334|4334|4334|4334"), (X, "---6|--6-|---6|--6-"), (K, "8---|7---|8---|7---")];
    let v2: Bar = &[(H, "4334|4334|4334|43--"), (O, "----|----|----|--5-"), (X, "---6|--6-|---6|--6-"), (K, "8---|7--5|8---|7---")];
    let v3: Bar = &[(H, "4-34|4-34|4-34|4-34"), (X, "---6|--6-|-4-6|--6-"), (T2, "----|----|----|-5--"), (K, "8---|7---|8--6|----")];
    let v4: Bar = &[(H, "4334|4334|4---|----"), (X, "---6|--6-|---6|----"), (T1, "----|----|----|6-6-"), (T2, "----|----|-5--|---6"), (K, "8---|7---|8---|7---")];
    // The toms answer the rim.
    let v5: Bar = &[(F, "4---|4---|4---|4---"), (X, "---6|--6-|---6|--6-"), (T1, "----|5---|-4--|5---"), (T2, "-5--|---5|----|---5"), (K, "8---|7---|8---|7---")];
    let v6: Bar = &[(F, "4---|4---|4---|4---"), (X, "---6|--6-|---6|--6-"), (T1, "--4-|-5--|5---|----"), (T2, "----|----|--5-|-5-5"), (K, "8---|7---|8---|7---")];
    w.section("Verse 1", "4/4", &[v0, v2, v1, v3, v1, v2, v3, v4]);

    let c0: Bar = &[(C1, "7---|----|----|----"), (H, "-334|4334|4334|4334"), (S, "---8|--8-|---8|--8-"), (K, "8---|8---|8---|8---")];
    let c1: Bar = &[(CB, "6-4-|6-46|-46-|6-4-"), (S, "---8|--8-|---8|--8-"), (F, "4---|4---|4---|4---"), (K, "8---|7--6|8---|7---")];
    let c2: Bar = &[(CB, "6-4-|6-46|-46-|6-64"), (S, "---8|--8-|-2-8|--82"), (F, "4---|4---|4---|4---"), (K, "8---|7---|8--6|-7--")];
    let c3: Bar = &[(H, "4334|4---|----|----"), (S, "---8|--8-|7-77|----"), (T1, "----|----|----|77--"), (T2, "----|----|----|--78"), (K, "8---|8---|8---|8---")];
    let c4: Bar = &[(H, "4---|4---|4---|4---"), (O, "--6-|--6-|--6-|--6-"), (S, "---8|--8-|---8|--8-"), (K, "8---|8---|8---|8---")];
    let c5: Bar = &[(H, "4---|4---|4---|4---"), (O, "--6-|--6-|--6-|--6-"), (S, "---8|--82|-2-8|--8-"), (K, "8---|8---|8--6|8---")];
    w.section("Chorus", "4/4", &[c0, c4, c5, c3, c0, c1, c2, c3]);
    w.section("Verse 2", "4/4", &[v0, v5, v1, v6, v2, v5, v3, v4]);
    w.section("Chorus 2", "4/4", &[c0, c1, c2, c4, c5, c1, c2, c3]);

    // Break: the floor tom takes the bass line.
    let b1: Bar = &[(F, "4---|4---|4---|4---"), (T2, "7--6|--7-|-5--|6---"), (X, "----|----|---5|--5-"), (K, "7---|----|----|7---")];
    let b2: Bar = &[(F, "4---|4---|4---|4---"), (T2, "7--6|--7-|---6|-7--"), (T1, "----|----|-6--|---6"), (K, "7---|----|----|7---")];
    let b3: Bar = &[(F, "4---|4---|4---|4---"), (T2, "7--6|--7-|----|6-7-"), (T1, "----|----|6-6-|-6--"), (X, "---5|--5-|---5|--5-"), (K, "7---|7---|7---|7---")];
    let b4: Bar = &[(H, "3344|4455|5---|----"), (S, "----|----|3-45|6778"), (K, "8---|8---|8---|8---")];
    w.section("Break", "4/4", &[b1, b2, b1, b3, i3, i5, b3, b4]);
    w.section("Last chorus", "4/4", &[c0, c4, c5, c1, c2, c4, c5, c3, c0, c1, c2, c5, c4, c1, c2, c3]);
    let out: Bar = &[(H, "3-34|3-34|3---|----"), (X, "---6|--6-|---6|--6-"), (T2, "----|----|----|-5-6"), (K, "7---|7---|7---|7---")];
    let end: Bar = &[(SP, "6---|----|----|----"), (T2, "7---|----|----|----"), (K, "8---|----|----|----")];
    w.section("Outro", "4/4", &[v1, v6, v5, i5, i3, i2, i1, out]);
    w.section("Ending", "4/4", &[end, REST]);
    w.song
}

/// Leave the Porch Light On: a slow ballad that holds back. Cymbal swells
/// and cross-stick, a snare that waits until the first chorus, triplet
/// fills, and one big final chorus before it all goes quiet again.
#[rustfmt::skip]
fn ballad() -> Song {
    let feel = Feel { kick: 4., snare: 14., cymbals: 0., swing: 0., loose: 5. };
    let mut w = Writer::new("Leave the Porch Light On", "Ballad", "Slow Ballad", 70., feel);

    let i1: Bar = &[(R, "3---|3-3-|3---|3-3-"), (K, "5---|----|----|----")];
    let i2: Bar = &[(R, "3-3-|3---|3-3-|3-3-"), (X, "----|----|----|5---"), (K, "5---|----|--4-|----")];
    // A cymbal roll that grows into the next section.
    let swell: Bar = &[(C2, "1-1-1-1-|11111122|22222233|33333444"), (K, "5-------|--------|--------|--------")];
    w.section("Intro", "4/4", &[i1, i2, i1, swell]);

    let v0: Bar = &[(B, "5---|----|----|----"), (H, "--3-|4-3-|4-3-|4-3-"), (X, "----|6---|----|6---"), (K, "7---|---4|6---|----")];
    let v1: Bar = &[(H, "4-3-|4-3-|4-3-|4-3-"), (X, "----|6---|----|6---"), (K, "6---|---4|6---|----")];
    let v2: Bar = &[(H, "4-3-|4-34|4-3-|4-3-"), (X, "----|6---|----|6---"), (K, "6---|----|6-5-|----")];
    let v3: Bar = &[(H, "4-3-|4-3-|4-3-|4---"), (O, "----|----|----|--4-"), (X, "----|6---|----|6---"), (K, "6---|--5-|-5--|----")];
    let v4: Bar = &[(H, "4-3-|4-3-|4---|----"), (X, "----|6---|--4-|5---"), (T2, "----|----|----|--44"), (K, "6---|---4|6---|----")];
    let v7: Bar = &[(H, "4--|4--|---|---"), (X, "---|6--|---|---"), (S, "---|---|345|---"), (T1, "---|---|---|56-"), (T2, "---|---|---|--7"), (K, "6--|---|6--|7--")];
    w.section("Verse 1", "4/4", &[v0, v2, v1, v3, v1, v2, v4, v7]);

    let c0: Bar = &[(C1, "8---|----|----|----"), (R, "----|5-4-|5-4-|5-4-"), (S, "----|8---|----|8---"), (K, "8---|---6|7-7-|----")];
    let c1: Bar = &[(R, "5-4-|5-4-|5-4-|5-4-"), (S, "----|8---|---2|8---"), (K, "7---|--6-|7---|---5")];
    let c2: Bar = &[(R, "5-4-|5-4-|5-4-|5---"), (B, "----|----|----|--6-"), (S, "----|8--2|----|8---"), (K, "7---|---6|-67-|----")];
    let c3: Bar = &[(R, "5-4-|5---|----|----"), (S, "----|8---|7---|-55-"), (T2, "----|----|--6-|6--7"), (K, "7---|---6|7---|7---")];
    let c4: Bar = &[(C2, "7---|----|----|----"), (R, "----|5-4-|5-4-|5-4-"), (S, "----|8---|----|8--2"), (K, "8---|--6-|7--6|----")];
    let trip: Bar = &[(R, "5--|5--|---|---"), (S, "---|8--|567|---"), (T1, "---|---|---|67-"), (T2, "---|---|---|--8"), (K, "7--|--6|7--|7--")];
    w.section("Chorus", "4/4", &[c0, c1, c2, c3, c4, c2, c1, trip]);

    // Verse 2: the snare stays, played low, with a little more motion.
    let w1: Bar = &[(H, "4-34|4-3-|4-3-|4-34"), (S, "----|6--2|----|6---"), (K, "6---|---5|6-5-|----")];
    let w2: Bar = &[(H, "4-3-|4-34|4-3-|4---"), (O, "----|----|----|--4-"), (S, "----|6---|-2--|6--2"), (K, "6--5|----|6---|----")];
    let w3: Bar = &[(H, "4-3-|4-3-|4---|----"), (S, "----|6---|--23|5-3-"), (T2, "----|----|----|---5"), (K, "6---|---5|6---|----")];
    w.section("Verse 2", "4/4", &[v0, w1, w2, w1, w3, w1, w2, v7]);
    w.section("Chorus 2", "4/4", &[c0, c2, c1, c3, c4, c1, c2, trip]);

    // Bridge: down to nearly nothing, then the climb.
    let b1: Bar = &[(T2, "4---|--3-|4---|--33"), (F, "----|3---|----|3---"), (K, "6---|----|5---|----")];
    let b2: Bar = &[(T2, "4---|--3-|4-3-|----"), (T1, "----|----|----|4-3-"), (F, "----|3---|----|3---"), (K, "6---|----|5---|----")];
    let b3: Bar = &[(R, "4---|4---|4---|4---"), (S, "----|----|6---|----"), (T2, "----|--4-|----|--45"), (K, "6---|----|---5|----")];
    let b4: Bar = &[(R, "5---|5---|5---|5---"), (S, "----|----|7---|--2-"), (K, "7---|--5-|---6|6---")];
    let climb: Bar = &[(S, "333|444|455|567"), (K, "7--|7--|7--|7--")];
    let hold: Bar = &[(C2, "8---|----|----|----"), (S, "8---|----|----|--78"), (K, "8---|----|----|----")];
    w.section("Bridge", "4/4", &[b1, b2, b1, b2, b3, b4, climb, hold]);

    let l0: Bar = &[(C1, "9---|6---|7---|6---"), (S, "----|9---|----|9---"), (K, "9---|---7|8-8-|---6")];
    let l1: Bar = &[(C1, "7---|6---|7---|6---"), (S, "----|9---|---2|9---"), (K, "8---|--7-|8---|--7-")];
    let l2: Bar = &[(C1, "7---|6---|7---|6---"), (S, "----|9--2|----|9--2"), (K, "8--7|----|8-7-|----")];
    let l3: Bar = &[(C1, "7--|6--|---|---"), (S, "---|9--|787|---"), (T1, "---|---|---|87-"), (T2, "---|---|---|--9"), (K, "8--|--7|8--|8--")];
    w.section("Last chorus", "4/4", &[l0, l1, l2, c3, l0, l2, l1, l3]);
    let end: Bar = &[(C2, "4---|----|----|----"), (K, "5---|----|----|----")];
    w.section("Outro", "4/4", &[v0, v2, i2, swell]);
    w.section("Ending", "4/4", &[end, REST]);
    w.song
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    /// One bar's hits, without the wobble: lane and position.
    fn bar(p: &Pattern, b: u32) -> BTreeSet<(String, i64)> {
        let bar = p.length() / f64::from(p.bars);
        let at = |h: &Hit| h.step - f64::from(b) * bar;
        p.events
            .iter()
            .filter(|h| (0. ..bar).contains(&at(h)))
            .map(|h| (h.lane.clone(), (at(h) * 1000.).round() as i64))
            .collect()
    }

    #[test]
    fn one_drummer_could_play_every_song() {
        for song in all() {
            for p in &song.patterns {
                let mut at: BTreeMap<i64, Vec<&str>> = BTreeMap::new();
                for h in &p.events {
                    at.entry((h.step * 1000.).round() as i64)
                        .or_default()
                        .push(&h.lane);
                }
                for (step, lanes) in at {
                    let hands = lanes.iter().filter(|l| ![K, F].contains(l)).count();
                    let place = format!("{} / {} step {}", song.name, p.name, step as f64 / 1000.);
                    assert!(hands <= 2, "{place}: {lanes:?} needs {hands} hands");
                    let hats = [H, SE, O, F].iter().filter(|l| lanes.contains(l)).count();
                    assert!(hats <= 1, "{place}: {lanes:?} is two hi-hats at once");
                }
            }
        }
    }

    #[test]
    fn no_bar_is_played_twice_running() {
        for song in all() {
            for p in &song.patterns {
                for b in 1..p.bars {
                    let same = bar(p, b) == bar(p, b - 1);
                    assert!(!same, "{} / {} bar {}", song.name, p.name, b + 1);
                }
            }
        }
    }
}
