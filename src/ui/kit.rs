//! The kit page: the playable kit picture or pads, and the selected
//! articulation's layers and recordings.

use super::*;
use ichos::vello::{
    caption,
    paint::{alpha, mix},
    skin::{Interaction, PadKind, PadLook},
    Choice, Led, Module, PillButton, Segmented, Selector, Stroke,
};

/// Width of the articulation column beside the kit.
const ARTICULATION: f32 = 270.;

impl IronRoom {
    pub(super) fn kit(&mut self, ui: &mut Ui<'_>, page: Rect) {
        let pal = ui.theme().palette.clone();
        let room = Rect::from_min_max(
            page.min,
            Pos2::new(page.right() - ARTICULATION - 12., page.bottom()),
        );
        let parts = Module::new("THE LIVE ROOM").radius(20.).show(ui, room);

        // The view and kit choosers sit at the right of the title row.
        let band = parts.header;
        let mut view = self.kit_view;
        let seg = Rect::from_min_size(
            Pos2::new(band.right() - 176., band.center().y - 14.),
            Vec2::new(176., 28.),
        );
        if Segmented::new(Choice::index(&mut view, &["DRUM KIT", "PADS"]))
            .tooltip("Play the kit from its picture, or from a grid of pads")
            .show(ui, seg)
            .changed
        {
            self.kit_view = view;
        }
        let mut kit = self.kit_name;
        let chooser = Rect::from_min_size(
            Pos2::new(seg.left() - 12. - 190., band.center().y - 20.),
            Vec2::new(190., 40.),
        );
        if Selector::new(Choice::index(&mut kit, &KIT_NAMES))
            .caption("KIT")
            .tooltip("The drum kit, with a mix to suit it")
            .show(ui, chooser)
            .changed
            && kit != self.kit_name
        {
            self.checkpoint();
            self.kit_name = kit;
            self.project.kit(self.kit_name);
            self.sound_changed();
            if !self.no_audio {
                self.prepare_sound();
            }
        }

        let body = Rect::from_min_max(
            Pos2::new(parts.body.left(), parts.body.top() + 6.),
            parts.body.max,
        );
        if self.kit_view == 0 {
            self.kit_image(ui, body);
        } else {
            ui.text(
                body.min,
                Align2::LEFT_TOP,
                "Strike a pad — higher on the pad plays louder — or press the letter shown on \
                 it. Hold Shift for a softer hit.",
                &body_text(&pal),
            );
            self.pads(
                ui,
                Rect::from_min_max(Pos2::new(body.left(), body.top() + 26.), body.max),
            );
        }

        self.articulation(
            ui,
            Rect::from_min_max(Pos2::new(room.right() + 12., page.top()), page.max),
        );
    }

    /// Glow per lane: a recent hit, or its channel's meter.
    fn lit(&self) -> [f32; LANES] {
        let mut lit = [0.; LANES];
        for (i, l) in lit.iter_mut().enumerate() {
            let ch = self.content.channel_index(i);
            *l = self.flash[i].max((self.peaks[ch] * 0.7).min(0.6));
        }
        lit
    }

    /// The playable kit picture.
    fn kit_image(&mut self, ui: &mut Ui<'_>, rect: Rect) {
        if self.kit_photo.is_none() {
            self.kit_photo = Some(kit_view::load(&self.content.root));
        }
        let picture = match self.kit_photo.clone() {
            Some(Ok(picture)) => picture,
            Some(Err(error)) => {
                ui.text(
                    rect.min,
                    Align2::LEFT_TOP,
                    &format!("Couldn't load the kit picture ({error}). Showing the pads instead."),
                    &body(12.5, Accent::RED),
                );
                self.pads(
                    ui,
                    Rect::from_min_max(Pos2::new(rect.left(), rect.top() + 26.), rect.max),
                );
                return;
            }
            None => return,
        };
        let lit = self.lit();
        let lanes = &self.content.library.lanes;
        let midi = self.project.midi;
        let content = &self.content;
        let hit = kit_view::show(
            ui,
            &picture,
            rect,
            &lit,
            "Click to play  ·  rim, bell, cymbal edge and hi-hat pedal have their own sounds  ·  \
             Shift for softer",
            |i| {
                format!(
                    "{}   ·   key {}   ·   MIDI {}",
                    lanes[i].name,
                    lanes[i].key.to_uppercase(),
                    midi[i]
                )
            },
            |i| CHANNEL_COLORS[content.channel_index(i)],
        );
        if let Some((lane, velocity)) = hit {
            self.trigger(lane, velocity);
        }
    }

    fn pads(&mut self, ui: &mut Ui<'_>, rect: Rect) {
        let theme = ui.theme().clone();
        let pal = &theme.palette;
        let cols = 6;
        let rows = LANES.div_ceil(cols);
        let gap = 10.;
        let w = (rect.width() - gap * (cols - 1) as f32) / cols as f32;
        let h = ((rect.height() - gap * (rows - 1) as f32) / rows as f32).clamp(48., 86.);
        let shift = ui.input().shift;
        let press = ui.input().pressed;
        let down = ui.input().primary_down;
        let pointer = ui.input().pointer;
        let mut hit = None;
        for i in 0..LANES {
            let (c, r) = (i % cols, i / cols);
            let pr = Rect::from_min_size(
                rect.min + Vec2::new(c as f32 * (w + gap), r as f32 * (h + gap)),
                Vec2::new(w, h),
            );
            let hovered = pointer.is_some_and(|p| pr.contains(p));
            if let Some(pos) = press.filter(|p| pr.contains(*p)) {
                let v = (1. - (pos.y - pr.top()) / pr.height()).clamp(0.05, 1.);
                hit = Some((i, if shift { 55 } else { (36. + 91. * v) as u8 }));
            }
            let lane = &self.content.library.lanes[i];
            let ch = self.content.channel_index(i);
            let accent = CHANNEL_COLORS[ch];
            let held = hovered && down;
            let lit = self.flash[i]
                .max((self.peaks[ch] * 0.7).min(0.6))
                .max(if held { 1. } else { 0. });
            let state = Interaction {
                hovered,
                active: held,
                ..Interaction::idle()
            };
            {
                let mut p = ui.painter();
                theme.skin.pad(
                    &mut p,
                    &PadLook {
                        rect: pr,
                        radius: 10.,
                        on: lit > 0.03,
                        level: lit,
                        accent,
                        kind: PadKind::Pad,
                        state,
                    },
                    pal,
                );
                if self.selected_lane == i {
                    p.rect_stroke(pr.expand(2.5), 12., Stroke::new(1.5, alpha(accent, 0.85)));
                }
            }
            let bright = lit > 0.03;
            ui.text(
                pr.left_top() + Vec2::new(12., 11.),
                Align2::LEFT_TOP,
                &lane.name,
                &body(
                    12.5,
                    if bright {
                        mix(pal.text, Color32::WHITE, 0.6)
                    } else {
                        pal.text
                    },
                ),
            );
            let chip =
                Rect::from_min_size(pr.left_bottom() + Vec2::new(10., -28.), Vec2::new(22., 18.));
            {
                let mut p = ui.painter();
                p.rect_filled(chip, 4., Color32::from_black_alpha(70));
                p.rect_stroke(chip, 4., Stroke::new(1., alpha(accent, 0.5)));
            }
            ui.text(
                chip.center(),
                Align2::CENTER_CENTER,
                &lane.key.to_uppercase(),
                &font(11., 600., mix(accent, Color32::WHITE, 0.3)),
            );
            ui.text(
                pr.right_bottom() + Vec2::new(-12., -10.),
                Align2::RIGHT_BOTTOM,
                &format!("MIDI {}", self.project.midi[i]),
                &body(10., pal.text_dim),
            );
        }
        if let Some((lane, velocity)) = hit {
            self.trigger(lane, velocity);
        }
    }

    fn articulation(&mut self, ui: &mut Ui<'_>, rect: Rect) {
        let i = self.selected_lane;
        let lane = self.content.library.lanes[i].clone();
        let color = CHANNEL_COLORS[self.content.channel_index(i)];
        let pal = ui.theme().palette.clone();
        let inner = Module::new("ARTICULATION").radius(20.).show(ui, rect).body;
        let mut y = inner.top() + 8.;
        let (name, _) = text_elided(
            ui,
            Pos2::new(inner.left(), y),
            Align2::LEFT_TOP,
            &lane.name.to_uppercase(),
            &font(17., 700., color),
            inner.width(),
        );
        y = name.bottom() + 6.;
        caption(
            ui,
            Pos2::new(inner.left(), y),
            Align2::LEFT_TOP,
            &format!(
                "KEY {}  ·  MIDI NOTE {}",
                lane.key.to_uppercase(),
                self.project.midi[i]
            ),
        );
        y += 30.;
        let options: Vec<&str> = lane.variants.iter().map(|v| v.label.as_str()).collect();
        let mut variant = self.project.variants[i];
        let layers = Rect::from_min_size(Pos2::new(inner.left(), y), Vec2::new(inner.width(), 44.));
        if Selector::new(Choice::index(&mut variant, &options))
            .caption("LAYERS")
            .tooltip("Which set of recordings this articulation plays")
            .tint(color)
            .show(ui, layers)
            .changed
        {
            self.project.variants[i] = variant;
            self.changed();
        }
        y = layers.bottom() + 16.;
        if PillButton::new("IMPORT RECORDINGS…")
            .tooltip(
                "Play your own audio files for this articulation instead of the factory recordings",
            )
            .show(ui, Pos2::new(inner.left(), y))
            .clicked
        {
            self.import_samples();
        }
        y += 46.;
        if !self.project.custom[i].is_empty() {
            Led::new(1.)
                .color(TEAL)
                .show_at(ui, Pos2::new(inner.left() + 5., y + 8.));
            ui.text(
                Pos2::new(inner.left() + 16., y + 8.),
                Align2::LEFT_CENTER,
                &format!("{} custom recordings", self.project.custom[i].len()),
                &body(12.5, pal.text),
            );
            y += 26.;
            if PillButton::new("RESTORE FACTORY")
                .tooltip("Go back to the factory recordings for this articulation")
                .show(ui, Pos2::new(inner.left(), y))
                .clicked
            {
                self.checkpoint();
                self.project.custom[i].clear();
                self.sound_changed();
            }
        }
    }
}

/// Dimmed explanatory text.
fn body_text(pal: &Palette) -> TextStyle {
    body(12.5, pal.text_dim)
}
