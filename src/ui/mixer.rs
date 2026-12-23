//! The mixer along the bottom and the selected channel's processing.

use super::*;
use ichos::vello::{
    caption, format_hz, paint::alpha, Binding, Choice, CompressorCurve, Icon, IconButton, Knob,
    Led, LevelFader, Margin, Module, PillButton, Selector, ToggleChip,
};

const GAP: f32 = 6.;
const PLATE: f32 = 24.;
const METER_COLORS: [(f32, Color32); 3] =
    [(0.0, Accent::GREEN), (0.85, YELLOW), (1.0, Accent::RED)];
const MARKS: [f32; 4] = [0., -12., -24., -48.];

impl IronRoom {
    pub(super) fn mixer(&mut self, ui: &mut Ui<'_>, rect: Rect) {
        let strips = CHANNELS + 1;
        let width = ((rect.width() - GAP * CHANNELS as f32 - 4.) / strips as f32).clamp(92., 112.);
        let total = width * strips as f32 + GAP * CHANNELS as f32 + 4.;
        let max_scroll = (total - rect.width()).max(0.);
        if ui.hovers(rect) && ui.input().scroll != 0. {
            self.mixer_scroll -= ui.input().scroll * 40.;
        }
        self.mixer_scroll = self.mixer_scroll.clamp(0., max_scroll);
        let mut x = rect.left() - self.mixer_scroll;
        for i in 0..CHANNELS {
            let r = Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(width, rect.height()));
            if r.right() > rect.left() && r.left() < rect.right() {
                self.strip(ui, i, r);
            }
            x += width + GAP;
        }
        x += 4.;
        self.master_strip(
            ui,
            Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(width, rect.height())),
        );
    }

    /// Name plate under a strip; click to select the channel for Channel FX.
    fn name_plate(ui: &mut Ui<'_>, r: Rect, name: &str, color: Color32, selected: bool) -> bool {
        let theme = ui.theme().clone();
        let hovered = ui.hovers(r);
        let k = if selected {
            0.5
        } else if hovered {
            0.32
        } else {
            0.2
        };
        {
            let mut p = ui.painter();
            p.rect_filled(r, 5., alpha(color, k));
            p.rect_filled(
                Rect::from_min_size(r.min, Vec2::new(r.width(), 3.)),
                1.5,
                color,
            );
        }
        ui.text(
            r.center() + Vec2::new(0., 1.),
            Align2::CENTER_CENTER,
            name,
            &body(
                theme.typography.label_size * 1.15,
                if selected {
                    Color32::WHITE
                } else {
                    theme.palette.text
                },
            ),
        );
        ui.pressed_in(r)
    }

    /// The module of a strip, and its body.
    fn strip_body(ui: &mut Ui<'_>, rect: Rect) -> Rect {
        Module::new("")
            .radius(14.)
            .margin(Margin {
                left: 3.,
                right: 3.,
                top: 8.,
                bottom: 8.,
            })
            .show(ui, rect)
            .body
    }

    fn strip(&mut self, ui: &mut Ui<'_>, i: usize, rect: Rect) {
        let color = CHANNEL_COLORS[i];
        let selected = self.selected_channel == i;
        let name = self.content.library.channels[i].name.clone();
        let level = peak_db(self.peaks[i]);
        let (mut changed, mut sound) = (false, false);
        let body = Self::strip_body(ui, rect);
        let half = body.width() / 2.;
        let knob = |x: f32| Rect::from_min_size(Pos2::new(x, body.top()), Vec2::new(half, 52.));
        let s = &mut self.project.channels[i];
        sound |= Knob::value(&mut s.room, 0.0..=1.0)
            .diameter(26.)
            .label("ROOM")
            .tooltip("How much of this channel goes to the room's reverb")
            .accent(Accent::VIOLET)
            .formatter(percent)
            .show_labelled(ui, knob(body.left()))
            .changed;
        changed |= Knob::value(&mut s.pan, -1.0..=1.0)
            .diameter(26.)
            .bipolar()
            .arc(true)
            .label("PAN")
            .tooltip("Pan: where this channel sits between left and right")
            .accent(color)
            .default_value(0.)
            .formatter(pan_text)
            .show_labelled(ui, knob(body.left() + half))
            .changed;
        let chips = body.top() + 60.;
        let chip = Vec2::new(26., 22.);
        let x0 = body.center().x - (26. * 2. + 24. + 8.) / 2.;
        changed |= ToggleChip::new(&mut s.mute, "M")
            .tooltip("Mute this channel")
            .accent(ORANGE)
            .size(chip)
            .show(ui, Pos2::new(x0, chips))
            .changed;
        changed |= ToggleChip::new(&mut s.solo, "S")
            .tooltip("Solo: hear only the soloed channels")
            .accent(YELLOW)
            .size(chip)
            .show(ui, Pos2::new(x0 + 30., chips))
            .changed;
        sound |= IconButton::toggle(&mut s.polarity, Icon::Phase)
            .tooltip(
                "Flip this channel's polarity, to fix a thin sound between close and room mics",
            )
            .diameter(24.)
            .accent(TEAL)
            .show(ui, Pos2::new(x0 + 60., chips - 1.))
            .changed;
        let mut db = to_db(s.volume);
        let shown = if s.mute { -120. } else { level };
        let fader = Rect::from_min_max(
            Pos2::new(body.left(), chips + 30.),
            Pos2::new(body.right(), body.bottom() - PLATE - 8.),
        );
        if LevelFader::new(Binding::value(&mut db, -60.0..=3.5), -60.0..=3.5)
            .levels(shown, shown)
            .marks(&MARKS)
            .colors(METER_COLORS)
            .show(ui, fader)
            .changed
        {
            s.volume = from_db(db).min(1.5);
            changed = true;
        }
        ui.tooltip(fader, "Channel level, with its meter");
        let plate = Rect::from_min_size(
            Pos2::new(body.left() + 1., body.bottom() - PLATE),
            Vec2::new(body.width() - 2., PLATE),
        );
        ui.tooltip(
            plate,
            "Click to edit this channel's EQ, dynamics and tone in Channel FX",
        );
        if Self::name_plate(ui, plate, &name, color, selected) {
            self.selected_channel = i;
        }
        if sound {
            self.sound_changed();
        } else if changed {
            self.changed();
        }
    }

    /// The master strip, the same height as the channel strips.
    fn master_strip(&mut self, ui: &mut Ui<'_>, rect: Rect) {
        let level = peak_db(self.master_peak);
        let mut preset = self.mix_name;
        let mut changed = false;
        let body = Self::strip_body(ui, rect);
        let pick = Selector::new(Choice::index(&mut preset, &MIX_NAMES))
            .caption("MIX")
            .tooltip("A starting mix: levels, pans and processing for every channel")
            .show(
                ui,
                Rect::from_min_size(body.min, Vec2::new(body.width(), 40.)),
            )
            .changed;
        let half = body.width() / 2.;
        let knob =
            |x: f32| Rect::from_min_size(Pos2::new(x, body.top() + 46.), Vec2::new(half, 48.));
        changed |= Knob::value(&mut self.project.room, 0.0..=1.0)
            .diameter(24.)
            .label("ROOM")
            .tooltip("The room's reverb level in the mix")
            .accent(Accent::VIOLET)
            .formatter(percent)
            .show_labelled(ui, knob(body.left()))
            .changed;
        changed |= Knob::value(&mut self.project.parallel, 0.0..=1.0)
            .diameter(24.)
            .label("PARALLEL")
            .tooltip("Parallel compression: blends in a heavily squashed copy of the kit for punch")
            .accent(TEAL)
            .formatter(percent)
            .show_labelled(ui, knob(body.left() + half))
            .changed;
        let mut db = to_db(self.project.master);
        let fader = Rect::from_min_max(
            Pos2::new(body.left(), body.top() + 100.),
            Pos2::new(body.right(), body.bottom() - PLATE - 8.),
        );
        if LevelFader::new(Binding::value(&mut db, -60.0..=3.5), -60.0..=3.5)
            .levels(level, level)
            .marks(&MARKS)
            .colors(METER_COLORS)
            .show(ui, fader)
            .changed
        {
            self.project.master = from_db(db).min(1.5);
            changed = true;
        }
        ui.tooltip(fader, "Master level, with its meter");
        let plate = Rect::from_min_size(
            Pos2::new(body.left() + 1., body.bottom() - PLATE),
            Vec2::new(body.width() - 2., PLATE),
        );
        Self::name_plate(ui, plate, "MASTER", ORANGE, false);
        if pick {
            self.checkpoint();
            self.mix_name = preset;
            self.project.mix_preset(preset);
            self.sound_changed();
        } else if changed {
            self.changed();
        }
    }

    pub(super) fn channel_fx(&mut self, ui: &mut Ui<'_>, page: Rect) {
        let i = self.selected_channel;
        let color = CHANNEL_COLORS[i];
        let pal = ui.theme().palette.clone();
        let level = peak_db(self.peaks[i]);
        let before = self.project.channels[i];
        let before_decay = self.project.room_decay;
        let name = self.content.library.channels[i].name.to_uppercase();
        let dirty = self.sound_dirty;
        let parts = Module::new(format!("{name} · CHANNEL PROCESSING"))
            .radius(20.)
            .show(ui, page);
        caption(
            ui,
            Pos2::new(parts.header.right(), parts.header.center().y + 1.),
            Align2::RIGHT_CENTER,
            "CLICK A NAME IN THE MIXER TO SWITCH CHANNEL",
        );
        let inner = parts.body;
        ui.text(
            inner.min,
            Align2::LEFT_TOP,
            "Level, pan, mute and solo update live. EQ, dynamics, tuning, decay and room \
             settings take effect when you apply sound edits.",
            &body(12.5, pal.text_dim),
        );
        let top = inner.top() + 26.;
        let row_h = ((inner.bottom() - top - 10.) / 2.).min(150.);
        // Knob cells shrink with the page; the compressor curve is square.
        let curve = (row_h - 33. - 20.).clamp(60., 104.);
        let cell_w = ((inner.width() - 10. - 2. * 28. - curve - 10.) / 9.).clamp(56., 80.);
        let cell_h = row_h - 33. - 16.;
        // One size for every knob, as big as the rows allow, up to 42 pt.
        let d = (cell_h - 44.).clamp(26., 42.);
        let module = |ui: &mut Ui<'_>, title: &str, x: f32, y: f32, cells: f32, extra: f32| {
            let w = cells * cell_w + extra + 28.;
            Module::new(title).radius(16.).show(
                ui,
                Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, row_h)),
            )
        };
        let cell = |body: Rect, n: f32, extra: f32| {
            Rect::from_min_size(
                Pos2::new(body.left() + extra + n * cell_w, body.top()),
                Vec2::new(cell_w, cell_h),
            )
        };

        let s = &mut self.project.channels[i];
        let eq = module(ui, "EQ", inner.left(), top, 4., 0.);
        Knob::value(&mut s.hpf, 20.0..=2000.0)
            .diameter(d)
            .logarithmic()
            .arc(true)
            .label("HIGH-PASS")
            .tooltip("Cuts the lows below this frequency")
            .accent(color)
            .default_value(25.)
            .range_labels("20", "2k")
            .formatter(format_hz)
            .show_labelled(ui, cell(eq.body, 0., 0.));
        for (n, (value, label)) in [
            (&mut s.low, "LOW"),
            (&mut s.mid, "MID 1.5K"),
            (&mut s.high, "HIGH"),
        ]
        .into_iter()
        .enumerate()
        {
            Knob::value(value, -18.0..=18.0)
                .diameter(d)
                .bipolar()
                .arc(true)
                .label(label)
                .tooltip(match label {
                    "LOW" => "Low shelf: boost or cut the lows",
                    "HIGH" => "High shelf: boost or cut the highs",
                    _ => "Boost or cut around 1.5 kHz",
                })
                .accent(color)
                .default_value(0.)
                .range_labels("-18", "+18")
                .formatter(decibels)
                .show_labelled(ui, cell(eq.body, n as f32 + 1., 0.));
        }

        let dynamics = module(ui, "DYNAMICS", eq.rect.right() + 10., top, 5., curve + 10.);
        let dy = dynamics.body;
        CompressorCurve::values(&mut s.threshold, &mut s.ratio)
            .floor(-60.)
            .input_level(level)
            .accent(ORANGE)
            .show(
                ui,
                Rect::from_min_size(
                    Pos2::new(dy.left(), dy.center().y - curve / 2.),
                    Vec2::splat(curve),
                ),
            );
        let extra = curve + 10.;
        Knob::value(&mut s.threshold, -60.0..=0.0)
            .diameter(d)
            .arc(true)
            .label("THRESHOLD")
            .tooltip("The compressor works on hits louder than this")
            .default_value(-18.)
            .formatter(|v| format!("{v:.1} dB"))
            .show_labelled(ui, cell(dy, 0., extra));
        Knob::value(&mut s.ratio, 1.0..=20.0)
            .diameter(d)
            .arc(true)
            .logarithmic()
            .label("RATIO")
            .tooltip("How hard the compressor turns down what goes over the threshold")
            .default_value(1.)
            .formatter(|v| format!("{v:.1}:1"))
            .show_labelled(ui, cell(dy, 1., extra));
        Knob::value(&mut s.attack, 0.1..=100.0)
            .diameter(d)
            .arc(true)
            .logarithmic()
            .label("ATTACK")
            .tooltip(
                "How quickly the compressor reacts: slower lets more of each hit's crack through",
            )
            .default_value(10.)
            .formatter(milliseconds)
            .show_labelled(ui, cell(dy, 2., extra));
        Knob::value(&mut s.release, 10.0..=1000.0)
            .diameter(d)
            .arc(true)
            .logarithmic()
            .label("RELEASE")
            .tooltip("How quickly the compressor lets go after a hit")
            .default_value(100.)
            .formatter(milliseconds)
            .show_labelled(ui, cell(dy, 3., extra));
        Knob::value(&mut s.makeup, 0.0..=18.0)
            .diameter(d)
            .arc(true)
            .label("MAKEUP")
            .tooltip("Turns the channel back up after compression")
            .default_value(0.)
            .formatter(|v| format!("+{v:.1} dB"))
            .show_labelled(ui, cell(dy, 4., extra));

        let top = top + row_h + 10.;
        let tone = module(ui, "TONE", inner.left(), top, 3., 0.);
        IconButton::toggle(&mut s.polarity, Icon::Phase)
            .tooltip(
                "Flip this channel's polarity, to fix a thin sound between close and room mics",
            )
            .diameter(26.)
            .accent(TEAL)
            .show(
                ui,
                Pos2::new(tone.header.right() - 26., tone.header.center().y - 9.),
            );
        Knob::value(&mut s.tune, -12.0..=12.0)
            .diameter(d)
            .bipolar()
            .arc(true)
            .label("TUNING")
            .tooltip("Tune the drum up or down, in semitones")
            .accent(Accent::VIOLET)
            .default_value(0.)
            .range_labels("-12", "+12")
            .formatter(|v| format!("{v:+.1} st"))
            .show_labelled(ui, cell(tone.body, 0., 0.));
        Knob::value(&mut s.decay, 0.05..=1.0)
            .diameter(d)
            .arc(true)
            .label("DECAY")
            .tooltip("Shortens the drum's ring")
            .accent(Accent::VIOLET)
            .default_value(1.)
            .formatter(percent)
            .show_labelled(ui, cell(tone.body, 1., 0.));
        Knob::value(&mut s.room, 0.0..=1.0)
            .diameter(d)
            .arc(true)
            .label("ROOM SEND")
            .tooltip("How much of this channel goes to the room's reverb")
            .accent(Accent::VIOLET)
            .formatter(percent)
            .show_labelled(ui, cell(tone.body, 2., 0.));
        s.threshold = s.threshold.clamp(-60., 0.);
        s.ratio = s.ratio.clamp(1., 20.);

        let room = module(ui, "ROOM", tone.rect.right() + 10., top, 1., 190.);
        Knob::value(&mut self.project.room_decay, 0.1..=10.0)
            .diameter(d)
            .arc(true)
            .logarithmic()
            .label("DECAY")
            .tooltip("How long the room's reverb rings, for every channel")
            .accent(Accent::VIOLET)
            .formatter(|v| format!("{v:.1} s"))
            .show_labelled(ui, cell(room.body, 0., 0.));
        let x = room.body.left() + cell_w + 16.;
        let cy = room.body.center().y;
        let apply = PillButton::new("APPLY SOUND EDITS")
            .tooltip("Rebuild the kit with your EQ, dynamics, tuning, decay and room edits")
            .accent(ORANGE)
            .show(ui, Pos2::new(x, cy - 26.))
            .clicked;
        Led::new(if dirty { 1. } else { 0. })
            .color(ORANGE)
            .show_at(ui, Pos2::new(x + 6., cy + 18.));
        caption(
            ui,
            Pos2::new(x + 18., cy + 18.),
            Align2::LEFT_CENTER,
            if dirty { "EDITS PENDING" } else { "UP TO DATE" },
        );

        if before != self.project.channels[i] || before_decay != self.project.room_decay {
            self.sound_changed();
        }
        if apply {
            self.apply_sound();
        }
    }
}
