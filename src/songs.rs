//! The factory songs, written out by hand as drum tab.
//!
//! Each bar is a list of `(lane, row)` pairs. A row is a grid of cells
//! spread evenly across the bar: 16 cells is a 16th-note grid in 4/4, 12 a
//! triplet grid (swing and shuffle), 14 a 16th grid in 7/8, 20 in 5/4.
//! `|` and spaces are only for reading. Cells:
//!
//! - `X` accent, `x` normal, `o` medium, `g` ghost, `q` feathered (softest)
//! - `-` or `.` rest
//!
//! Every hit gets a small, fixed velocity variation so repeated bars don't
//! sound copied.

use crate::content::{Section, Song};
use crate::model::{meter, Hit, Pattern};

type Bar = &'static [(&'static str, &'static str)];

const K: &str = "kick";
const S: &str = "snare";
const X: &str = "stick";
const H: &str = "closed";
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

/// The factory songs, in browser order.
pub fn all() -> Vec<Song> {
    vec![pop(), rock(), progressive(), funk(), jazz(), blues()]
}

struct Writer {
    song: Song,
}

impl Writer {
    fn new(name: &str, genre: &str, style: &str, bpm: f64) -> Self {
        Self {
            song: Song {
                name: name.into(),
                genre: genre.into(),
                style: style.into(),
                bpm,
                patterns: Vec::new(),
                sections: Vec::new(),
            },
        }
    }
    /// Adds a pattern made of `bars`; returns its index.
    fn pattern(&mut self, name: &str, signature: &str, bars: &[Bar]) -> usize {
        self.song.patterns.push(tab(name, signature, bars));
        self.song.patterns.len() - 1
    }
    fn play(&mut self, label: &str, pattern: usize, repeats: u32) {
        self.song.sections.push(Section {
            label: label.into(),
            pattern,
            repeats,
        });
    }
}

/// Reads tab into a pattern. Panics on a bad cell or uneven rows: the songs
/// are fixed, and the tests build every one.
fn tab(name: &str, signature: &str, bars: &[Bar]) -> Pattern {
    let (n, d) = meter(signature).expect("song signature");
    let bar_steps = f64::from(n * 16 / d);
    let mut events = Vec::new();
    for (b, bar) in bars.iter().enumerate() {
        let mut width = None;
        for &(lane, row) in bar.iter() {
            let cells: Vec<char> = row.chars().filter(|c| !matches!(c, ' ' | '|')).collect();
            assert!(
                *width.get_or_insert(cells.len()) == cells.len(),
                "{name}: bar {} has rows of different lengths",
                b + 1
            );
            for (i, c) in cells.iter().enumerate() {
                let velocity: i32 = match c {
                    'X' => 120,
                    'x' => 100,
                    'o' => 80,
                    'g' => 46,
                    'q' => 30,
                    '-' | '.' => continue,
                    other => panic!("{name}: unknown cell {other:?}"),
                };
                let spread = if velocity < 50 { 3 } else { 5 };
                let velocity = (velocity + wobble(name, b, lane, i, spread)).clamp(1, 127);
                events.push(Hit {
                    lane: lane.into(),
                    step: b as f64 * bar_steps + i as f64 * bar_steps / cells.len() as f64,
                    velocity: velocity as u8,
                    prob: 1.,
                    offset: 0.,
                });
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

/// A fixed velocity change in -spread..=spread for one hit.
fn wobble(name: &str, bar: usize, lane: &str, cell: usize, spread: i32) -> i32 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in name
        .bytes()
        .chain(lane.bytes())
        .chain((bar as u32).to_le_bytes())
        .chain((cell as u32).to_le_bytes())
    {
        h = (h ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }
    (h % (2 * spread as u64 + 1)) as i32 - spread
}

// ---------------------------------------------------------------- Pop ----
// Golden Hour: cross-stick verses, a four-on-the-floor pre-chorus that
// builds, an open-hat chorus, a half-time bridge on the ride.

const P_IN_A: Bar = &[(H, "x-o-|x-o-|x-o-|x-o-"), (K, "x---|----|x---|----")];
const P_IN_B: Bar = &[(H, "x-o-|x-o-|x-o-|x-o-"), (K, "x---|----|x-x-|----")];
const P_IN_C: Bar = &[
    (H, "x-o-|x-o-|x-o-|x-o-"),
    (X, "----|x---|----|x---"),
    (K, "x---|---o|x-x-|----"),
];
const P_IN_FILL: Bar = &[
    (H, "x-o-|x-o-|x---|----"),
    (X, "----|x---|----|----"),
    (S, "----|----|--g-|ooxX"),
    (K, "x---|----|x---|x---"),
];
const P_V_START: Bar = &[
    (C1, "x---|----|----|----"),
    (H, "--o-|x-o-|x-o-|x-o-"),
    (X, "----|x---|----|x---"),
    (K, "x---|---o|x-x-|----"),
];
const P_V_A: Bar = &[
    (H, "x-o-|x-o-|x-o-|x-o-"),
    (X, "----|x---|----|x---"),
    (K, "x---|---o|x-x-|----"),
];
const P_V_B: Bar = &[
    (H, "x-o-|x-o-|x-o-|x-o-"),
    (X, "----|x---|----|x---"),
    (K, "x---|----|x---|--o-"),
];
const P_V_C: Bar = &[
    (H, "x-o-|x-o-|x-o-|x---"),
    (O, "----|----|----|--o-"),
    (X, "----|x---|----|x---"),
    (K, "x---|---o|x-x-|----"),
];
const P_V_UP: Bar = &[
    (H, "x-o-|x-o-|x-o-|----"),
    (X, "----|x---|----|----"),
    (S, "----|----|----|o-xX"),
    (K, "x---|---o|x-x-|x---"),
];
const P_PRE_IN: Bar = &[
    (C1, "X---|----|----|----"),
    (H, "--x-|x-x-|x-x-|x-x-"),
    (S, "----|x---|----|x---"),
    (K, "x---|x---|x---|x---"),
];
const P_PRE_A: Bar = &[
    (H, "x-x-|x-x-|x-x-|x-x-"),
    (S, "----|x---|----|x---"),
    (K, "x---|x---|x---|x---"),
];
const P_PRE_B: Bar = &[
    (H, "x-x-|x-x-|x-x-|x-x-"),
    (S, "----|x---|----|x--g"),
    (K, "x---|x---|x---|x-x-"),
];
const P_PRE_UP: Bar = &[(S, "o-o-|o-o-|xxxx|XXXX"), (K, "x---|x---|x---|x---")];
const P_CH_A: Bar = &[
    (C1, "X---|----|----|----"),
    (H, "--x-|x-x-|x-x-|x-x-"),
    (S, "----|X---|----|X---"),
    (K, "x---|---o|x-x-|---o"),
];
const P_CH_B: Bar = &[
    (H, "x-x-|x-x-|x-x-|x---"),
    (O, "----|----|----|--o-"),
    (S, "----|X---|----|X---"),
    (K, "x---|---o|x-x-|----"),
];
const P_CH_C: Bar = &[
    (H, "x-x-|x-x-|x-x-|x-x-"),
    (S, "----|X---|----|X--g"),
    (K, "x---|---o|x-x-|---o"),
];
const P_CH_D: Bar = &[
    (H, "x-x-|x-x-|x-x-|x---"),
    (O, "----|----|----|--x-"),
    (S, "----|X---|--g-|X---"),
    (K, "x---|---o|x-x-|----"),
];
const P_CH_E: Bar = &[
    (C2, "X---|----|----|----"),
    (H, "--x-|x-x-|x-x-|x-x-"),
    (S, "----|X---|----|X---"),
    (K, "x---|---o|x-x-|---o"),
];
const P_CH_FILL: Bar = &[
    (H, "x-x-|x-x-|----|----"),
    (S, "----|X---|x-x-|----"),
    (T1, "----|----|----|xx--"),
    (T2, "----|----|----|--xx"),
    (K, "x---|---o|x---|----"),
];
const P_CH_BIG_FILL: Bar = &[
    (S, "X-xx|x---|----|----"),
    (T1, "----|--xx|x---|----"),
    (T2, "----|----|--xx|x-x-"),
    (K, "x---|----|----|x-x-"),
];
const P_V2_START: Bar = &[
    (C1, "x---|----|----|----"),
    (H, "--o-|x-o-|x-o-|x-o-"),
    (S, "----|x--g|----|x-g-"),
    (K, "x---|---o|x-x-|----"),
];
const P_V2_A: Bar = &[
    (H, "x-o-|x-o-|x-o-|x-o-"),
    (S, "----|x--g|----|x-g-"),
    (K, "x---|---o|x-x-|----"),
];
const P_V2_B: Bar = &[
    (H, "x-o-|x-o-|x-o-|x-o-"),
    (S, "--g-|x---|---g|x---"),
    (K, "x---|----|x---|--o-"),
];
const P_V2_C: Bar = &[
    (H, "x-o-|x-o-|x-o-|x---"),
    (O, "----|----|----|--o-"),
    (S, "----|x--g|----|x---"),
    (K, "x---|---o|x-x-|----"),
];
const P_V2_UP: Bar = &[
    (H, "x-o-|x-o-|x-o-|----"),
    (S, "----|x---|--g-|o-xX"),
    (K, "x---|---o|x-x-|x---"),
];
const P_BR_A: Bar = &[
    (C1, "X---|----|----|----"),
    (R, "--o-|o-o-|o-o-|o-o-"),
    (S, "----|----|X---|----"),
    (K, "x---|----|----|--o-"),
];
const P_BR_B: Bar = &[
    (R, "o-o-|o-o-|o-o-|o-o-"),
    (S, "----|----|X---|----"),
    (K, "x-o-|----|----|----"),
];
const P_BR_C: Bar = &[
    (R, "o-o-|o-o-|o-o-|o-o-"),
    (S, "----|----|X---|---g"),
    (K, "x---|----|---o|--o-"),
];
const P_BR_D: Bar = &[
    (R, "o-o-|o-o-|o-o-|o---"),
    (S, "----|----|X---|----"),
    (T2, "----|----|----|x-x-"),
    (K, "x---|----|----|----"),
];
const P_END_FILL: Bar = &[
    (H, "x-x-|x-x-|----|----"),
    (S, "----|X---|xxxx|----"),
    (T1, "----|----|----|xx--"),
    (T2, "----|----|----|--xX"),
    (K, "x---|---o|----|----"),
];
const P_END: Bar = &[
    (C1, "X---|----|----|----"),
    (C2, "X---|----|----|----"),
    (K, "X---|----|----|----"),
];

fn pop() -> Song {
    let mut w = Writer::new("Golden Hour", "Pop", "Pop", 104.);
    let intro = w.pattern("Intro", "4/4", &[P_IN_A, P_IN_B, P_IN_C, P_IN_FILL]);
    let verse = w.pattern(
        "Verse",
        "4/4",
        &[P_V_START, P_V_B, P_V_A, P_V_C, P_V_A, P_V_B, P_V_A, P_V_UP],
    );
    let pre = w.pattern("Pre-chorus", "4/4", &[P_PRE_IN, P_PRE_A, P_PRE_B, P_PRE_UP]);
    let chorus = w.pattern(
        "Chorus",
        "4/4",
        &[
            P_CH_A, P_CH_B, P_CH_C, P_CH_D, P_CH_E, P_CH_B, P_CH_C, P_CH_FILL,
        ],
    );
    let verse2 = w.pattern(
        "Verse 2",
        "4/4",
        &[
            P_V2_START, P_V2_B, P_V2_A, P_V2_C, P_V2_A, P_V2_B, P_V2_A, P_V2_UP,
        ],
    );
    let chorus2 = w.pattern(
        "Chorus 2",
        "4/4",
        &[
            P_CH_A,
            P_CH_B,
            P_CH_C,
            P_CH_D,
            P_CH_E,
            P_CH_B,
            P_CH_C,
            P_CH_BIG_FILL,
        ],
    );
    let bridge = w.pattern(
        "Bridge",
        "4/4",
        &[
            P_BR_A, P_BR_B, P_BR_C, P_BR_D, P_BR_A, P_BR_B, P_PRE_A, P_PRE_UP,
        ],
    );
    let last = w.pattern(
        "Last chorus",
        "4/4",
        &[
            P_CH_A, P_CH_B, P_CH_E, P_CH_D, P_CH_A, P_CH_B, P_CH_E, P_CH_FILL,
        ],
    );
    let outro = w.pattern(
        "Outro",
        "4/4",
        &[
            P_CH_A, P_CH_B, P_CH_C, P_CH_D, P_CH_E, P_CH_B, P_CH_C, P_END_FILL,
        ],
    );
    let end = w.pattern("Ending", "4/4", &[P_END, REST]);
    w.play("Intro", intro, 1);
    w.play("Verse 1", verse, 1);
    w.play("Pre-chorus", pre, 1);
    w.play("Chorus", chorus, 1);
    w.play("Verse 2", verse2, 1);
    w.play("Pre-chorus", pre, 1);
    w.play("Chorus 2", chorus2, 1);
    w.play("Bridge", bridge, 1);
    w.play("Last chorus", last, 1);
    w.play("Outro", outro, 1);
    w.play("Ending", end, 1);
    w.song
}

// --------------------------------------------------------------- Rock ----
// Iron Sunrise: floor-tom intro, an eighth-note riff, washy open-hat
// choruses, a pounding half-time bridge, a ride-bell guitar solo.

const R_IN_A: Bar = &[(T2, "x-o-|x-o-|x-o-|x-o-"), (K, "x---|----|x---|----")];
const R_IN_B: Bar = &[
    (T2, "x-o-|x-o-|x-o-|x-o-"),
    (S, "----|x---|----|x---"),
    (K, "x---|----|x-x-|----"),
];
const R_IN_UP: Bar = &[(S, "o-o-|x-x-|xxxx|XXXX"), (K, "x---|x---|x---|x---")];
const R_A: Bar = &[
    (C1, "X---|----|----|----"),
    (H, "--x-|x-x-|x-x-|x-x-"),
    (S, "----|X---|----|X---"),
    (K, "x---|----|x-x-|----"),
];
const R_B: Bar = &[
    (H, "x-x-|x-x-|x-x-|x-x-"),
    (S, "----|X---|----|X---"),
    (K, "x---|--x-|x-x-|----"),
];
const R_C: Bar = &[
    (H, "x-x-|x-x-|x-x-|x-x-"),
    (S, "----|X---|----|X---"),
    (K, "x-x-|----|x-x-|--x-"),
];
const R_D: Bar = &[
    (H, "x-x-|x-x-|x-x-|x---"),
    (O, "----|----|----|--X-"),
    (S, "----|X---|----|X---"),
    (K, "x---|--x-|x-x-|----"),
];
const R_FILL: Bar = &[
    (H, "x-x-|x-x-|x-x-|----"),
    (S, "----|X---|----|xx--"),
    (T1, "----|----|----|--x-"),
    (T2, "----|----|----|---x"),
    (K, "x---|--x-|x-x-|----"),
];
const R_V_START: Bar = &[
    (C1, "x---|----|----|----"),
    (H, "--o-|x-o-|x-o-|x-o-"),
    (S, "----|x---|----|x---"),
    (K, "x---|---x|x---|----"),
];
const R_V_A: Bar = &[
    (H, "x-o-|x-o-|x-o-|x-o-"),
    (S, "----|x---|----|x---"),
    (K, "x---|---x|x---|----"),
];
const R_V_B: Bar = &[
    (H, "x-o-|x-o-|x-o-|x-o-"),
    (S, "----|x---|----|x---"),
    (K, "x---|----|x-x-|---x"),
];
const R_V_C: Bar = &[
    (H, "x-o-|x-o-|x-o-|x---"),
    (O, "----|----|----|--o-"),
    (S, "----|x---|----|x---"),
    (K, "x---|---x|x---|----"),
];
const R_V_UP: Bar = &[
    (H, "x-o-|x-o-|x-o-|----"),
    (S, "----|x---|--g-|xxXX"),
    (K, "x---|---x|x---|x---"),
];
const R_V2_A: Bar = &[
    (H, "x-o-|x-o-|x-o-|x-o-"),
    (S, "----|x--g|----|x-g-"),
    (K, "x---|---x|x-x-|----"),
];
const R_V2_B: Bar = &[
    (H, "x-o-|x-o-|x-o-|x-o-"),
    (S, "--g-|x---|-g--|x--g"),
    (K, "x---|----|x-x-|---x"),
];
const R_CH_A: Bar = &[
    (C1, "X---|----|----|----"),
    (O, "--x-|x-x-|x-x-|x-x-"),
    (S, "----|X---|----|X---"),
    (K, "x---|--x-|x---|--x-"),
];
const R_CH_B: Bar = &[
    (O, "x-x-|x-x-|x-x-|x-x-"),
    (S, "----|X---|----|X---"),
    (K, "x---|--x-|x-x-|----"),
];
const R_CH_C: Bar = &[
    (C2, "X---|----|----|----"),
    (O, "--x-|x-x-|x-x-|x-x-"),
    (S, "----|X---|----|X---"),
    (K, "x---|--x-|x---|--x-"),
];
const R_CH_D: Bar = &[
    (O, "x-x-|x-x-|x-x-|x-x-"),
    (S, "----|X---|----|X-g-"),
    (K, "x-x-|--x-|x---|----"),
];
const R_BIG_FILL: Bar = &[
    (S, "oxxx|----|----|X-X-"),
    (T1, "----|xxxx|----|----"),
    (T2, "----|----|xxxx|----"),
    (K, "x---|x---|x---|X-X-"),
];
const R_BR_A: Bar = &[
    (C1, "X---|----|----|----"),
    (T2, "--x-|x-x-|x-x-|x-x-"),
    (S, "----|----|X---|----"),
    (K, "x---|----|----|x---"),
];
const R_BR_B: Bar = &[
    (T2, "x-x-|x-x-|x-x-|x-x-"),
    (S, "----|----|X---|----"),
    (K, "x---|---x|----|----"),
];
const R_BR_C: Bar = &[
    (T2, "x-x-|x-x-|x-x-|x-x-"),
    (S, "----|----|X---|---g"),
    (K, "x---|----|---x|x---"),
];
const R_BR_D: Bar = &[
    (T2, "x-x-|x-x-|x-x-|----"),
    (S, "----|----|X---|--xx"),
    (K, "x---|----|----|----"),
];
const R_DRIVE: Bar = &[(S, "x---|x---|x---|x---"), (K, "x-x-|x-x-|x-x-|x-x-")];
const R_DRIVE_UP: Bar = &[(S, "o-o-|x-x-|xxxx|XXXX"), (K, "x-x-|x-x-|x-x-|x-x-")];
const R_SOLO_IN: Bar = &[
    (C1, "X---|----|----|----"),
    (R, "--x-|--x-|--x-|--x-"),
    (B, "----|x---|x---|x---"),
    (S, "----|X---|----|X---"),
    (K, "x---|--x-|x-x-|----"),
];
const R_SOLO_A: Bar = &[
    (R, "--x-|--x-|--x-|--x-"),
    (B, "x---|x---|x---|x---"),
    (S, "----|X---|----|X---"),
    (K, "x---|--x-|x---|--x-"),
];
const R_SOLO_B: Bar = &[
    (R, "--x-|--x-|--x-|--x-"),
    (B, "x---|x---|x---|x---"),
    (S, "----|X---|----|X--g"),
    (K, "x-x-|--x-|x-x-|----"),
];
const R_STABS: Bar = &[
    (C1, "X---|----|X---|----"),
    (C2, "----|X---|----|----"),
    (S, "X---|X---|X---|----"),
    (T1, "----|----|----|xx--"),
    (T2, "----|----|----|--xx"),
    (K, "X---|X---|X---|----"),
];
const R_END: Bar = &[
    (C1, "X---|----|----|----"),
    (C2, "X---|----|----|----"),
    (S, "X---|----|----|----"),
    (K, "X---|----|----|----"),
];

fn rock() -> Song {
    let mut w = Writer::new("Iron Sunrise", "Rock", "Hard Rock", 132.);
    let intro = w.pattern("Intro", "4/4", &[R_IN_A, R_IN_A, R_IN_B, R_IN_UP]);
    let riff = w.pattern("Riff", "4/4", &[R_A, R_B, R_C, R_D, R_A, R_B, R_C, R_FILL]);
    let verse = w.pattern(
        "Verse",
        "4/4",
        &[R_V_START, R_V_B, R_V_A, R_V_C, R_V_A, R_V_B, R_V_A, R_V_UP],
    );
    let chorus = w.pattern(
        "Chorus",
        "4/4",
        &[
            R_CH_A, R_CH_B, R_CH_D, R_CH_B, R_CH_C, R_CH_B, R_CH_D, R_FILL,
        ],
    );
    let riff2 = w.pattern("Riff 2", "4/4", &[R_A, R_B, R_C, R_FILL]);
    let verse2 = w.pattern(
        "Verse 2",
        "4/4",
        &[
            R_V_START, R_V2_B, R_V2_A, R_V_C, R_V2_A, R_V2_B, R_V2_A, R_V_UP,
        ],
    );
    let chorus2 = w.pattern(
        "Chorus 2",
        "4/4",
        &[
            R_CH_A, R_CH_B, R_CH_D, R_CH_B, R_CH_C, R_CH_B, R_CH_D, R_BIG_FILL,
        ],
    );
    let bridge = w.pattern(
        "Bridge",
        "4/4",
        &[
            R_BR_A, R_BR_B, R_BR_C, R_BR_D, R_BR_A, R_BR_B, R_DRIVE, R_DRIVE_UP,
        ],
    );
    let solo = w.pattern(
        "Guitar solo",
        "4/4",
        &[
            R_SOLO_IN, R_SOLO_A, R_SOLO_B, R_SOLO_A, R_SOLO_IN, R_SOLO_A, R_SOLO_B, R_FILL,
        ],
    );
    let last = w.pattern(
        "Last chorus",
        "4/4",
        &[
            R_CH_A, R_CH_B, R_CH_C, R_CH_D, R_CH_A, R_CH_B, R_CH_C, R_BIG_FILL,
        ],
    );
    let outro = w.pattern("Outro", "4/4", &[R_A, R_B, R_C, R_STABS]);
    let end = w.pattern("Ending", "4/4", &[R_END, REST]);
    w.play("Intro", intro, 1);
    w.play("Riff", riff, 1);
    w.play("Verse 1", verse, 1);
    w.play("Chorus", chorus, 1);
    w.play("Riff", riff2, 1);
    w.play("Verse 2", verse2, 1);
    w.play("Chorus 2", chorus2, 1);
    w.play("Bridge", bridge, 1);
    w.play("Guitar solo", solo, 1);
    w.play("Last chorus", last, 1);
    w.play("Outro", outro, 1);
    w.play("Ending", end, 1);
    w.song
}

// -------------------------------------------------------- Progressive ----
// Seven Suns: 7/8 verses grouped 2+2+3, a half-time 4/4 chorus on the
// ride, a 5/4 bridge grouped 3+2, unison china hits in 3+3+3+3+2+2, and a
// 7/8 solo section.

const PR_IN_A: Bar = &[(T2, "x-x-|x-x-|x-x-x-"), (K, "x---|----|x-----")];
const PR_IN_B: Bar = &[
    (T2, "x-x-|x-x-|x-x-x-"),
    (T1, "----|x---|----x-"),
    (K, "x---|--x-|x-----"),
];
const PR_V_START: Bar = &[
    (C1, "X---|----|------"),
    (H, "--o-|X-o-|X-o-o-"),
    (S, "----|X---|----X-"),
    (K, "x---|--x-|x-----"),
];
const PR_V_A: Bar = &[
    (H, "X-o-|X-o-|X-o-o-"),
    (S, "----|X---|----X-"),
    (K, "x---|--x-|x-----"),
];
const PR_V_B: Bar = &[
    (H, "X-o-|X-o-|X-o-o-"),
    (S, "----|X---|----X-"),
    (K, "x-x-|--x-|x-x---"),
];
const PR_V_C: Bar = &[
    (H, "X-o-|X-o-|X-o---"),
    (O, "----|----|----o-"),
    (S, "----|X---|--g-X-"),
    (K, "x---|--x-|x-----"),
];
const PR_V_FILL: Bar = &[
    (H, "X-o-|X-o-|------"),
    (S, "----|X---|xx----"),
    (T1, "----|----|--xx--"),
    (T2, "----|----|----xx"),
    (K, "x---|--x-|------"),
];
const PR_RIDE_IN: Bar = &[
    (C1, "X---|----|------"),
    (R, "--x-|x-x-|x-x-x-"),
    (B, "----|x---|x-----"),
    (S, "----|X--g|----X-"),
    (K, "x---|--x-|x-x---"),
];
const PR_RIDE_A: Bar = &[
    (R, "x-x-|x-x-|x-x-x-"),
    (B, "x---|x---|x-----"),
    (S, "----|X--g|----X-"),
    (K, "x---|--x-|x-x---"),
];
const PR_RIDE_B: Bar = &[
    (R, "x-x-|x-x-|x-x-x-"),
    (B, "x---|x---|x-----"),
    (S, "--g-|X---|-g--X-"),
    (K, "x-x-|----|x-----"),
];
const PR_CH_A: Bar = &[
    (C1, "X---|----|----|----"),
    (R, "--x-|x-x-|x-x-|x-x-"),
    (S, "----|----|X---|----"),
    (K, "x--x|--x-|----|--x-"),
];
const PR_CH_B: Bar = &[
    (R, "x-x-|x-x-|x-x-|x-x-"),
    (B, "x---|----|x---|----"),
    (S, "----|----|X---|---g"),
    (K, "x---|--x-|-x--|----"),
];
const PR_CH_C: Bar = &[
    (C2, "X---|----|----|----"),
    (R, "--x-|x-x-|x-x-|x-x-"),
    (S, "----|----|X---|----"),
    (K, "x--x|--x-|----|-xx-"),
];
const PR_CH_D: Bar = &[
    (R, "x-x-|x-x-|x-x-|x---"),
    (SP, "----|----|----|--x-"),
    (S, "----|----|X---|--g-"),
    (K, "x---|--x-|-x--|----"),
];
const PR_CH_FILL: Bar = &[
    (R, "x-x-|x-x-|----|----"),
    (S, "----|----|x-xx|----"),
    (T1, "----|----|----|xx--"),
    (T2, "----|----|----|--xx"),
    (K, "x---|--x-|----|----"),
];
const PR_BR_A: Bar = &[
    (C1, "X---|----|----|----|----"),
    (R, "--x-|x-x-|x-x-|x-x-|x-x-"),
    (B, "----|----|----|x---|----"),
    (S, "----|----|X---|----|X---"),
    (K, "x---|--x-|----|x---|----"),
];
const PR_BR_B: Bar = &[
    (R, "x-x-|x-x-|x-x-|x-x-|x-x-"),
    (B, "x---|----|----|x---|----"),
    (S, "----|----|X---|----|X--g"),
    (K, "x---|--x-|--x-|x---|--x-"),
];
const PR_BR_C: Bar = &[
    (R, "x-x-|x-x-|x-x-|x-x-|x-x-"),
    (B, "x---|----|----|x---|----"),
    (S, "----|----|X---|----|X---"),
    (K, "x-x-|----|--x-|x-x-|----"),
];
const PR_BR_FILL: Bar = &[
    (R, "x-x-|x-x-|x-x-|----|----"),
    (S, "----|----|X---|x-xx|----"),
    (T1, "----|----|----|----|xx--"),
    (T2, "----|----|----|----|--xx"),
    (K, "x---|--x-|----|x---|----"),
];
const PR_HITS: Bar = &[
    (CH, "X--X|--X-|-X--|X-X-"),
    (K, "X--X|--X-|-X--|----"),
    (S, "----|----|----|X-X-"),
];
const PR_HITS_UP: Bar = &[(S, "oooo|xxxx|xxxx|XXXX"), (K, "x---|x---|x---|x---")];
const PR_END: Bar = &[
    (C1, "X---|----|----|----"),
    (CH, "X---|----|----|----"),
    (S, "X---|----|----|----"),
    (K, "X---|----|----|----"),
];

fn progressive() -> Song {
    let mut w = Writer::new("Seven Suns", "Progressive", "Progressive 7/8", 138.);
    let intro = w.pattern("Intro", "7/8", &[PR_IN_A, PR_IN_A, PR_IN_B, PR_V_FILL]);
    let verse = w.pattern(
        "Verse",
        "7/8",
        &[
            PR_V_START, PR_V_B, PR_V_A, PR_V_C, PR_V_A, PR_V_B, PR_V_A, PR_V_FILL,
        ],
    );
    let chorus = w.pattern(
        "Chorus",
        "4/4",
        &[
            PR_CH_A, PR_CH_B, PR_CH_C, PR_CH_D, PR_CH_A, PR_CH_B, PR_CH_C, PR_CH_FILL,
        ],
    );
    let verse2 = w.pattern(
        "Verse 2",
        "7/8",
        &[
            PR_RIDE_IN, PR_RIDE_B, PR_RIDE_A, PR_V_C, PR_RIDE_A, PR_RIDE_B, PR_RIDE_A, PR_V_FILL,
        ],
    );
    let bridge = w.pattern(
        "Bridge",
        "5/4",
        &[
            PR_BR_A, PR_BR_B, PR_BR_C, PR_BR_B, PR_BR_A, PR_BR_B, PR_BR_C, PR_BR_FILL,
        ],
    );
    let hits = w.pattern("Unison", "4/4", &[PR_HITS, PR_HITS, PR_HITS, PR_HITS_UP]);
    let solo = w.pattern(
        "Solo",
        "7/8",
        &[
            PR_RIDE_IN, PR_RIDE_A, PR_RIDE_B, PR_RIDE_A, PR_RIDE_B, PR_RIDE_A, PR_RIDE_B, PR_V_C,
            PR_RIDE_IN, PR_RIDE_B, PR_RIDE_A, PR_RIDE_B, PR_RIDE_A, PR_RIDE_B, PR_RIDE_A,
            PR_V_FILL,
        ],
    );
    let end = w.pattern("Ending", "4/4", &[PR_END, REST]);
    w.play("Intro", intro, 1);
    w.play("Verse 1", verse, 1);
    w.play("Chorus", chorus, 1);
    w.play("Verse 2", verse2, 1);
    w.play("Chorus", chorus, 1);
    w.play("Bridge in 5", bridge, 1);
    w.play("Unison hits", hits, 1);
    w.play("Solo", solo, 1);
    w.play("Last chorus", chorus, 2);
    w.play("Ending", end, 1);
    w.song
}

// --------------------------------------------------------------- Funk ----
// Sunup Strut: accented sixteenth hats, ghost notes between the
// backbeats, open-hat barks, a cowbell chorus and an open drum break.

const FK_IN: Bar = &[(H, "Xoxo|Xoxo|Xoxo|Xoxo"), (K, "x---|----|x---|----")];
const FK_A: Bar = &[
    (H, "Xoxo|Xoxo|Xoxo|Xoxo"),
    (S, "---g|X--g|-g--|X-g-"),
    (K, "x-x-|---x|--x-|----"),
];
const FK_B: Bar = &[
    (H, "Xoxo|Xoxo|Xoxo|Xo--"),
    (O, "----|----|----|--o-"),
    (S, "---g|X--g|-g--|X---"),
    (K, "x---|--x-|--x-|-x--"),
];
const FK_C: Bar = &[
    (H, "Xoxo|Xoxo|Xoxo|Xoxo"),
    (S, "-g-g|X--g|-g-g|X--g"),
    (K, "x-x-|----|x-x-|---x"),
];
const FK_D: Bar = &[
    (H, "Xoxo|Xo--|Xoxo|Xo--"),
    (O, "----|--o-|----|--o-"),
    (S, "---g|X--g|-g--|X---"),
    (K, "x-x-|---x|--x-|----"),
];
const FK_A2: Bar = &[
    (H, "Xoxo|Xoxo|Xoxo|Xoxo"),
    (S, "---g|X--g|-g-g|X-g-"),
    (K, "x-xx|---x|--x-|-x--"),
];
const FK_FILL: Bar = &[
    (H, "Xoxo|Xoxo|----|----"),
    (S, "---g|X--g|x--x|-x-X"),
    (T1, "----|----|-x--|x---"),
    (T2, "----|----|--x-|--x-"),
    (K, "x-x-|---x|----|----"),
];
const FK_CH_A: Bar = &[
    (C1, "X---|----|----|----"),
    (H, "--xo|Xoxo|Xoxo|Xoxo"),
    (S, "---g|X--g|-g-g|X--g"),
    (K, "x--x|--x-|x--x|--x-"),
];
const FK_CH_B: Bar = &[
    (H, "x---|x---|x---|x---"),
    (O, "--o-|--o-|--o-|--o-"),
    (S, "---g|X--g|-g--|X--g"),
    (K, "x---|--x-|x-x-|---x"),
];
const FK_CH_C: Bar = &[
    (H, "x---|x---|x---|x---"),
    (O, "--o-|--o-|--o-|--o-"),
    (S, "-g-g|X--g|-g--|X-g-"),
    (K, "x--x|--x-|--x-|-x--"),
];
const FK_CH_D: Bar = &[
    (H, "x---|x---|x---|x---"),
    (O, "--o-|--o-|--o-|--o-"),
    (CB, "x---|x---|x---|x---"),
    (S, "---g|X--g|-g--|X--g"),
    (K, "x---|--x-|x-x-|---x"),
];
const FK_CH_E: Bar = &[
    (C2, "X---|----|----|----"),
    (H, "--xo|Xoxo|Xoxo|Xoxo"),
    (S, "---g|X--g|-g-g|X--g"),
    (K, "x--x|--x-|x--x|--x-"),
];
const FK_BREAK_A: Bar = &[
    (H, "x-x-|x-x-|x-x-|x-o-"),
    (S, "----|X--g|-g--|X--g"),
    (K, "x-x-|----|--xx|----"),
];
const FK_BREAK_B: Bar = &[
    (H, "x-x-|x-x-|x-x-|x-x-"),
    (S, "----|X--g|-g-X|--g-"),
    (K, "x-x-|----|--x-|-x--"),
];
const FK_DOWN_A: Bar = &[
    (H, "x---|x---|x---|x---"),
    (S, "----|X---|----|X---"),
    (K, "x---|----|--x-|----"),
];
const FK_DOWN_B: Bar = &[
    (H, "x-x-|x-x-|x-x-|x-x-"),
    (S, "----|X---|----|X---"),
    (K, "x---|--x-|--x-|----"),
];
const FK_DOWN_C: Bar = &[
    (H, "Xoxo|Xoxo|Xoxo|Xoxo"),
    (S, "----|X--g|----|X---"),
    (K, "x---|--x-|--x-|----"),
];
const FK_HITS: Bar = &[
    (H, "Xoxo|Xoxo|----|----"),
    (C1, "----|----|--X-|----"),
    (S, "---g|X--g|--X-|----"),
    (K, "x-x-|---x|--X-|----"),
];
const FK_END: Bar = &[
    (C1, "X---|----|----|----"),
    (S, "X---|----|----|----"),
    (K, "X---|----|----|----"),
];

fn funk() -> Song {
    let mut w = Writer::new("Sunup Strut", "Funk", "Funk", 98.);
    let intro = w.pattern("Intro", "4/4", &[FK_IN, FK_A, FK_C, FK_FILL]);
    let verse = w.pattern(
        "Verse",
        "4/4",
        &[FK_A, FK_B, FK_C, FK_D, FK_A, FK_B, FK_C, FK_FILL],
    );
    let chorus = w.pattern(
        "Chorus",
        "4/4",
        &[
            FK_CH_A, FK_CH_B, FK_CH_C, FK_CH_D, FK_CH_E, FK_CH_B, FK_CH_C, FK_FILL,
        ],
    );
    let verse2 = w.pattern(
        "Verse 2",
        "4/4",
        &[FK_A2, FK_B, FK_C, FK_D, FK_A2, FK_B, FK_C, FK_FILL],
    );
    let brk = w.pattern(
        "Drum break",
        "4/4",
        &[
            FK_BREAK_A, FK_BREAK_B, FK_BREAK_A, FK_BREAK_B, FK_DOWN_A, FK_DOWN_B, FK_DOWN_C,
            FK_FILL,
        ],
    );
    let last = w.pattern(
        "Last chorus",
        "4/4",
        &[
            FK_CH_A, FK_CH_B, FK_CH_E, FK_CH_D, FK_CH_A, FK_CH_B, FK_CH_E, FK_FILL,
        ],
    );
    let outro = w.pattern("Outro", "4/4", &[FK_A, FK_B, FK_C, FK_HITS]);
    let end = w.pattern("Ending", "4/4", &[FK_END, REST]);
    w.play("Intro", intro, 1);
    w.play("Verse 1", verse, 1);
    w.play("Chorus", chorus, 1);
    w.play("Verse 2", verse2, 1);
    w.play("Chorus", chorus, 1);
    w.play("Drum break", brk, 1);
    w.play("Last chorus", last, 1);
    w.play("Outro", outro, 1);
    w.play("Ending", end, 1);
    w.song
}

// --------------------------------------------------------------- Jazz ----
// Blue Hour Swing: a 32-bar AABA tune in swing (triplet grid). Spang-a-lang
// ride, hi-hat foot on 2 and 4, feathered bass drum, snare comping that
// changes every bar, the bridge on closed hats, then solos, trading fours
// with drum breaks, the head again and a tag ending.

const RIDE: &str = "o--|x-o|o--|x-o";
const FOOT: &str = "---|x--|---|x--";
const FEATHER: &str = "q--|q--|q--|q--";

const J_TIME: Bar = &[(R, RIDE), (F, FOOT), (K, FEATHER)];
const J_C1: Bar = &[(R, RIDE), (F, FOOT), (K, FEATHER), (S, "---|--g|---|---")];
const J_C2: Bar = &[(R, RIDE), (F, FOOT), (K, FEATHER), (S, "---|---|--g|---")];
const J_C3: Bar = &[(R, RIDE), (F, FOOT), (K, FEATHER), (S, "--g|---|---|--o")];
const J_C4: Bar = &[
    (R, RIDE),
    (F, FOOT),
    (K, "q--|q--|q--|q-x"),
    (S, "---|--g|---|---"),
];
const J_C5: Bar = &[(R, RIDE), (F, FOOT), (K, FEATHER), (S, "---|---|---|o-o")];
const J_C6: Bar = &[(R, RIDE), (F, FOOT), (K, FEATHER), (S, "--g|--g|---|---")];
const J_TURN: Bar = &[
    (R, RIDE),
    (F, FOOT),
    (K, "q--|q--|q--|---"),
    (S, "---|---|--o|x-x"),
];
const J_IN: Bar = &[
    (C1, "x--|---|---|---"),
    (R, "---|x-o|o--|x-o"),
    (F, FOOT),
    (K, "x--|q--|q--|q--"),
];
const J_HAT_IN: Bar = &[
    (C1, "x--|---|---|---"),
    (H, "---|x-o|o--|x-o"),
    (K, "x--|q--|q--|q--"),
];
const J_HAT_A: Bar = &[(H, RIDE), (K, FEATHER), (S, "---|---|---|--g")];
const J_HAT_B: Bar = &[(H, RIDE), (K, FEATHER), (S, "---|--g|---|--g")];
const J_FILL: Bar = &[
    (R, "o--|x-o|---|---"),
    (F, "---|x--|---|---"),
    (S, "---|---|xox|---"),
    (T1, "---|---|---|xo-"),
    (T2, "---|---|---|--x"),
    (K, "q--|q--|---|---"),
];
const J_SOLO_1: Bar = &[(S, "X-o|o-x|-o-|x-o"), (K, "---|---|x--|---"), (F, FOOT)];
const J_SOLO_2: Bar = &[
    (S, "---|---|x-o|---"),
    (T1, "x-o|o--|---|---"),
    (T2, "---|---|---|x-x"),
    (K, "---|x--|---|--x"),
    (F, FOOT),
];
const J_SOLO_3: Bar = &[
    (S, "xox|xox|---|---"),
    (T2, "---|---|x-x|x--"),
    (K, "---|---|---|x--"),
    (F, FOOT),
];
const J_SOLO_4: Bar = &[
    (S, "x-x|x-x|xox|---"),
    (T1, "---|---|---|xo-"),
    (T2, "---|---|---|--x"),
    (F, FOOT),
];
const J_TAG: Bar = &[(R, RIDE), (F, FOOT), (K, FEATHER), (S, "---|---|---|x-x")];
const J_END: Bar = &[
    (C1, "X--|---|---|---"),
    (S, "X--|---|---|---"),
    (K, "X--|---|---|---"),
];

fn jazz() -> Song {
    let mut w = Writer::new("Blue Hour Swing", "Jazz", "Jazz Swing", 168.);
    let intro = w.pattern("Intro", "4/4", &[J_TIME, J_C1, J_C2, J_FILL]);
    let head_a = w.pattern(
        "Head A",
        "4/4",
        &[
            J_IN, J_C1, J_TIME, J_C2, J_TIME, J_C3, J_C1, J_TURN, // A1
            J_TIME, J_C2, J_C1, J_C5, J_TIME, J_C6, J_C1, J_FILL, // A2
        ],
    );
    let head_b = w.pattern(
        "Head B",
        "4/4",
        &[
            J_HAT_IN, J_HAT_B, J_HAT_A, J_HAT_B, J_HAT_A, J_HAT_B, J_HAT_A, J_FILL, // B
            J_IN, J_C1, J_C2, J_C3, J_TIME, J_C5, J_C1, J_TURN, // A3
        ],
    );
    let solo_1 = w.pattern(
        "Solo 1",
        "4/4",
        &[
            J_IN, J_C3, J_C4, J_C2, J_C6, J_C4, J_C5, J_TURN, //
            J_C1, J_C4, J_C3, J_C5, J_C2, J_C4, J_C6, J_FILL,
        ],
    );
    let solo_2 = w.pattern(
        "Solo 2",
        "4/4",
        &[
            J_IN, J_C4, J_C6, J_C3, J_C4, J_C5, J_C2, J_TURN, //
            J_IN, J_C2, J_C4, J_C3, J_C5, J_C4, J_C6, J_FILL,
        ],
    );
    let solo_3 = w.pattern(
        "Solo 3",
        "4/4",
        &[
            J_IN, J_C6, J_C4, J_C5, J_C3, J_C4, J_C1, J_TURN, //
            J_C2, J_C5, J_C4, J_C6, J_C3, J_C4, J_C2, J_FILL,
        ],
    );
    let solo_4 = w.pattern(
        "Solo 4",
        "4/4",
        &[
            J_IN, J_C4, J_C2, J_C4, J_C6, J_C4, J_C3, J_TURN, //
            J_IN, J_C5, J_C4, J_C2, J_C4, J_C6, J_C4, J_FILL,
        ],
    );
    let fours = w.pattern(
        "Trading fours",
        "4/4",
        &[
            J_IN, J_C4, J_C2, J_TURN, J_SOLO_1, J_SOLO_2, J_SOLO_3, J_SOLO_4, //
            J_IN, J_C3, J_C4, J_TURN, J_SOLO_2, J_SOLO_3, J_SOLO_1, J_SOLO_4,
        ],
    );
    let end = w.pattern("Ending", "4/4", &[J_TAG, J_END, REST]);
    w.play("Intro", intro, 1);
    w.play("Head A A", head_a, 1);
    w.play("Head B A", head_b, 1);
    w.play("Solo chorus 1", solo_1, 1);
    w.play("Solo chorus 1", solo_2, 1);
    w.play("Solo chorus 2", solo_3, 1);
    w.play("Solo chorus 2", solo_4, 1);
    w.play("Trading fours", fours, 1);
    w.play("Head out A A", head_a, 1);
    w.play("Head out B A", head_b, 1);
    w.play("Ending", end, 1);
    w.song
}

// -------------------------------------------------------------- Blues ----
// Rooster Shuffle: 12-bar shuffle (triplet grid). Hi-hat shuffle for the
// head, ride shuffle for the solos, a stop-time chorus, a turnaround fill
// every twelfth bar and a classic triplet run down the toms to end.

const SHUFFLE: &str = "x-o|x-o|x-o|x-o";

const BL_START: Bar = &[
    (C1, "X--|---|---|---"),
    (H, "--o|x-o|x-o|x-o"),
    (S, "---|X--|---|X--"),
    (K, "x--|---|x--|---"),
];
const BL_A: Bar = &[(H, SHUFFLE), (S, "---|X--|---|X--"), (K, "x--|---|x--|---")];
const BL_B: Bar = &[(H, SHUFFLE), (S, "---|X--|---|X-g"), (K, "x--|--o|x--|---")];
const BL_C: Bar = &[(H, SHUFFLE), (S, "---|X--|--g|X--"), (K, "x--|---|x--|--o")];
const BL_IV: Bar = &[
    (C2, "x--|---|---|---"),
    (H, "--o|x-o|x-o|x-o"),
    (S, "---|X--|---|X--"),
    (K, "x--|--o|x--|---"),
];
const BL_V: Bar = &[
    (C1, "x--|---|---|---"),
    (H, "--o|x-o|x-o|x-o"),
    (S, "---|X--|---|X--"),
    (K, "x--|---|x--|--o"),
];
const BL_TURN_1: Bar = &[
    (H, "x-o|x-o|---|---"),
    (S, "---|X--|xox|---"),
    (T1, "---|---|---|xo-"),
    (T2, "---|---|---|--x"),
    (K, "x--|---|---|---"),
];
const BL_TURN_2: Bar = &[
    (H, "x-o|x-o|x-o|---"),
    (S, "---|X--|---|xxX"),
    (K, "x--|---|x--|---"),
];
const BL_RIDE_IN: Bar = &[
    (C1, "X--|---|---|---"),
    (R, "--o|x-o|x-o|x-o"),
    (F, "---|x--|---|x--"),
    (S, "---|X--|---|X--"),
    (K, "x--|--o|x--|---"),
];
const BL_RIDE_A: Bar = &[
    (R, SHUFFLE),
    (F, "---|x--|---|x--"),
    (S, "---|X--|---|X--"),
    (K, "x--|--o|x--|---"),
];
const BL_RIDE_B: Bar = &[
    (R, SHUFFLE),
    (F, "---|x--|---|x--"),
    (S, "--g|X--|--g|X-g"),
    (K, "x--|---|x--|--o"),
];
const BL_STOP: Bar = &[
    (C1, "X--|---|---|---"),
    (S, "X--|---|---|---"),
    (K, "X--|---|---|---"),
    (F, "---|x--|---|x--"),
];
const BL_STOP_UP: Bar = &[
    (C1, "X--|---|---|---"),
    (S, "X--|---|---|-ox"),
    (K, "X--|---|---|---"),
    (F, "---|x--|---|---"),
];
const BL_RUN: Bar = &[
    (H, "x-o|---|---|---"),
    (S, "---|xox|---|---"),
    (T1, "---|---|xox|---"),
    (T2, "---|---|---|xox"),
    (K, "x--|---|---|---"),
];
const BL_END: Bar = &[
    (C1, "X--|---|---|---"),
    (C2, "X--|---|---|---"),
    (S, "X--|---|---|---"),
    (K, "X--|---|---|---"),
];

fn blues() -> Song {
    let mut w = Writer::new("Rooster Shuffle", "Blues", "Blues Shuffle", 116.);
    // The intro starts from the V chord: the last four bars of the form.
    let intro = w.pattern("Intro", "4/4", &[BL_V, BL_B, BL_A, BL_TURN_1]);
    let head_1 = w.pattern(
        "Head",
        "4/4",
        &[
            BL_START, BL_A, BL_B, BL_C, BL_IV, BL_B, BL_A, BL_C, BL_V, BL_B, BL_A, BL_TURN_1,
        ],
    );
    let head_2 = w.pattern(
        "Head 2",
        "4/4",
        &[
            BL_START, BL_C, BL_B, BL_A, BL_IV, BL_C, BL_B, BL_A, BL_V, BL_C, BL_B, BL_TURN_2,
        ],
    );
    let solo_1 = w.pattern(
        "Solo",
        "4/4",
        &[
            BL_RIDE_IN, BL_RIDE_A, BL_RIDE_B, BL_RIDE_A, BL_RIDE_IN, BL_RIDE_B, BL_RIDE_A,
            BL_RIDE_B, BL_RIDE_IN, BL_RIDE_A, BL_RIDE_B, BL_TURN_1,
        ],
    );
    let solo_2 = w.pattern(
        "Solo 2",
        "4/4",
        &[
            BL_RIDE_IN, BL_RIDE_B, BL_RIDE_A, BL_RIDE_B, BL_RIDE_IN, BL_RIDE_A, BL_RIDE_B,
            BL_RIDE_A, BL_RIDE_IN, BL_RIDE_B, BL_RIDE_A, BL_TURN_2,
        ],
    );
    let stop = w.pattern(
        "Stop time",
        "4/4",
        &[
            BL_STOP, BL_STOP, BL_STOP, BL_STOP_UP, BL_RIDE_IN, BL_RIDE_A, BL_RIDE_B, BL_RIDE_A,
            BL_RIDE_IN, BL_RIDE_B, BL_RIDE_A, BL_TURN_1,
        ],
    );
    let out = w.pattern(
        "Head out",
        "4/4",
        &[
            BL_START, BL_A, BL_B, BL_C, BL_IV, BL_B, BL_A, BL_C, BL_V, BL_B, BL_A, BL_RUN,
        ],
    );
    let end = w.pattern("Ending", "4/4", &[BL_END, REST]);
    w.play("Intro", intro, 1);
    w.play("Head", head_1, 1);
    w.play("Head 2", head_2, 1);
    w.play("Guitar solo", solo_1, 1);
    w.play("Guitar solo 2", solo_2, 1);
    w.play("Stop time", stop, 1);
    w.play("Head out", out, 1);
    w.play("Ending", end, 1);
    w.song
}
