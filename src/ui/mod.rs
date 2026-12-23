//! The Dawn of Drums window, drawn with Vello through ichos-vello: the
//! skeuomorphic look on a graphite palette with a copper accent.
//! Text fields, the device settings window and keyboard shortcuts use the
//! egui overlay that ichos-vello draws over the scene.

mod about;
mod browser;
mod editor;
mod header;
mod kit;
mod kit_view;
mod mixer;
mod settings;
mod song;

use crate::{content::Content, engine::Control, model::*, Result};
use base64::Engine as _;
use ichos::vello::{
    egui, paint::alpha, Accent, Align2, Color32, Palette, Pos2, Rect, TextStyle, Theme, Typography,
    Ui, Vec2, VelloEditor,
};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering},
        mpsc, Arc,
    },
    time::{Duration, Instant},
};

/// The size the window opens at, and the smallest it can be.
pub const SIZE: (u32, u32) = (1420, 940);
pub const MIN_SIZE: (u32, u32) = (1100, 780);

const ORANGE: Color32 = Color32::from_rgb(244, 137, 77);
const TEAL: Color32 = Color32::from_rgb(92, 195, 177);
const YELLOW: Color32 = Color32::from_rgb(240, 210, 80);
/// One accent per mixer channel, used by pads, the editor grid and strip name plates.
const CHANNEL_COLORS: [Color32; CHANNELS] = [
    ORANGE,                           // kick
    YELLOW,                           // snare
    TEAL,                             // hi-hat
    Color32::from_rgb(164, 104, 255), // rack tom
    Color32::from_rgb(206, 128, 255), // floor tom
    Color32::from_rgb(104, 140, 255), // crash L
    Color32::from_rgb(120, 180, 255), // crash R
    Color32::from_rgb(90, 220, 150),  // ride
    Color32::from_rgb(236, 120, 226), // china
    Color32::from_rgb(110, 214, 240), // splash
    Color32::from_rgb(255, 112, 92),  // cowbell
];
const SNAPS: [f64; 3] = [1., 0.5, 1. / 3.];
const SIGNATURES: [&str; 9] = [
    "4/4", "3/4", "5/4", "5/8", "6/8", "7/8", "9/8", "11/8", "12/8",
];
const KIT_NAMES: [&str; 5] = [
    "Studio birch",
    "Dry birch",
    "Bright rock",
    "Loose hats",
    "Dark ride",
];
const MIX_NAMES: [&str; 6] = [
    "Studio natural",
    "Modern punch",
    "Big room",
    "Dry & intimate",
    "Vintage warmth",
    "Crisp funk",
];

/// The logo badge beside the name in the header: the app icon at 96 px.
const LOGO: &[u8] = include_bytes!("../../docs/logo/dawn-of-drums-badge.png");
/// The logo shown large in the About box.
const ABOUT_LOGO: &[u8] = include_bytes!("../../docs/logo/dawn-of-drums-about.png");

/// The Dawn of Drums look: the skeuomorphic skin on a graphite palette
/// with a copper accent.
fn iron_theme() -> Theme {
    let mut palette = Palette::graphite();
    palette.background = Color32::from_rgb(21, 22, 25);
    palette.accent = ORANGE;
    palette.accents = [ORANGE, TEAL, Accent::VIOLET, YELLOW];
    let typography = Typography {
        heading_size: 15.,
        ..Default::default()
    };
    Theme::skeuomorphic()
        .with_palette(palette)
        .with_typography(typography)
}
fn to_db(gain: f32) -> f32 {
    if gain <= 0.001 {
        -60.
    } else {
        (20. * gain.log10()).max(-60.)
    }
}
fn from_db(db: f32) -> f32 {
    if db <= -59.9 {
        0.
    } else {
        10f32.powf(db / 20.)
    }
}
fn peak_db(peak: f32) -> f32 {
    if peak <= 0. {
        -120.
    } else {
        20. * peak.log10()
    }
}
fn percent(v: f32) -> String {
    format!("{:.0}%", v * 100.)
}
fn decibels(v: f32) -> String {
    format!("{v:+.1} dB")
}
fn pan_text(v: f32) -> String {
    if v.abs() < 0.01 {
        "C".into()
    } else if v < 0. {
        format!("L{:.0}", -v * 100.)
    } else {
        format!("R{:.0}", v * 100.)
    }
}
fn milliseconds(v: f32) -> String {
    if v >= 100. {
        format!("{v:.0} ms")
    } else {
        format!("{v:.1} ms")
    }
}
/// Text of `size` and `weight` in Inter.
fn font(size: f32, weight: f32, color: Color32) -> TextStyle {
    TextStyle {
        size,
        weight,
        color,
        ..TextStyle::default()
    }
}
/// Plain body text, as egui's default label was.
fn body(size: f32, color: Color32) -> TextStyle {
    font(size, 420., color)
}
/// Paints `text` on one line, cut with "…" to fit `width`. Returns where it
/// went and whether it was cut.
fn text_elided(
    ui: &mut Ui<'_>,
    pos: Pos2,
    anchor: Align2,
    text: &str,
    style: &TextStyle,
    width: f32,
) -> (Rect, bool) {
    if ui.text_size(text, style).x <= width {
        return (ui.text(pos, anchor, text, style), false);
    }
    let chars: Vec<char> = text.chars().collect();
    let cut = |n: usize| chars[..n].iter().collect::<String>().trim_end().to_string() + "…";
    let (mut lo, mut hi) = (0, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if ui.text_size(&cut(mid), style).x <= width {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    (ui.text(pos, anchor, &cut(lo), style), true)
}
/// A small dark tooltip by `pos`, kept inside `bounds`.
fn tooltip(ui: &mut Ui<'_>, bounds: Rect, pos: Pos2, text: &str) {
    let style = body(12., Color32::WHITE);
    let size = ui.text_size(text, &style);
    let r = Align2::LEFT_BOTTOM
        .anchor_size(pos + Vec2::new(14., -10.), size)
        .expand2(Vec2::new(8., 4.));
    let r = r.translate(Vec2::new(
        (bounds.right() - 4. - r.right()).min(0.),
        (bounds.top() + 4. - r.top()).max(0.),
    ));
    let mut p = ui.painter();
    p.rect_filled(r, 6., Color32::from_black_alpha(210));
    p.rect_stroke(
        r,
        6.,
        ichos::vello::Stroke::new(1., alpha(Color32::WHITE, 0.12)),
    );
    ui.text(r.min + Vec2::new(8., 4.), Align2::LEFT_TOP, text, &style);
}
type DragState = (f64, usize, Vec<(usize, f64, String)>);
type ImportResult = std::result::Result<(usize, Vec<CustomSample>), String>;
/// The kit playing, once one has been built and installed.
struct Audio {
    control: Control,
}
struct ExportJob {
    rx: mpsc::Receiver<std::result::Result<String, String>>,
    cancel: Arc<AtomicBool>,
    progress: Arc<AtomicU32>,
}

pub struct IronRoom {
    content: Arc<Content>,
    project: Project,
    audio: Option<Audio>,
    /// The device, MIDI input and kit builder.
    studio: crate::audio::Audio,
    sound_dirty: bool,
    schedule_dirty: bool,
    device: Option<usize>,
    midi: Option<usize>,
    devices: Vec<String>,
    ports: Vec<String>,
    tab: usize,
    query: String,
    family: String,
    groove: Option<usize>,
    /// How far the groove list is scrolled, in rows.
    groove_scroll: f32,
    /// The browser shows songs rather than grooves.
    browse_songs: bool,
    song_query: String,
    genre: String,
    song_choice: Option<usize>,
    /// How far the browser's song list is scrolled, in rows.
    song_list_scroll: f32,
    /// Start playing once the next schedule reaches the engine.
    play_when_scheduled: bool,
    selected_lane: usize,
    selected_channel: usize,
    selected_hits: Vec<usize>,
    snap: f64,
    tool: usize,
    drag: Option<DragState>,
    marquee: Option<Pos2>,
    /// The drum grid's scroll, in points.
    grid_scroll: Vec2,
    /// The press on the drum grid has moved far enough to be a drag.
    grid_moved: bool,
    /// The song list's scroll, in points.
    song_scroll: f32,
    /// The mixer's horizontal scroll, in points, when the strips don't fit.
    mixer_scroll: f32,
    clipboard: Vec<Hit>,
    undo: Vec<Project>,
    redo: Vec<Project>,
    status: String,
    project_path: Option<PathBuf>,
    settings: bool,
    job: Option<ExportJob>,
    import: Option<mpsc::Receiver<ImportResult>>,
    no_audio: bool,
    autosave: PathBuf,
    autosave_at: Instant,
    autosave_dirty: bool,
    peaks: [f32; CHANNELS],
    master_peak: f32,
    kit_name: usize,
    mix_name: usize,
    playing_after_prepare: bool,
    ui_smoke: Option<PathBuf>,
    smoke_frames: u32,
    flash: [f32; LANES],
    /// Kit tab view: 0 = drum kit illustration, 1 = pads.
    kit_view: usize,
    /// The kit picture, decoded on first use (or why it couldn't be).
    kit_photo: Option<std::result::Result<ichos::vello::Image, String>>,
    /// The logo badge beside the name in the header.
    logo: Option<ichos::vello::Image>,
    /// The About box is open (opened by clicking the header logo).
    about: bool,
    /// The large logo for the About box.
    about_logo: Option<ichos::vello::Image>,
    /// When the last frame was drawn, to fade meters at the same speed at any
    /// frame rate.
    last_frame: Instant,
}
impl IronRoom {
    pub fn new(
        content: Arc<Content>,
        project: Project,
        no_audio: bool,
        ui_smoke: Option<PathBuf>,
    ) -> Self {
        let autosave = data_dir().join("autosave.ironroom-s");
        let mut app = Self {
            content,
            project,
            audio: None,
            studio: crate::audio::Audio::new(),
            sound_dirty: false,
            schedule_dirty: false,
            device: None,
            midi: None,
            devices: crate::audio::Audio::devices(),
            ports: crate::audio::Audio::midi_inputs(),
            tab: 0,
            query: String::new(),
            family: "All styles".into(),
            groove: Some(0),
            groove_scroll: 0.,
            browse_songs: false,
            song_query: String::new(),
            genre: "All genres".into(),
            song_choice: None,
            song_list_scroll: 0.,
            play_when_scheduled: false,
            selected_lane: 0,
            selected_channel: 0,
            selected_hits: vec![],
            snap: 1.,
            tool: 0,
            drag: None,
            marquee: None,
            grid_scroll: Vec2::ZERO,
            grid_moved: false,
            song_scroll: 0.,
            mixer_scroll: 0.,
            clipboard: vec![],
            undo: vec![],
            redo: vec![],
            status: "Loading acoustic engine…".into(),
            project_path: None,
            settings: false,
            job: None,
            import: None,
            no_audio,
            autosave,
            autosave_at: Instant::now(),
            autosave_dirty: false,
            peaks: [0.; CHANNELS],
            master_peak: 0.,
            kit_name: 0,
            mix_name: 0,
            playing_after_prepare: false,
            ui_smoke,
            smoke_frames: 0,
            flash: [0.; LANES],
            kit_view: 0,
            kit_photo: None,
            logo: ichos::vello::Image::from_png(LOGO),
            about: false,
            about_logo: ichos::vello::Image::from_png(ABOUT_LOGO),
            last_frame: Instant::now(),
        };
        if no_audio {
            app.status = "Offline editing · WAV and MIDI export available".into();
        } else {
            app.prepare_sound();
        }
        app
    }
    fn checkpoint(&mut self) {
        self.undo.push(self.project.clone());
        trim_history(&mut self.undo);
        self.redo.clear();
    }
    fn changed(&mut self) {
        self.schedule_dirty = true;
        self.autosave_dirty = true;
    }
    fn sound_changed(&mut self) {
        self.sound_dirty = true;
        self.changed();
    }
    fn prepare_sound(&mut self) {
        if self.studio.is_building() {
            return;
        }
        self.playing_after_prepare = self
            .audio
            .as_ref()
            .is_some_and(|a| a.control.shared.running.load(Ordering::Relaxed));
        self.sound_dirty = false;
        if !self.studio.is_live() {
            let device = self.device.and_then(|i| self.devices.get(i)).cloned();
            if let Err(error) = self.studio.start(device.as_deref()) {
                self.status =
                    format!("Audio unavailable: {error}. Edit and export remain available.");
                return;
            }
            let port = self.midi.and_then(|i| self.ports.get(i)).cloned();
            if let Err(error) = self.studio.connect_midi(port.as_deref()) {
                self.status = format!("MIDI input unavailable: {error}");
            }
        }
        self.studio
            .rebuild(self.content.clone(), self.project.clone());
        self.status = "Preparing sample voices and mixer…".into();
    }
    fn accept_sound(&mut self) {
        match self.studio.poll() {
            Some(Ok(())) => {
                if let Some(control) = self.studio.control.take() {
                    if self.playing_after_prepare {
                        control.play();
                    }
                    self.audio = Some(Audio { control });
                    self.status = self.studio.describe();
                    self.schedule_dirty = true;
                }
            }
            Some(Err(error)) => {
                self.status =
                    format!("Audio unavailable: {error}. Edit and export remain available.")
            }
            None => {}
        }
    }
    fn tick(&mut self) {
        // Meters fall as they did at the old 30 frames a second, at any rate.
        let frames = (self.last_frame.elapsed().as_secs_f32() * 30.).min(4.);
        self.last_frame = Instant::now();
        self.accept_sound();
        if let Some(audio) = &mut self.audio {
            audio.control.collect();
            if self.schedule_dirty {
                match Schedule::build(&self.project, &self.content) {
                    Ok(s) => {
                        if audio.control.publish(s) {
                            self.schedule_dirty = false;
                            if std::mem::take(&mut self.play_when_scheduled) {
                                audio.control.play();
                            }
                        }
                    }
                    Err(e) => {
                        self.status = e.to_string();
                        self.schedule_dirty = false;
                    }
                }
            }
            for (i, v) in self.peaks.iter_mut().enumerate() {
                *v = f32::from_bits(audio.control.shared.peaks[i].load(Ordering::Relaxed))
                    .max(*v * 0.88f32.powf(frames));
            }
            self.master_peak = f32::from_bits(audio.control.shared.peak.load(Ordering::Relaxed))
                .max(self.master_peak * 0.9f32.powf(frames));
        }
        for f in &mut self.flash {
            *f *= 0.82f32.powf(frames);
        }
        let mut recorded = Vec::new();
        if let Some(audio) = &mut self.audio {
            while let Ok(hit) = audio.control.recorded.pop() {
                recorded.push(hit);
            }
        }
        if !recorded.is_empty() {
            self.checkpoint();
            for h in recorded {
                let mut step = h.step;
                let mut pattern = self.project.selected;
                if self.project.song_mode && !self.project.song.is_empty() {
                    'song: for clip in &self.project.song {
                        let length = self.project.patterns[clip.pattern].length();
                        for _ in 0..clip.repeats {
                            if step < length {
                                pattern = clip.pattern;
                                break 'song;
                            }
                            step -= length;
                        }
                    }
                }
                if step < self.project.patterns[pattern].length()
                    && self.project.patterns[pattern].events.len() < 8192
                {
                    self.project.patterns[pattern].events.push(Hit {
                        lane: self.content.library.lanes[h.lane].id.clone(),
                        step,
                        velocity: h.velocity,
                        ..Default::default()
                    });
                }
            }
            self.changed();
        }
        if let Some(result) = self.job.as_ref().and_then(|j| j.rx.try_recv().ok()) {
            self.status = result.unwrap_or_else(|e| e);
            self.job = None;
        }
        if let Some(result) = self.import.as_ref().and_then(|j| j.try_recv().ok()) {
            self.import = None;
            match result {
                Ok((lane, samples)) => {
                    self.checkpoint();
                    self.project.custom[lane] = samples;
                    self.sound_changed();
                    if !self.no_audio {
                        self.prepare_sound();
                    }
                    self.status =
                        "Custom recordings imported; save the project to keep a portable copy."
                            .into();
                }
                Err(e) => self.status = e,
            }
        }
        if self.autosave_dirty && self.autosave_at.elapsed() > Duration::from_secs(15) {
            if self.project.custom.iter().all(Vec::is_empty) {
                if let Some(parent) = self.autosave.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if self.project.save(&self.autosave, &self.content).is_ok() {
                    self.autosave_dirty = false;
                }
            }
            self.autosave_at = Instant::now();
        }
    }
    fn audition(&mut self, lane: usize, soft: bool) {
        self.trigger(lane, if soft { 55 } else { 108 });
    }
    fn trigger(&mut self, lane: usize, velocity: u8) {
        self.selected_lane = lane;
        self.selected_channel = self.content.channel_index(lane);
        self.flash[lane] = f32::from(velocity) / 127.;
        if let Some(audio) = &mut self.audio {
            if !audio.control.trigger(lane, velocity) {
                self.status = "Audition queue full".into();
            }
        }
    }
    fn play_stop(&mut self) {
        if let Some(audio) = &self.audio {
            if audio.control.shared.running.load(Ordering::Relaxed) {
                audio.control.stop();
            } else {
                audio.control.play();
            }
        } else if !self.no_audio {
            self.prepare_sound();
            self.playing_after_prepare = true;
        }
    }
    fn undo(&mut self, redo: bool) {
        let next = if redo {
            self.redo.pop()
        } else {
            self.undo.pop()
        };
        if let Some(next) = next {
            if redo {
                self.undo.push(self.project.clone());
                trim_history(&mut self.undo);
            } else {
                self.redo.push(self.project.clone());
                trim_history(&mut self.redo);
            }
            self.project = next;
            self.selected_hits.clear();
            self.sound_changed();
        }
    }
    fn save(&mut self, save_as: bool) {
        let path = if save_as || self.project_path.is_none() {
            rfd::FileDialog::new()
                .add_filter("Dawn of Drums project", &["ironroom-s"])
                .set_file_name("session.ironroom-s")
                .save_file()
        } else {
            self.project_path.clone()
        };
        if let Some(path) = path {
            match self.project.save(&path, &self.content) {
                Ok(()) => {
                    self.status = format!("Saved {}", path.display());
                    self.project_path = Some(path);
                    self.autosave_dirty = false;
                }
                Err(e) => self.status = e.to_string(),
            }
        }
    }
    fn open(&mut self, path: Option<PathBuf>) {
        let path = path.or_else(|| {
            rfd::FileDialog::new()
                .add_filter("Dawn of Drums project", &["ironroom-s"])
                .pick_file()
        });
        if let Some(path) = path {
            match Project::open(&path, &self.content) {
                Ok(p) => {
                    self.checkpoint();
                    self.project = p;
                    self.project_path = Some(path);
                    self.selected_hits.clear();
                    self.sound_changed();
                    if !self.no_audio {
                        self.prepare_sound();
                    }
                }
                Err(e) => self.status = e.to_string(),
            }
        }
    }
    fn export(&mut self, wav: bool) {
        if self.job.is_some() {
            return;
        }
        let path = if wav {
            rfd::FileDialog::new()
                .add_filter("24-bit WAV", &["wav"])
                .set_file_name("dawn-of-drums-mix.wav")
                .save_file()
        } else {
            rfd::FileDialog::new()
                .add_filter("Standard MIDI", &["mid"])
                .set_file_name("dawn-of-drums-groove.mid")
                .save_file()
        };
        let Some(path) = path else {
            return;
        };
        let content = self.content.clone();
        let project = self.project.clone();
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(AtomicU32::new(0));
        let c = cancel.clone();
        let p = progress.clone();
        std::thread::spawn(move || {
            let result = if wav {
                crate::export::wav(content, &project, &path, 44100, &c, &p)
                    .map(|n| format!("Exported {} · {n} stereo frames", path.display()))
            } else {
                crate::export::midi(&content, &project, &path)
                    .map(|n| format!("Exported {} · {n} drum hits", path.display()))
            };
            let _ = tx.send(result.map_err(|e| e.to_string()));
        });
        self.job = Some(ExportJob {
            rx,
            cancel,
            progress,
        });
        self.status = "Exporting on a background worker…".into();
    }
    fn import_samples(&mut self) {
        if self.import.is_some() {
            return;
        }
        let Some(paths) = rfd::FileDialog::new()
            .add_filter("Audio samples", &["wav", "mp3", "flac", "aiff", "aif"])
            .pick_files()
        else {
            return;
        };
        let lane = self.selected_lane;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let result = (|| -> Result<_> {
                if paths.len() > 64 {
                    return Err("Choose at most 64 recordings".into());
                }
                let mut out = Vec::new();
                let mut total = 0;
                for path in paths {
                    let metadata = std::fs::metadata(&path)?;
                    if metadata.len() > 32 * 1024 * 1024 {
                        return Err("Sample exceeds 32 MiB".into());
                    }
                    total += metadata.len();
                    if total > 64 * 1024 * 1024 {
                        return Err("Import exceeds 64 MiB".into());
                    }
                    let bytes = std::fs::read(&path)?;
                    crate::content::decode(&bytes)?;
                    let name = path.file_name().unwrap().to_string_lossy().to_string();
                    let velocity = name
                        .split('_')
                        .find_map(|s| {
                            s.strip_prefix('v')
                                .and_then(|x| x.split('.').next()?.parse::<u8>().ok())
                        })
                        .unwrap_or(127);
                    if velocity == 0 || velocity > 127 {
                        return Err("Velocity filename must use v1…v127".into());
                    }
                    out.push(CustomSample {
                        velocity,
                        name,
                        data: base64::prelude::BASE64_STANDARD.encode(bytes),
                    });
                }
                Ok((lane, out))
            })();
            let _ = tx.send(result.map_err(|e| e.to_string()));
        });
        self.import = Some(rx);
    }
    fn playing(&self) -> bool {
        self.audio
            .as_ref()
            .is_some_and(|a| a.control.shared.running.load(Ordering::Relaxed))
    }
    fn recording(&self) -> bool {
        self.audio
            .as_ref()
            .is_some_and(|a| a.control.shared.record.load(Ordering::Relaxed))
    }
    fn apply_sound(&mut self) {
        if self.no_audio {
            self.sound_dirty = false;
        } else {
            self.prepare_sound();
        }
    }
    fn load_groove(&mut self, index: usize) {
        self.checkpoint();
        self.project.patterns[self.project.selected] =
            Pattern::from_groove(&self.content.library.grooves[index]);
        self.selected_hits.clear();
        self.changed();
        self.tab = 1;
    }
    fn set_velocity(&mut self, v: u8) {
        for i in self.selected_hits.clone() {
            if let Some(h) = self.project.pattern_mut().events.get_mut(i) {
                h.velocity = v;
            }
        }
        self.changed();
    }
    fn delete_selection(&mut self) {
        if self.selected_hits.is_empty() {
            return;
        }
        self.checkpoint();
        let selected = self.selected_hits.clone();
        let mut i = 0;
        self.project.pattern_mut().events.retain(|_| {
            let keep = !selected.contains(&i);
            i += 1;
            keep
        });
        self.selected_hits.clear();
        self.changed();
    }
    fn add_repeats(&mut self, count: usize, spacing: f64) {
        self.checkpoint();
        let selected: Vec<_> = self
            .selected_hits
            .iter()
            .filter_map(|i| self.project.pattern().events.get(*i).cloned())
            .collect();
        let length = self.project.pattern().length();
        for h in selected {
            for n in 1..count {
                let mut hit = h.clone();
                hit.step += n as f64 * spacing;
                if hit.step < length && self.project.pattern().events.len() < 8192 {
                    self.project.pattern_mut().events.push(hit);
                }
            }
        }
        self.changed();
    }
    fn shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let command = ctx.input(|i| i.modifiers.command);
        if ctx.input(|i| i.key_pressed(egui::Key::Space)) {
            self.play_stop();
        }
        if command {
            if ctx.input(|i| i.key_pressed(egui::Key::S)) {
                self.save(ctx.input(|i| i.modifiers.shift));
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Z)) {
                self.undo(ctx.input(|i| i.modifiers.shift));
            }
            if self.tab == 1 {
                if ctx.input(|i| i.key_pressed(egui::Key::A)) {
                    self.selected_hits = (0..self.project.pattern().events.len()).collect();
                }
                if ctx.input(|i| i.key_pressed(egui::Key::C)) {
                    self.clipboard = self
                        .selected_hits
                        .iter()
                        .filter_map(|i| self.project.pattern().events.get(*i).cloned())
                        .collect();
                }
                if ctx.input(|i| i.key_pressed(egui::Key::V)) && !self.clipboard.is_empty() {
                    self.checkpoint();
                    let offset = self
                        .clipboard
                        .iter()
                        .map(|h| h.step)
                        .fold(f64::INFINITY, f64::min);
                    let length = self.project.pattern().length();
                    self.selected_hits.clear();
                    for mut h in self.clipboard.clone() {
                        h.step = (h.step - offset + 4.).min(length - 0.00001);
                        if self.project.pattern().events.len() < 8192 {
                            self.selected_hits.push(self.project.pattern().events.len());
                            self.project.pattern_mut().events.push(h);
                        }
                    }
                    self.changed();
                }
            }
            return;
        }
        if self.tab == 1
            && ctx
                .input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace))
        {
            self.delete_selection();
        }
        if ctx.input(|i| i.key_pressed(egui::Key::X)) {
            if let Some(a) = &self.audio {
                a.control.shared.panic.store(true, Ordering::Release);
            }
        }
        let keys = [
            egui::Key::B,
            egui::Key::F,
            egui::Key::D,
            egui::Key::G,
            egui::Key::H,
            egui::Key::J,
            egui::Key::K,
            egui::Key::L,
            egui::Key::R,
            egui::Key::T,
            egui::Key::Q,
            egui::Key::W,
            egui::Key::E,
            egui::Key::Y,
            egui::Key::U,
            egui::Key::I,
            egui::Key::O,
        ];
        for (i, key) in keys.iter().enumerate() {
            if ctx.input(|input| input.key_pressed(*key)) {
                self.audition(i, ctx.input(|i| i.modifiers.shift));
            }
        }
    }
    /// Draws a frame. `live` is false offscreen (snapshot tests), where there
    /// is no egui overlay: no text fields, settings window or shortcuts.
    pub fn draw(&mut self, ui: &mut Ui<'_>, live: bool) {
        self.tick();
        if live {
            let ctx = ui.egui();
            self.shortcuts(ctx);
        }
        for path in ui.input().dropped.clone() {
            if path.extension().is_some_and(|e| e == "ironroom-s") {
                self.open(Some(path));
            }
        }
        let theme = ui.theme().clone();
        let full = ui.rect();
        ui.painter().rect_filled(full, 0., theme.palette.background);

        let (w, h) = (full.width(), full.height());
        let m = 16.;
        let header = Rect::from_min_size(Pos2::new(m, 12.), Vec2::new(w - 2. * m, 40.));
        let transport = Rect::from_min_size(Pos2::new(m, 62.), Vec2::new(w - 2. * m, 80.));
        let footer_h = if self.job.is_some() { 56. } else { 28. };
        let footer = Rect::from_min_max(Pos2::new(m + 2., h - footer_h), Pos2::new(w - m, h - 4.));
        let mixer_h = (h * 0.31).clamp(250., 340.);
        let mixer = Rect::from_min_max(
            Pos2::new(m, footer.top() - mixer_h),
            Pos2::new(w - m, footer.top() - 6.),
        );
        let top = transport.bottom() + 12.;
        let browser = Rect::from_min_max(Pos2::new(m, top), Pos2::new(m + 264., mixer.top() - 12.));
        let center = Rect::from_min_max(
            Pos2::new(browser.right() + 16., top),
            Pos2::new(w - m, mixer.top() - 12.),
        );

        // egui takes the pointer over the settings window, so the panel
        // under it doesn't react.
        // While the About box is open, the page under it takes no input.
        let was_open = self.about;
        let covers: &[Rect] = if self.about { &[full] } else { &[] };
        ui.beneath(covers, |ui| {
            self.header(ui, header);
            self.transport(ui, transport);
            self.browser(ui, browser, live);
            self.pages(ui, center, live);
            self.mixer(ui, mixer);
            self.footer(ui, footer);
        });
        if self.about {
            self.about_box(ui, live, !was_open);
        }
        if live && self.settings {
            let ctx = ui.egui();
            self.settings_window(ctx);
        }

        self.smoke_frames += 1;
        if self.ui_smoke.is_some() && self.smoke_frames == 12 {
            self.tab = 1;
        }
        if self.ui_smoke.is_some() && self.smoke_frames == 35 {
            if let Some(audio) = &self.audio {
                audio.control.play();
            }
        }
        if let Some(path) = &self.ui_smoke {
            if self.smoke_frames == 120 {
                let receipt = serde_json::json!({"frames":self.smoke_frames,"tab":"drum editor","grooves":self.content.library.grooves.len(),"samples":self.content.sample_count,"pattern_hits":self.project.pattern().events.len(),"project_valid":self.project.validate(&self.content).is_ok(),"backend":"ichos-vello wgpu","audio_connected":self.audio.is_some(),"audio":self.studio.describe(),"audio_peak":self.audio.as_ref().map(|a|f32::from_bits(a.control.shared.peak.load(Ordering::Relaxed)))});
                let _ = std::fs::write(path, receipt.to_string());
                self.studio.stop();
                std::process::exit(0);
            }
        }
    }
    /// The tabs over the middle of the window and the page they show.
    fn pages(&mut self, ui: &mut Ui<'_>, rect: Rect, live: bool) {
        let tabs = Rect::from_min_size(rect.min, Vec2::new(rect.width().min(640.), 32.));
        let mut tab = self.tab;
        let names = ["KIT", "DRUM EDITOR", "SONG", "CHANNEL FX"];
        if ichos::vello::Segmented::new(ichos::vello::Choice::index(&mut tab, &names))
            .show(ui, tabs)
            .changed
        {
            self.tab = tab;
        }
        ichos::vello::caption(
            ui,
            Pos2::new(rect.right(), tabs.center().y),
            Align2::RIGHT_CENTER,
            &format!("{} SAMPLES · 17 ARTICULATIONS", self.content.sample_count),
        );
        let page = Rect::from_min_max(Pos2::new(rect.left(), tabs.bottom() + 10.), rect.max);
        match self.tab {
            0 => self.kit(ui, page),
            1 => self.editor(ui, page, live),
            2 => self.song(ui, page),
            _ => self.channel_fx(ui, page),
        }
    }
}

/// The window: Dawn of Drums laid out at the window's size each frame.
pub fn editor(app: IronRoom) -> VelloEditor<IronRoom> {
    VelloEditor::new(SIZE, app, |ui, app| app.draw(ui, true))
        .with_theme(iron_theme())
        .with_resizing(MIN_SIZE)
}

/// Opens the Dawn of Drums window and runs until it closes.
pub fn run(app: IronRoom) -> Result<()> {
    use ichos::Editor as _;
    let mut window = editor(app);
    window
        .run_window("Dawn of Drums", Arc::new(ichos::DirectHost))
        .map_err(|e| e.to_string().into())
}

fn trim_history(history: &mut Vec<Project>) {
    let bytes = |p: &Project| {
        p.custom
            .iter()
            .flatten()
            .map(|s| s.data.len())
            .sum::<usize>()
    };
    let mut encoded = history.iter().map(bytes).sum::<usize>();
    while history.len() > 48 || (encoded > 128 * 1024 * 1024 && history.len() > 1) {
        encoded = encoded.saturating_sub(bytes(&history.remove(0)));
    }
}

pub fn data_dir() -> PathBuf {
    if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("IronRoomSoniclaw")
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("Library/Application Support/IronRoomSoniclaw")
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .unwrap_or_else(std::env::temp_dir)
                    .join(".local/share")
            })
            .join("iron-room-soniclaw")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::find_assets;

    /// Draws every page offscreen, as a check that each lays out without
    /// panicking. With `IRON_ROOM_SNAPSHOTS` set to a folder, saves a PNG of
    /// each there to look at.
    #[test]
    fn every_page_draws() {
        let content = Content::load(&find_assets(None).unwrap()).unwrap();
        let mut project = Project::factory(&content);
        project.patterns[0] = Pattern::from_groove(&content.library.grooves[0]);
        let mut app = IronRoom::new(content, project, true, None);
        let out = std::env::var_os("IRON_ROOM_SNAPSHOTS").map(PathBuf::from);
        for (tab, name) in ["kit", "editor", "song", "channel-fx"].iter().enumerate() {
            app.tab = tab;
            if tab == 2 {
                app.project.song.push(Clip {
                    pattern: 0,
                    repeats: 2,
                });
            }
            let Some(shot) =
                ichos::vello::offscreen::render(SIZE, 2., iron_theme(), |ui| app.draw(ui, false))
            else {
                eprintln!("no GPU: skipped");
                return;
            };
            assert!(
                shot.rgba.chunks(4).any(|p| p[0] > 200),
                "{name} drew nothing bright"
            );
            if let Some(dir) = &out {
                shot.save_png(&dir.join(format!("{name}.png"))).unwrap();
            }
        }
        // The browser's song list, with a song picked.
        app.tab = 0;
        app.browse_songs = true;
        app.song_choice = Some(0);
        if let Some(shot) =
            ichos::vello::offscreen::render(SIZE, 2., iron_theme(), |ui| app.draw(ui, false))
        {
            if let Some(dir) = &out {
                shot.save_png(&dir.join("songs.png")).unwrap();
            }
        }
        // A song loaded: the song page shows its arrangement.
        let song = app.content.songs[0].clone();
        app.project.load_song(&song);
        app.tab = 2;
        if let Some(shot) =
            ichos::vello::offscreen::render(SIZE, 2., iron_theme(), |ui| app.draw(ui, false))
        {
            if let Some(dir) = &out {
                shot.save_png(&dir.join("song-loaded.png")).unwrap();
            }
        }
        app.browse_songs = false;
        // A swing song in the drum editor: its triplet grid.
        if let Some(song) = app
            .content
            .songs
            .iter()
            .find(|s| s.genre == "Jazz")
            .cloned()
        {
            app.project.load_song(&song);
            app.project.selected = 1;
            app.tab = 1;
            if let Some(shot) =
                ichos::vello::offscreen::render(SIZE, 2., iron_theme(), |ui| app.draw(ui, false))
            {
                if let Some(dir) = &out {
                    shot.save_png(&dir.join("editor-swing.png")).unwrap();
                }
            }
        }
        // The About box, open over the kit page.
        app.tab = 0;
        app.about = true;
        if let Some(shot) =
            ichos::vello::offscreen::render(SIZE, 2., iron_theme(), |ui| app.draw(ui, false))
        {
            if let Some(dir) = &out {
                shot.save_png(&dir.join("about.png")).unwrap();
            }
        }
        assert!(app.about, "the About box stays open with no click");
        app.about = false;
        // The smallest window still fits the header and every panel.
        app.tab = 0;
        if let Some(shot) =
            ichos::vello::offscreen::render(MIN_SIZE, 2., iron_theme(), |ui| app.draw(ui, false))
        {
            if let Some(dir) = &out {
                shot.save_png(&dir.join("kit-smallest.png")).unwrap();
            }
        }
    }
}
