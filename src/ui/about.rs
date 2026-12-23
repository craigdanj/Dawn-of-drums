//! The About box: the logo shown large, the name above it, and the version,
//! author and year below. Opened by clicking the header logo.

use super::*;
use ichos::vello::{paint::Stroke, Icon, IconButton};

/// The year Dawn of Drums (then Iron Room) was first made.
const YEAR: &str = "2026";

impl IronRoom {
    /// `opened` is true on the frame the logo click opened it, so that click
    /// doesn't also count as a click outside.
    pub(super) fn about_box(&mut self, ui: &mut Ui<'_>, live: bool, opened: bool) {
        let full = ui.rect();
        let palette = ui.theme().palette.clone();
        ui.painter()
            .rect_filled(full, 0., Color32::from_black_alpha(170));

        let card = Rect::from_center_size(full.center(), Vec2::new(440., 524.));
        ui.painter().rect_filled(card, 18., palette.module);
        ui.painter()
            .rect_stroke(card, 18., Stroke::new(1.5, alpha(ORANGE, 0.55)));

        // The name, as in the header but larger.
        let cy = card.top() + 58.;
        let gold = Color32::from_rgb(0xFF, 0xC2, 0x4D);
        let (dawn, of, drums) = (
            font(34., 800., gold),
            font(17., 700., palette.text_dim),
            font(34., 800., ORANGE),
        );
        let gap = 9.;
        let width = ui.text_size("DAWN", &dawn).x
            + ui.text_size("OF", &of).x
            + ui.text_size("DRUMS", &drums).x
            + 2. * gap;
        let mut x = card.center().x - width / 2.;
        x = ui
            .text(Pos2::new(x, cy), Align2::LEFT_CENTER, "DAWN", &dawn)
            .right()
            + gap;
        x = ui
            .text(Pos2::new(x, cy + 2.), Align2::LEFT_CENTER, "OF", &of)
            .right()
            + gap;
        ui.text(Pos2::new(x, cy), Align2::LEFT_CENTER, "DRUMS", &drums);

        let logo = Rect::from_center_size(
            Pos2::new(card.center().x, card.top() + 260.),
            Vec2::splat(320.),
        );
        if let Some(image) = &self.about_logo {
            ui.painter().image(image, logo, 0., Color32::WHITE);
        }

        let mut y = logo.bottom() + 36.;
        for (text, style) in [
            (
                format!("Version {}", env!("CARGO_PKG_VERSION")),
                font(15., 650., palette.text),
            ),
            (
                format!("by {}", env!("CARGO_PKG_AUTHORS").replace(':', ", ")),
                font(14., 500., palette.text),
            ),
            (format!("© {YEAR}"), font(13., 500., palette.text_dim)),
        ] {
            ui.text(
                Pos2::new(card.center().x, y),
                Align2::CENTER_CENTER,
                &text,
                &style,
            );
            y += 26.;
        }

        // Closes with its button, a click outside it, or Escape.
        let close = IconButton::new(Icon::Close)
            .tooltip("Close")
            .ghost()
            .diameter(28.)
            .show(ui, Pos2::new(card.right() - 42., card.top() + 14.))
            .clicked;
        let outside = !opened && ui.input().pressed.is_some_and(|p| !card.contains(p));
        let escape = live && ui.egui().input(|i| i.key_pressed(egui::Key::Escape));
        if close || outside || escape {
            self.about = false;
        }
    }
}
