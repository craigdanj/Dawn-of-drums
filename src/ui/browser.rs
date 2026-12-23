//! The groove browser down the left side.

use super::*;
use ichos::vello::{
    caption,
    paint::{alpha, mix},
    paint_surface,
    skin::SurfaceKind,
    Choice, Margin, Module, PillButton, Selector,
};

const ROW: f32 = 38.;

impl IronRoom {
    pub(super) fn browser(&mut self, ui: &mut Ui<'_>, rect: Rect, live: bool) {
        let pal = ui.theme().palette.clone();
        let inner = Module::new("GROOVES")
            .radius(18.)
            .margin(Margin {
                left: 14.,
                right: 14.,
                top: 10.,
                bottom: 12.,
            })
            .show(ui, rect)
            .body;
        let (left, width) = (inner.left(), inner.width());
        let mut y = inner.top() + 2.;
        caption(
            ui,
            Pos2::new(left, y),
            Align2::LEFT_TOP,
            "2,375 ORIGINAL PATTERNS",
        );
        y += 20.;
        let search = Rect::from_min_size(Pos2::new(left, y), Vec2::new(width, 30.));
        if live {
            let query = &mut self.query;
            ui.egui_in("groove-search", search, |ui| {
                ui.add(
                    egui::TextEdit::singleline(query)
                        .hint_text("Search grooves…")
                        .margin(egui::vec2(10., 7.))
                        .desired_width(f32::INFINITY),
                );
            });
        } else {
            paint_surface(ui, search, 6., SurfaceKind::Well);
            ui.text(
                Pos2::new(left + 10., search.center().y),
                Align2::LEFT_CENTER,
                "Search grooves…",
                &body(12.5, pal.text_dim),
            );
        }
        y += 30. + 8.;

        let mut families: Vec<&str> = self
            .content
            .library
            .grooves
            .iter()
            .map(|g| g.family.as_str())
            .collect();
        families.sort();
        families.dedup();
        families.insert(0, "All styles");
        let mut index = families.iter().position(|f| *f == self.family).unwrap_or(0);
        let style = Rect::from_min_size(Pos2::new(left, y), Vec2::new(width, 58.));
        if Selector::new(Choice::index(&mut index, &families))
            .caption("STYLE")
            .show(ui, style)
            .changed
        {
            self.family = families[index].to_string();
            self.groove_scroll = 0.;
        }
        y += 58. + 10.;

        let query = self.query.to_lowercase();
        let filtered: Vec<usize> = self
            .content
            .library
            .grooves
            .iter()
            .enumerate()
            .filter(|(_, g)| {
                (self.family == "All styles" || g.family == self.family)
                    && (query.is_empty()
                        || format!("{} {} {} {}", g.name, g.family, g.feel, g.signature)
                            .to_lowercase()
                            .contains(&query))
            })
            .map(|(i, _)| i)
            .collect();
        caption(
            ui,
            Pos2::new(left, y),
            Align2::LEFT_TOP,
            &format!("{} RESULTS", filtered.len()),
        );
        y += 20.;

        let bottom = inner.bottom() - 18. - 8. - 32. - 6.;
        let well = Rect::from_min_max(
            Pos2::new(left, y),
            Pos2::new(inner.right(), bottom.max(y + 80.)),
        );
        paint_surface(ui, well, 10., SurfaceKind::Well);
        let list = well.shrink2(Vec2::new(5., 6.));
        let visible = list.height() / ROW;
        let max_scroll = (filtered.len() as f32 - visible).max(0.);
        if ui.hovers(well) && ui.input().scroll != 0. {
            self.groove_scroll -= ui.input().scroll * 1.5;
        }
        self.groove_scroll = self.groove_scroll.clamp(0., max_scroll);
        // The list moves a whole row at a time, so no row is ever cut off.
        let first = self.groove_scroll.round() as usize;
        let offset = 0.;
        let pointer = ui.input().pointer;
        let mut hover_name = None;
        let mut clicked = None;
        for (n, &i) in filtered.iter().skip(first).enumerate() {
            let top = list.top() + n as f32 * ROW - offset;
            if top > list.bottom() {
                break;
            }
            let r = Rect::from_min_size(
                Pos2::new(list.left(), top),
                Vec2::new(list.width() - 6., ROW - 2.),
            );
            let shown = r.intersect(list);
            if !shown.is_positive() {
                continue;
            }
            let selected = self.groove == Some(i);
            let hovered = pointer.is_some_and(|p| shown.contains(p));
            {
                let mut p = ui.painter();
                p.clipped(list, |p| {
                    if selected {
                        p.rect_filled(r, 6., alpha(pal.accent, 0.16));
                        p.rect_filled(
                            Rect::from_min_size(
                                r.min + Vec2::new(0., 7.),
                                Vec2::new(3., r.height() - 14.),
                            ),
                            1.5,
                            pal.accent,
                        );
                    } else if hovered {
                        p.rect_filled(r, 6., alpha(pal.text, 0.05));
                    }
                });
            }
            // Rows half out of the well are drawn only while they fit.
            if r.top() >= list.top() - 2. && r.bottom() <= list.bottom() + 2. {
                let g = &self.content.library.grooves[i];
                let (name, meta) = (
                    g.name.clone(),
                    format!("{} · {} · {} bars", g.family, g.signature, g.bars),
                );
                let width = r.width() - 20.;
                let (_, cut) = text_elided(
                    ui,
                    r.left_top() + Vec2::new(12., 7.),
                    Align2::LEFT_TOP,
                    &name,
                    &body(
                        12.5,
                        if selected {
                            mix(pal.text, Color32::WHITE, 0.4)
                        } else {
                            pal.text
                        },
                    ),
                    width,
                );
                text_elided(
                    ui,
                    r.left_bottom() + Vec2::new(12., -5.),
                    Align2::LEFT_BOTTOM,
                    &meta,
                    &body(
                        10.5,
                        if selected {
                            alpha(pal.accent, 0.9)
                        } else {
                            pal.text_dim
                        },
                    ),
                    width,
                );
                if cut && hovered {
                    hover_name = Some(name);
                }
            }
            if ui.pressed_in(shown) {
                clicked = Some(i);
            }
        }
        // A scrollbar along the right of the well.
        if max_scroll > 0. {
            let track = Rect::from_min_max(
                Pos2::new(list.right() - 3., list.top()),
                Pos2::new(list.right(), list.bottom()),
            );
            let h = (track.height() * visible / filtered.len() as f32).max(24.);
            let t = self.groove_scroll / max_scroll;
            let thumb = Rect::from_min_size(
                Pos2::new(track.left(), track.top() + (track.height() - h) * t),
                Vec2::new(3., h),
            );
            ui.painter().rect_filled(thumb, 1.5, alpha(pal.text, 0.25));
        }
        if let Some(i) = clicked {
            if ui.input().double_clicked && self.groove == Some(i) {
                self.load_groove(i);
            }
            self.groove = Some(i);
        }
        if let (Some(name), Some(pos)) = (hover_name, pointer) {
            tooltip(ui, rect, pos, &name);
        }

        let load = PillButton::new("LOAD INTO PATTERN")
            .size(Vec2::new(width, 32.))
            .tooltip("Replace the pattern's hits with the selected groove");
        let load = if self.groove.is_none() {
            load.accent(pal.text_dim)
        } else {
            load
        };
        if load.show(ui, Pos2::new(left, well.bottom() + 8.)).clicked {
            if let Some(i) = self.groove {
                self.load_groove(i);
            }
        }
        caption(
            ui,
            Pos2::new(left, inner.bottom()),
            Align2::LEFT_BOTTOM,
            "DOUBLE-CLICK TO LOAD · METERS KEPT",
        );
    }
}
