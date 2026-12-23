//! The song arrangement: clips of patterns, in order.

use super::*;
use ichos::vello::{
    caption, paint_surface, skin::SurfaceKind, Icon, IconButton, Module, NumberBox, PillButton,
};

const ROW: f32 = 48.;
const GAP: f32 = 7.;

impl IronRoom {
    pub(super) fn song(&mut self, ui: &mut Ui<'_>, page: Rect) {
        let pal = ui.theme().palette.clone();
        let inner = Module::new("SONG ARRANGEMENT")
            .radius(20.)
            .show(ui, page)
            .body;
        ui.text(
            inner.min,
            Align2::LEFT_TOP,
            "Add clips from the drum editor. Every clip refers to its source pattern.",
            &body(12.5, pal.text_dim),
        );
        let list = Rect::from_min_max(Pos2::new(inner.left(), inner.top() + 26.), inner.max);
        if self.project.song.is_empty() {
            caption(
                ui,
                Pos2::new(list.center().x, list.top() + 40.),
                Align2::CENTER_CENTER,
                "YOUR SONG STARTS WITH A PATTERN",
            );
            ui.text(
                Pos2::new(list.center().x, list.top() + 62.),
                Align2::CENTER_CENTER,
                "Open Drum editor and choose + SONG CLIP.",
                &body(12.5, pal.text_dim),
            );
            return;
        }
        // Scroll by whole rows, so every row shown is whole.
        let count = self.project.song.len();
        // Leave a line at the bottom for the "scroll for more" note.
        let fits = (((list.height() - 18. + GAP) / (ROW + GAP)).floor() as usize).max(1);
        let max_first = count.saturating_sub(fits) as f32;
        if ui.hovers(list) && ui.input().scroll != 0. {
            self.song_scroll -= ui.input().scroll;
        }
        self.song_scroll = self.song_scroll.clamp(0., max_first);
        let first = self.song_scroll.round() as usize;

        let mut action = None;
        for i in first..(first + fits).min(count) {
            let clip = self.project.song[i].clone();
            let name = self.project.patterns[clip.pattern].name.clone();
            let row = Rect::from_min_size(
                Pos2::new(list.left(), list.top() + (i - first) as f32 * (ROW + GAP)),
                Vec2::new(list.width(), ROW),
            );
            paint_surface(ui, row, 12., SurfaceKind::Well);
            let cy = row.center().y;
            ui.text(
                Pos2::new(row.left() + 14., cy),
                Align2::LEFT_CENTER,
                &format!("{:02}", i + 1),
                &font(16., 560., pal.accent),
            );
            let (label, cut) = text_elided(
                ui,
                Pos2::new(row.left() + 54., cy),
                Align2::LEFT_CENTER,
                &name,
                &body(13., pal.text),
                260.,
            );
            if cut && ui.hovers(label) {
                if let Some(pos) = ui.input().pointer {
                    tooltip(ui, page, pos, &name);
                }
            }
            let mut repeats = clip.repeats as f32;
            if NumberBox::value(&mut repeats, 1.0..=32.0)
                .label("REPEAT")
                .unit("×")
                .decimals(0)
                .speed(0.05)
                .show(
                    ui,
                    Rect::from_min_size(
                        Pos2::new(row.left() + 324., cy - 15.),
                        Vec2::new(120., 30.),
                    ),
                )
                .changed
            {
                let repeats = (repeats.round() as u32).clamp(1, 32);
                if repeats != clip.repeats {
                    self.checkpoint();
                    self.project.song[i].repeats = repeats;
                    self.changed();
                }
            }
            let mut x = row.right() - 14. - 26.;
            if IconButton::new(Icon::Close)
                .tooltip("Remove this clip from the song")
                .ghost()
                .diameter(26.)
                .accent(Accent::RED)
                .show(ui, Pos2::new(x, cy - 13.))
                .clicked
            {
                action = Some((i, 2));
            }
            x -= 32.;
            if i + 1 < count
                && IconButton::new(Icon::ChevronDown)
                    .tooltip("Move later in the song")
                    .ghost()
                    .diameter(26.)
                    .show(ui, Pos2::new(x, cy - 13.))
                    .clicked
            {
                action = Some((i, 1));
            }
            x -= 32.;
            if i > 0
                && IconButton::new(Icon::ChevronUp)
                    .tooltip("Move earlier in the song")
                    .ghost()
                    .diameter(26.)
                    .show(ui, Pos2::new(x, cy - 13.))
                    .clicked
            {
                action = Some((i, 0));
            }
            let edit =
                PillButton::new("EDIT").tooltip("Edit this clip's pattern in the drum editor");
            let w = edit.measure(ui).x;
            if edit.show(ui, Pos2::new(x - 10. - w, cy - 15.)).clicked {
                self.project.selected = clip.pattern;
                self.tab = 1;
                self.selected_hits.clear();
                self.changed();
            }
        }
        if count > fits {
            caption(
                ui,
                Pos2::new(list.right(), list.bottom()),
                Align2::RIGHT_BOTTOM,
                &format!(
                    "CLIPS {}–{} OF {count} · SCROLL FOR MORE",
                    first + 1,
                    (first + fits).min(count)
                ),
            );
        }
        if let Some((i, a)) = action {
            self.checkpoint();
            match a {
                0 => self.project.song.swap(i, i - 1),
                1 => self.project.song.swap(i, i + 1),
                _ => {
                    self.project.song.remove(i);
                }
            }
            self.changed();
        }
    }
}
