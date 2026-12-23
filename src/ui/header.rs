//! The title row, the transport and the status line.

use super::*;
use ichos::vello::{
    caption,
    paint::mix,
    skin::{DisplayLook, Interaction},
    Choice, Icon, IconButton, Knob, Led, Margin, Meter, Module, NumberBox, PillButton,
    PresetAction, PresetBar, Segmented,
};

/// A row of buttons laid out from the right edge leftwards.
struct RightToLeft {
    x: f32,
    cy: f32,
}

impl RightToLeft {
    /// Shows a pill ending at the cursor; returns whether it was clicked.
    fn pill(&mut self, ui: &mut Ui<'_>, button: PillButton<'_>) -> bool {
        let size = button.measure(ui);
        self.x -= size.x;
        let clicked = button
            .show(ui, Pos2::new(self.x, self.cy - size.y / 2.))
            .clicked;
        self.x -= 8.;
        clicked
    }
    fn space(&mut self, w: f32) {
        self.x -= w;
    }
}

impl IronRoom {
    pub(super) fn header(&mut self, ui: &mut Ui<'_>, rect: Rect) {
        let cy = rect.center().y;
        // The logo badge, then the name: DAWN in sunrise gold, a small OF,
        // DRUMS in the copper accent.
        let mut x = rect.left() + 2.;
        if let Some(logo) = &self.logo {
            let badge = Rect::from_min_size(Pos2::new(x, cy - 23.), Vec2::new(46., 46.));
            ui.painter().image(logo, badge, 0., Color32::WHITE);
            if ui.pressed_in(badge) {
                self.about = true;
            }
            ui.tooltip(badge, "About Dawn of Drums");
            if ui.hovers(badge) {
                ui.set_cursor(ichos::vello::MouseCursor::Hand);
            }
            x = badge.right() + 10.;
        }
        let dawn = ui.text(
            Pos2::new(x, cy),
            Align2::LEFT_CENTER,
            "DAWN",
            &font(22.5, 800., Color32::from_rgb(0xFF, 0xC2, 0x4D)),
        );
        let dim = ui.theme().palette.text_dim;
        let of = ui.text(
            Pos2::new(dawn.right() + 6., cy + 1.),
            Align2::LEFT_CENTER,
            "OF",
            &font(12., 700., dim),
        );
        let t = ui.text(
            Pos2::new(of.right() + 6., cy),
            Align2::LEFT_CENTER,
            "DRUMS",
            &font(22.5, 800., ORANGE),
        );
        caption(
            ui,
            Pos2::new(t.right() + 12., cy + 1.),
            Align2::LEFT_CENTER,
            "ACOUSTIC DRUM STUDIO",
        );
        let mut row = RightToLeft {
            x: rect.right() - 4.,
            cy,
        };
        row.x -= 30.;
        if IconButton::new(Icon::Gear)
            .tooltip("Settings: audio and MIDI devices, MIDI notes, autosave")
            .ghost()
            .diameter(30.)
            .show(ui, Pos2::new(row.x, cy - 15.))
            .clicked
        {
            self.settings = true;
        }
        row.space(12.);
        if row.pill(
            ui,
            PillButton::new("EXPORT MIDI").tooltip("Save the pattern or song as a MIDI file"),
        ) {
            self.export(false);
        }
        if row.pill(
            ui,
            PillButton::new("EXPORT WAV").tooltip("Render the pattern or song to a WAV file"),
        ) {
            self.export(true);
        }
        row.space(6.);
        if row.pill(
            ui,
            PillButton::new("SAVE AS").tooltip("Save this session as a new Dawn of Drums project"),
        ) {
            self.save(true);
        }
        if row.pill(
            ui,
            PillButton::new("NEW")
                .tooltip("Start a new session with the factory kit and an empty pattern"),
        ) {
            self.checkpoint();
            self.project = Project::factory(&self.content);
            self.project.patterns[0].events.clear();
            self.project_path = None;
            self.sound_changed();
        }

        // The session bar goes in the space left between the tagline and
        // the buttons: 300 wide where it fits, narrower in a small window.
        let name = self
            .project_path
            .as_ref()
            .and_then(|p| p.file_stem())
            .map_or("Untitled session".to_string(), |s| {
                s.to_string_lossy().to_string()
            });
        let room_left = t.right() + 160.;
        let room_right = row.x - 16.;
        let left = (t.right() + 190.).min(room_right - 300.).max(room_left);
        let width = (room_right - left).min(300.);
        if width >= 160. {
            let bar = Rect::from_min_size(Pos2::new(left, cy - 17.), Vec2::new(width, 34.));
            match PresetBar::new(&name).arrows(false).show(ui, bar) {
                Some(PresetAction::Save) => self.save(false),
                Some(PresetAction::Load | PresetAction::Browse) => self.open(None),
                _ => {}
            }
        }
    }

    pub(super) fn transport(&mut self, ui: &mut Ui<'_>, rect: Rect) {
        let body = Module::new("")
            .radius(18.)
            .margin(Margin {
                left: 14.,
                right: 14.,
                top: 8.,
                bottom: 8.,
            })
            .show(ui, rect)
            .body;
        let cy = body.center().y;
        let mut x = body.left();
        let playing = self.playing();
        if IconButton::new(Icon::Stop)
            .tooltip("Stop")
            .diameter(34.)
            .show(ui, Pos2::new(x, cy - 17.))
            .clicked
            && playing
        {
            self.play_stop();
        }
        x += 34. + 10.;
        let mut play = playing;
        if IconButton::toggle(&mut play, Icon::Play)
            .tooltip("Play or stop")
            .diameter(42.)
            .accent(Accent::GREEN)
            .show(ui, Pos2::new(x, cy - 21.))
            .changed
        {
            self.play_stop();
        }
        x += 42. + 10.;
        let mut recording = self.recording();
        if IconButton::toggle(&mut recording, Icon::Record)
            .tooltip(
                "Record: hits played on the pads or a MIDI kit go into the pattern while it plays",
            )
            .diameter(34.)
            .accent(Accent::RED)
            .show(ui, Pos2::new(x, cy - 17.))
            .changed
        {
            if let Some(a) = &self.audio {
                a.control.shared.record.store(recording, Ordering::Relaxed);
            }
        }
        x += 34. + 10.;
        if IconButton::toggle(&mut self.project.looping, Icon::Loop)
            .tooltip("Loop: start again from the top at the end")
            .diameter(34.)
            .accent(ORANGE)
            .show(ui, Pos2::new(x, cy - 17.))
            .changed
        {
            self.changed();
        }
        x += 34. + 14.;
        self.position_display(
            ui,
            Rect::from_min_size(Pos2::new(x, cy - 21.), Vec2::new(150., 42.)),
            recording,
        );
        x += 150. + 14.;
        let mut bpm = self.project.bpm as f32;
        let bpm_box = Rect::from_min_size(Pos2::new(x, cy - 16.), Vec2::new(116., 32.));
        if NumberBox::value(&mut bpm, 30.0..=300.0)
            .label("BPM")
            .decimals(1)
            .speed(0.2)
            .show(ui, bpm_box)
            .changed
        {
            self.project.bpm = f64::from(bpm);
            self.changed();
        }
        ui.tooltip(
            bpm_box,
            "Tempo in beats per minute: drag up or down to change it",
        );
        x += 116. + 14.;
        let mut mode = usize::from(self.project.song_mode);
        if Segmented::new(Choice::index(&mut mode, &["PATTERN", "SONG"]))
            .tooltip("Play the pattern being edited, or the whole song")
            .show(
                ui,
                Rect::from_min_size(Pos2::new(x, cy - 15.), Vec2::new(200., 30.)),
            )
            .changed
        {
            self.project.song_mode = mode == 1;
            self.changed();
        }
        x += 200. + 18.;
        let cell =
            |x: f32| Rect::from_min_size(Pos2::new(x, body.top()), Vec2::new(64., body.height()));
        let mut swing = self.project.swing as f32;
        if Knob::value(&mut swing, 0.0..=0.65)
            .diameter(30.)
            .arc(true)
            .label("SWING")
            .tooltip("Swing: delays every second 16th note for a shuffled feel")
            .default_value(0.)
            .formatter(percent)
            .show_labelled(ui, cell(x))
            .changed
        {
            self.project.swing = f64::from(swing);
            self.changed();
        }
        x += 64. + 8.;
        let mut feel = self.project.humanize as f32;
        if Knob::value(&mut feel, 0.0..=30.0)
            .diameter(30.)
            .arc(true)
            .label("FEEL")
            .tooltip("Feel: moves each hit by up to this much at random, like a human drummer")
            .default_value(0.)
            .formatter(milliseconds)
            .show_labelled(ui, cell(x))
            .changed
        {
            self.project.humanize = f64::from(feel);
            self.changed();
        }

        let mut row = RightToLeft {
            x: body.right(),
            cy,
        };
        // An empty history greys its button out.
        let redo = PillButton::new("REDO").tooltip("Redo the last change you undid");
        let redo = if self.redo.is_empty() {
            redo.accent(ui.theme().palette.text_dim)
        } else {
            redo
        };
        if row.pill(ui, redo) {
            self.undo(true);
        }
        let undo = PillButton::new("UNDO").tooltip("Undo the last change");
        let undo = if self.undo.is_empty() {
            undo.accent(ui.theme().palette.text_dim)
        } else {
            undo
        };
        if row.pill(ui, undo) {
            self.undo(false);
        }
        if self.sound_dirty {
            row.space(6.);
            if row.pill(
                ui,
                PillButton::new("APPLY SOUND EDITS").accent(ORANGE).tooltip(
                    "Rebuild the kit with your EQ, dynamics, tuning, decay and room edits",
                ),
            ) {
                self.apply_sound();
            }
            let led = Led::new(1.).color(ORANGE);
            let size = led.size();
            led.show_at(ui, Pos2::new(row.x - size.x / 2., cy));
        }
    }

    /// Backlit `bar.step` readout of the playhead.
    fn position_display(&self, ui: &mut Ui<'_>, r: Rect, recording: bool) {
        let theme = ui.theme().clone();
        let tint = if recording {
            Accent::RED
        } else {
            theme.palette.accent
        };
        theme.skin.display(
            &mut ui.painter(),
            &DisplayLook {
                rect: r,
                radius: 8.,
                tint,
                lit: true,
                state: Interaction::idle(),
            },
            &theme.palette,
        );
        let pattern = self.project.pattern();
        let per_bar = (pattern.length() / f64::from(pattern.bars.max(1))).max(1.);
        let mut position = self.audio.as_ref().map_or(0., |a| {
            f64::from_bits(a.control.shared.position.load(Ordering::Relaxed))
        });
        if !self.project.song_mode {
            position %= pattern.length().max(1.);
        }
        let bar = (position / per_bar).floor() as u32 + 1;
        let step = (position % per_bar).floor() as u32 + 1;
        ui.text(
            r.center() + Vec2::new(0., -2.),
            Align2::CENTER_CENTER,
            &format!("{bar:03}.{step:02}"),
            &font(19., 560., mix(tint, Color32::WHITE, 0.35)),
        );
    }

    pub(super) fn footer(&mut self, ui: &mut Ui<'_>, rect: Rect) {
        let pal = ui.theme().palette.clone();
        let line = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 22.));
        let cy = line.center().y;
        let label = caption(
            ui,
            Pos2::new(rect.right(), cy),
            Align2::RIGHT_CENTER,
            "ICHOS · NATIVE RUST",
        );
        Meter::db(peak_db(self.master_peak), -60.).show(
            ui,
            Rect::from_min_size(Pos2::new(label.left() - 132., cy - 4.), Vec2::new(120., 8.)),
        );
        text_elided(
            ui,
            Pos2::new(rect.left(), cy),
            Align2::LEFT_CENTER,
            &self.status.clone(),
            &body(11., pal.text_dim),
            (label.left() - 150. - rect.left()).max(40.),
        );
        if let Some(job) = &self.job {
            let bar = Rect::from_min_size(
                Pos2::new(rect.left(), line.bottom() + 6.),
                Vec2::new(260., 10.),
            );
            let progress = job.progress.load(Ordering::Relaxed) as f32 / 1000.;
            let mut p = ui.painter();
            p.rect_filled(bar, 5., pal.well);
            p.rect_filled(
                Rect::from_min_size(
                    bar.min,
                    Vec2::new(bar.width() * progress.clamp(0., 1.), 10.),
                ),
                5.,
                ORANGE,
            );
            let cancel = job.cancel.clone();
            if PillButton::new("CANCEL EXPORT")
                .show(ui, Pos2::new(bar.right() + 12., bar.center().y - 13.))
                .clicked
            {
                cancel.store(true, Ordering::Release);
            }
        }
    }
}
