//! The drum editor: pattern tools, the lanes × steps grid and the edit bar.

use super::*;
use ichos::vello::{
    caption,
    paint::{alpha, mix, shade},
    paint_surface,
    skin::SurfaceKind,
    Choice, Id, Knob, Margin, Module, NumberBox, PillButton, Segmented, Selector, Stroke,
};

const TOOLS: f32 = 84.;
const EDIT: f32 = 62.;
/// Width of the lane names left of the grid, and height of the bar numbers.
const LEFT: f32 = 140.;
const TOP: f32 = 26.;

impl IronRoom {
    pub(super) fn editor(&mut self, ui: &mut Ui<'_>, page: Rect, live: bool) {
        let tools = Rect::from_min_size(page.min, Vec2::new(page.width(), TOOLS));
        let edit = Rect::from_min_max(Pos2::new(page.left(), page.bottom() - EDIT), page.max);
        let grid = Rect::from_min_max(
            Pos2::new(page.left(), tools.bottom() + 8.),
            Pos2::new(page.right(), edit.top() - 8.),
        );
        self.editor_tools(ui, tools, live);
        self.grid(ui, grid);
        self.edit_bar(ui, edit);
    }

    fn editor_tools(&mut self, ui: &mut Ui<'_>, rect: Rect, live: bool) {
        let inner = Module::new("")
            .radius(18.)
            .margin(Margin {
                left: 14.,
                right: 14.,
                top: 10.,
                bottom: 10.,
            })
            .show(ui, rect)
            .body;
        let names: Vec<String> = self
            .project
            .patterns
            .iter()
            .map(|p| p.name.clone())
            .collect();
        let options: Vec<&str> = names.iter().map(String::as_str).collect();
        let mut selected = self.project.selected;
        let mut x = inner.left();
        if Selector::new(Choice::index(&mut selected, &options))
            .caption("PATTERN")
            .tooltip("The pattern to edit")
            .show(
                ui,
                Rect::from_min_size(Pos2::new(x, inner.top()), Vec2::new(210., inner.height())),
            )
            .changed
        {
            self.project.selected = selected;
            self.selected_hits.clear();
            self.changed();
        }
        x += 210. + 10.;
        let signature = self.project.pattern().signature.clone();
        let mut meter = SIGNATURES.iter().position(|s| *s == signature).unwrap_or(0);
        if Selector::new(Choice::index(&mut meter, &SIGNATURES))
            .caption("METER")
            .tooltip("The pattern's time signature. Hits past the new end are removed")
            .show(
                ui,
                Rect::from_min_size(Pos2::new(x, inner.top()), Vec2::new(110., inner.height())),
            )
            .changed
        {
            self.checkpoint();
            self.project.pattern_mut().signature = SIGNATURES[meter].into();
            let length = self.project.pattern().length();
            self.project
                .pattern_mut()
                .events
                .retain(|h| h.step < length);
            self.selected_hits.clear();
            self.changed();
        }
        x += 110. + 14.;

        // Name and bars over the pattern buttons.
        let top_row = inner.top() + 15.;
        let name_field = Rect::from_min_size(Pos2::new(x, inner.top()), Vec2::new(160., 30.));
        if live {
            let mut name = self.project.pattern().name.clone();
            let changed = ui.egui_in("pattern-name", name_field, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut name)
                        .margin(egui::vec2(8., 7.))
                        .desired_width(f32::INFINITY),
                )
                .changed()
            });
            if changed {
                self.project.pattern_mut().name = name;
                self.changed();
            }
        } else {
            paint_surface(ui, name_field, 6., SurfaceKind::Well);
            let name = self.project.pattern().name.clone();
            let color = ui.theme().palette.text;
            ui.text(
                Pos2::new(name_field.left() + 8., top_row),
                Align2::LEFT_CENTER,
                &name,
                &body(12.5, color),
            );
        }
        let old = self.project.pattern().bars;
        let mut bars = old as f32;
        let bars_box = Rect::from_min_size(
            Pos2::new(name_field.right() + 8., inner.top()),
            Vec2::new(96., 30.),
        );
        ui.tooltip(
            bars_box,
            "The pattern's length in bars. Shortening it removes the hits past the end",
        );
        if NumberBox::value(&mut bars, 1.0..=16.0)
            .label("BARS")
            .decimals(0)
            .speed(0.05)
            .show(ui, bars_box)
            .changed
        {
            let bars = (bars.round() as u32).clamp(1, 16);
            if bars != old {
                self.project.pattern_mut().bars = bars;
                let length = self.project.pattern().length();
                self.project
                    .pattern_mut()
                    .events
                    .retain(|h| h.step < length);
                self.selected_hits.clear();
                self.changed();
            }
        }
        let mut bx = x;
        let by = inner.bottom() - 28.;
        let mut pill = |ui: &mut Ui<'_>, text: &str, tip: &str| {
            let w = PillButton::new(text).measure(ui).x - 6.;
            let clicked = PillButton::new(text)
                .tooltip(tip)
                .size(Vec2::new(w, 28.))
                .show(ui, Pos2::new(bx, by))
                .clicked;
            bx += w + 6.;
            clicked
        };
        if pill(ui, "+ PATTERN", "Add an empty two-bar pattern")
            && self.project.patterns.len() < 128
        {
            self.checkpoint();
            self.project.patterns.push(Pattern {
                name: format!("Pattern {}", self.project.patterns.len() + 1),
                bars: 2,
                signature: "4/4".into(),
                events: vec![],
            });
            self.project.selected = self.project.patterns.len() - 1;
            self.selected_hits.clear();
            self.changed();
        }
        if pill(ui, "DUPLICATE", "Add a copy of this pattern") && self.project.patterns.len() < 128
        {
            self.checkpoint();
            let mut p = self.project.pattern().clone();
            p.name.push_str(" copy");
            self.project.patterns.push(p);
            self.project.selected = self.project.patterns.len() - 1;
            self.changed();
        }
        if pill(ui, "+ SONG CLIP", "Add this pattern to the end of the song")
            && self.project.song.len() < 128
        {
            self.checkpoint();
            self.project.song.push(Clip {
                pattern: self.project.selected,
                repeats: 1,
            });
            self.changed();
        }

        // Tool and snap, stacked at the right.
        let w = 216.;
        let right = inner.right() - w;
        Segmented::new(Choice::index(&mut self.tool, &["DRAW", "SELECT", "ERASE"]))
            .tooltip("Draw adds hits, Select picks hits to edit, Erase removes them")
            .show(
                ui,
                Rect::from_min_size(Pos2::new(right, inner.top()), Vec2::new(w, 28.)),
            );
        let mut snap = SNAPS
            .iter()
            .position(|s| (*s - self.snap).abs() < 1e-9)
            .unwrap_or(0);
        if Segmented::new(Choice::index(&mut snap, &["1/16", "1/32", "1/16T"]))
            .tooltip("The grid that drawn hits and Quantize snap to")
            .accent(TEAL)
            .show(
                ui,
                Rect::from_min_size(Pos2::new(right, inner.bottom() - 28.), Vec2::new(w, 28.)),
            )
            .changed
        {
            self.snap = SNAPS[snap];
        }
    }

    /// The drum grid: lanes × steps, drawn on a recessed screen.
    fn grid(&mut self, ui: &mut Ui<'_>, area: Rect) {
        let pal = ui.theme().palette.clone();
        let length = self.project.pattern().length();
        let per_bar = (length / f64::from(self.project.pattern().bars.max(1))).max(1.) as usize;
        let steps = length as f32;
        // Rows share the height; columns fill the width down to 26 pt, then scroll.
        let row = ((area.height() - TOP - 10.) / LANES as f32).clamp(18., 23.);
        let col = ((area.width() - LEFT - 10.) / steps.max(1.)).max(26.);
        let content = Vec2::new(LEFT + steps * col + 10., TOP + LANES as f32 * row + 10.);
        let max_scroll = (content - area.size()).max(Vec2::ZERO);
        if ui.hovers(area) && ui.input().scroll != 0. {
            let delta = ui.input().scroll * 40.;
            // Shift (or a grid that only overflows sideways) scrolls across.
            if ui.input().shift || max_scroll.y <= 0. {
                self.grid_scroll.x -= delta;
            } else {
                self.grid_scroll.y -= delta;
            }
        }
        self.grid_scroll = self.grid_scroll.clamp(Vec2::ZERO, max_scroll);
        let scroll = self.grid_scroll;

        paint_surface(ui, area, 12., SurfaceKind::Screen);
        let lanes_clip = Rect::from_min_max(
            Pos2::new(area.left(), area.top() + TOP),
            Pos2::new(area.right(), area.bottom() - 6.),
        );
        let steps_clip = Rect::from_min_max(
            Pos2::new(area.left() + LEFT, area.top() + 4.),
            Pos2::new(area.right() - 4., area.bottom() - 6.),
        );
        let grid_left = area.left() + LEFT - scroll.x;
        let grid_top = area.top() + TOP - scroll.y;
        let grid_right = grid_left + steps * col;
        let lane_y = |i: usize| grid_top + i as f32 * row;
        let step_x = |s: f64| grid_left + s as f32 * col;

        let position = self.audio.as_ref().map_or(0., |a| {
            f64::from_bits(a.control.shared.position.load(Ordering::Relaxed)) % length
        });
        let playing = self.playing();

        // Lane names, fixed at the left.
        {
            let mut p = ui.painter();
            p.rect_filled(
                Rect::from_min_max(
                    Pos2::new(area.left() + 4., area.top() + TOP),
                    Pos2::new(area.left() + LEFT - 2., area.bottom() - 6.),
                ),
                6.,
                Color32::from_black_alpha(40),
            );
            p.clipped(lanes_clip, |p| {
                for i in 0..LANES {
                    let y = lane_y(i);
                    if i % 2 == 0 {
                        p.rect_filled(
                            Rect::from_min_max(
                                Pos2::new(area.left() + LEFT, y),
                                Pos2::new(grid_right.min(area.right() - 4.), y + row),
                            ),
                            0.,
                            alpha(pal.text, 0.025),
                        );
                    }
                    let color = CHANNEL_COLORS[self.content.channel_index(i)];
                    let selected = i == self.selected_lane;
                    p.circle_filled(
                        Pos2::new(area.left() + 16., y + row / 2.),
                        3.,
                        if selected { color } else { alpha(color, 0.55) },
                    );
                    p.text(
                        Pos2::new(area.left() + 26., y + row / 2.),
                        Align2::LEFT_CENTER,
                        &self.content.library.lanes[i].name,
                        &body(
                            11.,
                            if selected {
                                mix(color, Color32::WHITE, 0.25)
                            } else {
                                pal.text_dim
                            },
                        ),
                    );
                }
            });
        }

        // Beat lines, numbers, hits and the playhead.
        let snap = self.snap;
        let hit_rect = |h: &Hit, lane: usize| {
            Rect::from_min_size(
                Pos2::new(step_x(h.step) + 1.5, lane_y(lane) + 3.5),
                Vec2::new((col * snap as f32 - 3.).max(7.), row - 7.),
            )
        };
        {
            let content = &self.content;
            let events = &self.project.pattern().events;
            let selected_hits = &self.selected_hits;
            let marquee = self.marquee.zip(ui.input().pointer);
            let mut p = ui.painter();
            p.clipped(steps_clip, |p| {
                for s in 0..=length as usize {
                    let x = step_x(s as f64);
                    if x < steps_clip.left() - 40. || x > steps_clip.right() + 1. {
                        continue;
                    }
                    let bar = s % per_bar == 0;
                    let beat = s % 4 == 0;
                    p.line_segment(
                        [
                            Pos2::new(x, (area.top() + TOP).max(grid_top)),
                            Pos2::new(x, (lane_y(LANES)).min(area.bottom() - 6.)),
                        ],
                        Stroke::new(
                            if bar { 1.2 } else { 1. },
                            if bar {
                                alpha(pal.accent, 0.35)
                            } else if beat {
                                alpha(pal.text, 0.12)
                            } else {
                                alpha(pal.text, 0.045)
                            },
                        ),
                    );
                    if beat && s < length as usize {
                        p.text(
                            Pos2::new(x + 4., area.top() + 14.),
                            Align2::LEFT_CENTER,
                            &if bar {
                                format!("{}", s / per_bar + 1)
                            } else {
                                format!("{}.{}", s / per_bar + 1, (s % per_bar) / 4 + 1)
                            },
                            &font(
                                if bar { 11. } else { 9.5 },
                                560.,
                                if bar {
                                    alpha(pal.accent, 0.9)
                                } else {
                                    pal.text_dim
                                },
                            ),
                        );
                    }
                }
            });
            let hits_clip = steps_clip.intersect(lanes_clip);
            p.clipped(hits_clip, |p| {
                for (i, h) in events.iter().enumerate() {
                    let lane = content.lane_index(&h.lane).unwrap();
                    let r = hit_rect(h, lane);
                    if !r.intersects(hits_clip) {
                        continue;
                    }
                    let color = CHANNEL_COLORS[content.channel_index(lane)];
                    let v = f32::from(h.velocity) / 127.;
                    let selected = selected_hits.contains(&i);
                    let fill = if selected {
                        mix(TEAL, Color32::WHITE, 0.25)
                    } else {
                        mix(shade(color, -0.6), color, 0.35 + 0.65 * v)
                    };
                    let fill = alpha(fill, 0.45 + 0.55 * h.prob.clamp(0., 1.));
                    p.rect_filled(r.expand(1.5), 4., alpha(fill, 0.18 * v));
                    p.rect_filled(r, 3., fill);
                    p.line_segment(
                        [
                            r.left_top() + Vec2::new(2., 1.),
                            r.right_top() + Vec2::new(-2., 1.),
                        ],
                        Stroke::new(1., alpha(Color32::WHITE, 0.25)),
                    );
                    if selected {
                        p.rect_stroke(r.expand(0.5), 3., Stroke::new(1., Color32::WHITE));
                    }
                }
                if let Some((start, now)) = marquee {
                    let r = Rect::from_two_pos(start, now);
                    p.rect_filled(r, 2., alpha(TEAL, 0.08));
                    p.rect_stroke(r, 2., Stroke::new(1., TEAL));
                }
            });
            if playing {
                let x = step_x(position);
                if steps_clip.x_range().contains(x) {
                    p.glow_line(
                        Pos2::new(x, area.top() + 4.),
                        Pos2::new(x, area.bottom() - 6.),
                        1.5,
                        TEAL,
                        6.,
                    );
                }
            }
        }

        // Scrollbars, where the grid doesn't fit.
        {
            let mut p = ui.painter();
            if max_scroll.x > 0. {
                let track = Rect::from_min_max(
                    Pos2::new(steps_clip.left(), area.bottom() - 5.),
                    Pos2::new(steps_clip.right(), area.bottom() - 2.),
                );
                let w = (track.width() * area.width() / content.x).max(30.);
                let t = scroll.x / max_scroll.x;
                p.rect_filled(
                    Rect::from_min_size(
                        Pos2::new(track.left() + (track.width() - w) * t, track.top()),
                        Vec2::new(w, 3.),
                    ),
                    1.5,
                    alpha(pal.text, 0.3),
                );
            }
            if max_scroll.y > 0. {
                let track = Rect::from_min_max(
                    Pos2::new(area.right() - 5., lanes_clip.top()),
                    Pos2::new(area.right() - 2., lanes_clip.bottom()),
                );
                let h = (track.height() * area.height() / content.y).max(30.);
                let t = scroll.y / max_scroll.y;
                p.rect_filled(
                    Rect::from_min_size(
                        Pos2::new(track.left(), track.top() + (track.height() - h) * t),
                        Vec2::new(3., h),
                    ),
                    1.5,
                    alpha(pal.text, 0.3),
                );
            }
        }

        // The mouse.
        let locate = |p: Pos2| -> Option<(usize, f64)> {
            let x = p.x - grid_left;
            let y = p.y - grid_top;
            if p.x < area.left() + LEFT || x < 0. || y < 0. || y >= row * LANES as f32 {
                return None;
            }
            Some((
                (y / row) as usize,
                (f64::from(x / col) / snap).round() * snap,
            ))
        };
        let content = self.content.clone();
        let under = |project: &Project, p: Pos2| -> Option<usize> {
            if !steps_clip.contains(p) || !lanes_clip.contains(p) {
                return None;
            }
            let mut found = None;
            for (i, h) in project.pattern().events.iter().enumerate() {
                let lane = content.lane_index(&h.lane).unwrap();
                if hit_rect(h, lane).contains(p) {
                    found = Some(i);
                }
            }
            found
        };
        let inside = Rect::from_min_max(
            Pos2::new(area.left(), area.top() + TOP),
            Pos2::new(area.right(), area.bottom() - 6.),
        );
        let drag = ui.drag_area(Id::new("drum-grid"), |p| inside.contains(p));
        if drag.started {
            self.grid_moved = false;
        }
        if let (true, false, Some(origin), Some(pos)) =
            (drag.dragging, self.grid_moved, drag.origin, drag.pos)
        {
            if (pos - origin).length() > 3. && !drag.stopped {
                self.grid_moved = true;
                // The drag begins where the button went down.
                if let Some((lane, step)) = locate(origin) {
                    if let Some(hit) = under(&self.project, origin) {
                        if !self.selected_hits.contains(&hit) {
                            self.selected_hits = vec![hit];
                        }
                        self.checkpoint();
                        let originals = self
                            .selected_hits
                            .iter()
                            .map(|i| {
                                (
                                    *i,
                                    self.project.pattern().events[*i].step,
                                    self.project.pattern().events[*i].lane.clone(),
                                )
                            })
                            .collect();
                        self.drag = Some((step, lane, originals));
                    } else if self.tool == 1 {
                        self.marquee = Some(origin);
                    }
                }
            }
        }
        if drag.dragging && self.grid_moved {
            if let Some(pos) = drag.pos {
                if let Some((lane, step)) = locate(pos) {
                    if let Some((start, origin, originals)) = &self.drag {
                        let delta = step - *start;
                        let shift = lane as isize - *origin as isize;
                        let min = originals
                            .iter()
                            .map(|(_, s, _)| *s)
                            .fold(f64::INFINITY, f64::min);
                        let max = originals.iter().map(|(_, s, _)| *s).fold(0., f64::max);
                        let delta = delta.clamp(-min, (length - 0.00001 - max).max(-min));
                        for (index, old, id) in originals {
                            let old_lane = self.content.lane_index(id).unwrap();
                            let target =
                                (old_lane as isize + shift).clamp(0, LANES as isize - 1) as usize;
                            let name = self.content.library.lanes[target].id.clone();
                            let hit = &mut self.project.pattern_mut().events[*index];
                            hit.step = *old + delta;
                            hit.lane = name;
                        }
                        self.changed();
                    }
                }
                if let Some(start) = self.marquee {
                    let r = Rect::from_two_pos(start, pos);
                    self.selected_hits = self
                        .project
                        .pattern()
                        .events
                        .iter()
                        .enumerate()
                        .filter_map(|(i, h)| {
                            let lane = self.content.lane_index(&h.lane).unwrap();
                            let p = Pos2::new(step_x(h.step), lane_y(lane) + row * 0.5);
                            r.contains(p).then_some(i)
                        })
                        .collect();
                }
            }
        }
        if drag.stopped {
            if !self.grid_moved {
                if let Some(pos) = drag.origin {
                    let target = (locate(pos), under(&self.project, pos));
                    self.grid_click(ui, pos, area, target, row, grid_top, length);
                }
            }
            self.drag = None;
            self.marquee = None;
            self.grid_moved = false;
        }
        if let Some(pos) = ui.input().secondary_pressed.filter(|p| inside.contains(*p)) {
            if let Some(i) = under(&self.project, pos) {
                self.checkpoint();
                self.project.pattern_mut().events.remove(i);
                self.selected_hits.clear();
                self.changed();
            }
        }
    }

    /// A click on the grid: audition a lane by its name, or draw, select or
    /// erase a hit. `target` is the lane and step clicked, and the hit there.
    #[allow(clippy::too_many_arguments)]
    fn grid_click(
        &mut self,
        ui: &Ui<'_>,
        pos: Pos2,
        area: Rect,
        target: (Option<(usize, f64)>, Option<usize>),
        row: f32,
        grid_top: f32,
        length: f64,
    ) {
        if pos.x < area.left() + LEFT {
            let lane = ((pos.y - grid_top) / row).floor() as isize;
            if (0..LANES as isize).contains(&lane) {
                self.audition(lane as usize, false);
            }
            return;
        }
        let Some((lane, step)) = target.0 else {
            return;
        };
        self.selected_lane = lane;
        if let Some(index) = target.1 {
            if self.tool == 2 {
                self.checkpoint();
                self.project.pattern_mut().events.remove(index);
                self.selected_hits.clear();
                self.changed();
            } else if ui.input().shift {
                if self.selected_hits.contains(&index) {
                    self.selected_hits.retain(|n| *n != index);
                } else {
                    self.selected_hits.push(index);
                }
            } else {
                self.selected_hits = vec![index];
            }
        } else if self.tool == 0 && step < length && self.project.pattern().events.len() < 8192 {
            self.checkpoint();
            let id = self.content.library.lanes[lane].id.clone();
            let index = self.project.pattern().events.len();
            self.project.pattern_mut().events.push(Hit {
                lane: id,
                step,
                velocity: 100,
                ..Default::default()
            });
            self.selected_hits = vec![index];
            self.audition(lane, false);
            self.changed();
        } else {
            self.selected_hits.clear();
        }
    }

    fn edit_bar(&mut self, ui: &mut Ui<'_>, rect: Rect) {
        let body = Module::new("")
            .radius(18.)
            .margin(Margin {
                left: 14.,
                right: 14.,
                top: 4.,
                bottom: 4.,
            })
            .show(ui, rect)
            .body;
        let cy = body.center().y;
        let label = caption(
            ui,
            Pos2::new(body.left(), cy),
            Align2::LEFT_CENTER,
            &format!(
                "{} HITS · {} SELECTED",
                self.project.pattern().events.len(),
                self.selected_hits.len()
            ),
        );
        let mut x = label.right() + 14.;
        let mut pill = |ui: &mut Ui<'_>, button: PillButton<'_>| {
            let w = button.measure(ui).x;
            let clicked = button.show(ui, Pos2::new(x, cy - 15.)).clicked;
            x += w + 8.;
            clicked
        };
        let length = self.project.pattern().length();
        if pill(
            ui,
            PillButton::new("QUANTIZE")
                .tooltip("Snap the selected hits to the grid, or every hit if none are selected"),
        ) {
            self.checkpoint();
            let snap = self.snap;
            let selected = self.selected_hits.clone();
            for (i, h) in self.project.pattern_mut().events.iter_mut().enumerate() {
                if selected.is_empty() || selected.contains(&i) {
                    h.step = (h.step / snap).round() * snap;
                    h.step = h.step.min(length - 0.00001);
                }
            }
            self.changed();
        }
        if pill(
            ui,
            PillButton::new("GHOST").tooltip("Make the selected hits quiet ghost notes"),
        ) {
            self.set_velocity(42);
        }
        if pill(
            ui,
            PillButton::new("FLAM").tooltip("Add a second hit 25 ms after each selected hit"),
        ) {
            self.add_repeats(2, 0.025 * self.project.bpm / 15.);
        }
        if pill(
            ui,
            PillButton::new("ROLL")
                .tooltip("Turn each selected hit into a roll of four 32nd notes"),
        ) {
            self.add_repeats(4, 0.5);
        }
        if pill(
            ui,
            PillButton::new("DELETE")
                .accent(Accent::RED)
                .tooltip("Delete the selected hits"),
        ) {
            self.delete_selection();
        }
        let x = x + 10.;
        if let Some(&i) = self.selected_hits.first() {
            if i < self.project.pattern().events.len() {
                let cell = |x: f32| {
                    Rect::from_min_size(Pos2::new(x, body.top()), Vec2::new(70., body.height()))
                };
                let mut velocity = f32::from(self.project.pattern().events[i].velocity);
                if Knob::value(&mut velocity, 1.0..=127.0)
                    .diameter(26.)
                    .arc(true)
                    .label("VELOCITY")
                    .tooltip("How hard the selected hits are played")
                    .step(1.)
                    .formatter(|v| format!("{v:.0}"))
                    .show_labelled(ui, cell(x))
                    .changed
                {
                    self.set_velocity(velocity.round().clamp(1., 127.) as u8);
                }
                let mut probability = self.project.pattern().events[i].prob;
                if Knob::value(&mut probability, 0.0..=1.0)
                    .diameter(26.)
                    .arc(true)
                    .accent(TEAL)
                    .label("CHANCE")
                    .tooltip("How likely the selected hits are to play each time round")
                    .default_value(1.)
                    .formatter(percent)
                    .show_labelled(ui, cell(x + 76.))
                    .changed
                {
                    for j in self.selected_hits.clone() {
                        self.project.pattern_mut().events[j].prob = probability;
                    }
                    self.changed();
                }
            }
        }
    }
}
