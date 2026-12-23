//! The browser down the left side: grooves to load into a pattern, or
//! ready-made songs to play, chosen with the tabs at the top.

use super::*;
use ichos::vello::{
    caption,
    paint::{alpha, mix},
    paint_surface,
    skin::SurfaceKind,
    Choice, Margin, Module, PillButton, Segmented, Selector,
};

const ROW: f32 = 38.;

/// One row of the list: its name and a line about it.
struct Row {
    name: String,
    meta: String,
}

/// What happened in the list this frame.
#[derive(Default)]
struct Picked {
    /// The row pressed, as an index into the rows given.
    pressed: Option<usize>,
    /// A cut-off name under the pointer, to show whole.
    hover_name: Option<String>,
}

impl IronRoom {
    pub(super) fn browser(&mut self, ui: &mut Ui<'_>, rect: Rect, live: bool) {
        let inner = Module::new("")
            .radius(18.)
            .margin(Margin {
                left: 14.,
                right: 14.,
                top: 14.,
                bottom: 12.,
            })
            .show(ui, rect)
            .body;
        let tabs = Rect::from_min_size(inner.min, Vec2::new(inner.width(), 32.));
        let mut page = usize::from(self.browse_songs);
        if Segmented::new(Choice::index(&mut page, &["GROOVES", "SONGS"]))
            .show(ui, tabs)
            .changed
        {
            self.browse_songs = page == 1;
        }
        let body = Rect::from_min_max(Pos2::new(inner.left(), tabs.bottom() + 12.), inner.max);
        if self.browse_songs {
            self.songs(ui, rect, body, live);
        } else {
            self.grooves(ui, rect, body, live);
        }
    }

    fn grooves(&mut self, ui: &mut Ui<'_>, panel: Rect, inner: Rect, live: bool) {
        let (left, width) = (inner.left(), inner.width());
        let mut y = inner.top();
        caption(
            ui,
            Pos2::new(left, y),
            Align2::LEFT_TOP,
            "2,375 ORIGINAL PATTERNS",
        );
        y += 20.;
        search(
            ui,
            Rect::from_min_size(Pos2::new(left, y), Vec2::new(width, 30.)),
            live,
            "groove-search",
            "Search grooves…",
            &mut self.query,
        );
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

        let rows: Vec<Row> = filtered
            .iter()
            .map(|&i| {
                let g = &self.content.library.grooves[i];
                Row {
                    name: g.name.clone(),
                    meta: format!("{} · {} · {} bars", g.family, g.signature, g.bars),
                }
            })
            .collect();
        let well = list_well(inner, y);
        let selected = self
            .groove
            .and_then(|g| filtered.iter().position(|&i| i == g));
        let picked = list(ui, well, &rows, selected, &mut self.groove_scroll);
        if let Some(i) = picked.pressed.map(|n| filtered[n]) {
            if ui.input().double_clicked && self.groove == Some(i) {
                self.load_groove(i);
            }
            self.groove = Some(i);
        }
        if let (Some(name), Some(pos)) = (picked.hover_name, ui.input().pointer) {
            tooltip(ui, panel, pos, &name);
        }

        let load = PillButton::new("LOAD INTO PATTERN")
            .size(Vec2::new(width, 32.))
            .tooltip("Replace the pattern's hits with the selected groove");
        let load = if self.groove.is_none() {
            load.accent(ui.theme().palette.text_dim)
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

    fn songs(&mut self, ui: &mut Ui<'_>, panel: Rect, inner: Rect, live: bool) {
        let (left, width) = (inner.left(), inner.width());
        let mut genres: Vec<&str> = Vec::new();
        for song in &self.content.songs {
            if !genres.contains(&song.genre.as_str()) {
                genres.push(&song.genre);
            }
        }
        let mut y = inner.top();
        caption(
            ui,
            Pos2::new(left, y),
            Align2::LEFT_TOP,
            &format!(
                "{} SONGS · {} GENRES",
                self.content.songs.len(),
                genres.len()
            ),
        );
        y += 20.;
        search(
            ui,
            Rect::from_min_size(Pos2::new(left, y), Vec2::new(width, 30.)),
            live,
            "song-search",
            "Search songs…",
            &mut self.song_query,
        );
        y += 30. + 8.;

        genres.insert(0, "All genres");
        let mut index = genres.iter().position(|g| *g == self.genre).unwrap_or(0);
        let genre = Rect::from_min_size(Pos2::new(left, y), Vec2::new(width, 58.));
        if Selector::new(Choice::index(&mut index, &genres))
            .caption("GENRE")
            .show(ui, genre)
            .changed
        {
            self.genre = genres[index].to_string();
            self.song_list_scroll = 0.;
        }
        y += 58. + 10.;

        let query = self.song_query.to_lowercase();
        let filtered: Vec<usize> = self
            .content
            .songs
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                (self.genre == "All genres" || s.genre == self.genre)
                    && (query.is_empty()
                        || format!("{} {} {}", s.name, s.genre, s.style)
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

        let rows: Vec<Row> = filtered
            .iter()
            .map(|&i| {
                let s = &self.content.songs[i];
                let seconds = self.content.song_seconds(s).round() as u32;
                Row {
                    name: s.name.clone(),
                    meta: format!(
                        "{} · {} BPM · {}:{:02}",
                        s.style,
                        s.bpm.round(),
                        seconds / 60,
                        seconds % 60
                    ),
                }
            })
            .collect();
        let well = list_well(inner, y);
        let selected = self
            .song_choice
            .and_then(|s| filtered.iter().position(|&i| i == s));
        let picked = list(ui, well, &rows, selected, &mut self.song_list_scroll);
        if let Some(i) = picked.pressed.map(|n| filtered[n]) {
            if ui.input().double_clicked && self.song_choice == Some(i) {
                self.play_song(i);
            }
            self.song_choice = Some(i);
        }
        if let (Some(name), Some(pos)) = (picked.hover_name, ui.input().pointer) {
            tooltip(ui, panel, pos, &name);
        }

        let play = PillButton::new("PLAY SONG")
            .size(Vec2::new(width, 32.))
            .tooltip("Load the selected song into the song arrangement and play it");
        let play = if self.song_choice.is_none() {
            play.accent(ui.theme().palette.text_dim)
        } else {
            play
        };
        if play.show(ui, Pos2::new(left, well.bottom() + 8.)).clicked {
            if let Some(i) = self.song_choice {
                self.play_song(i);
            }
        }
        caption(
            ui,
            Pos2::new(left, inner.bottom()),
            Align2::LEFT_BOTTOM,
            "DOUBLE-CLICK TO PLAY · KIT AND MIX KEPT",
        );
    }

    /// Loads a ready-made song over the patterns and the arrangement, shows
    /// the song page and plays it from the top.
    fn play_song(&mut self, index: usize) {
        let Some(song) = self.content.songs.get(index).cloned() else {
            return;
        };
        self.checkpoint();
        self.project.load_song(&song, &self.content);
        self.selected_hits.clear();
        self.changed();
        self.tab = 2;
        self.status = format!("Playing {} · {}", song.name, song.style);
        if let Some(audio) = &self.audio {
            // Stopping rewinds; play starts once the new schedule is in.
            audio.control.stop();
            self.play_when_scheduled = true;
        } else if !self.no_audio {
            self.prepare_sound();
            self.playing_after_prepare = true;
        }
    }
}

/// The search field: a live text box, or its look in an offscreen render.
fn search(ui: &mut Ui<'_>, rect: Rect, live: bool, id: &str, hint: &str, query: &mut String) {
    if live {
        ui.egui_in(id, rect, |ui| {
            ui.add(
                egui::TextEdit::singleline(query)
                    .hint_text(hint)
                    .margin(egui::vec2(10., 7.))
                    .desired_width(f32::INFINITY),
            );
        });
    } else {
        let dim = ui.theme().palette.text_dim;
        paint_surface(ui, rect, 6., SurfaceKind::Well);
        let shown = if query.is_empty() { hint } else { query };
        ui.text(
            Pos2::new(rect.left() + 10., rect.center().y),
            Align2::LEFT_CENTER,
            shown,
            &body(12.5, dim),
        );
    }
}

/// The list's well, from `top` down to just above the button and caption.
fn list_well(inner: Rect, top: f32) -> Rect {
    let bottom = inner.bottom() - 18. - 8. - 32. - 6.;
    Rect::from_min_max(
        Pos2::new(inner.left(), top),
        Pos2::new(inner.right(), bottom.max(top + 80.)),
    )
}

/// A scrolling list of rows in a well, moving a whole row at a time so no
/// row is ever cut off, with a scrollbar when it doesn't all fit.
fn list(
    ui: &mut Ui<'_>,
    well: Rect,
    rows: &[Row],
    selected: Option<usize>,
    scroll: &mut f32,
) -> Picked {
    let pal = ui.theme().palette.clone();
    paint_surface(ui, well, 10., SurfaceKind::Well);
    let list = well.shrink2(Vec2::new(5., 6.));
    let visible = list.height() / ROW;
    let max_scroll = (rows.len() as f32 - visible).max(0.);
    if ui.hovers(well) && ui.input().scroll != 0. {
        *scroll -= ui.input().scroll * 1.5;
    }
    *scroll = scroll.clamp(0., max_scroll);
    let first = scroll.round() as usize;
    let pointer = ui.input().pointer;
    let mut picked = Picked::default();
    for (n, row) in rows.iter().enumerate().skip(first) {
        let top = list.top() + (n - first) as f32 * ROW;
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
        let is_selected = selected == Some(n);
        let hovered = pointer.is_some_and(|p| shown.contains(p));
        ui.painter().clipped(list, |p| {
            if is_selected {
                p.rect_filled(r, 6., alpha(pal.accent, 0.16));
                p.rect_filled(
                    Rect::from_min_size(r.min + Vec2::new(0., 7.), Vec2::new(3., r.height() - 14.)),
                    1.5,
                    pal.accent,
                );
            } else if hovered {
                p.rect_filled(r, 6., alpha(pal.text, 0.05));
            }
        });
        // Rows half out of the well are drawn only while they fit.
        if r.top() >= list.top() - 2. && r.bottom() <= list.bottom() + 2. {
            let width = r.width() - 20.;
            let (_, cut) = text_elided(
                ui,
                r.left_top() + Vec2::new(12., 7.),
                Align2::LEFT_TOP,
                &row.name,
                &body(
                    12.5,
                    if is_selected {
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
                &row.meta,
                &body(
                    10.5,
                    if is_selected {
                        alpha(pal.accent, 0.9)
                    } else {
                        pal.text_dim
                    },
                ),
                width,
            );
            if cut && hovered {
                picked.hover_name = Some(row.name.clone());
            }
        }
        if ui.pressed_in(shown) {
            picked.pressed = Some(n);
        }
    }
    if max_scroll > 0. {
        let track = Rect::from_min_max(
            Pos2::new(list.right() - 3., list.top()),
            Pos2::new(list.right(), list.bottom()),
        );
        let h = (track.height() * visible / rows.len() as f32).max(24.);
        let t = *scroll / max_scroll;
        let thumb = Rect::from_min_size(
            Pos2::new(track.left(), track.top() + (track.height() - h) * t),
            Vec2::new(3., h),
        );
        ui.painter().rect_filled(thumb, 1.5, alpha(pal.text, 0.25));
    }
    picked
}
