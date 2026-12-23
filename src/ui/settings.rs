//! Audio, MIDI and recovery settings, in an egui window over the panel.

use super::*;
use egui::{Color32 as EguiColor, RichText};

/// A small engraved-looking heading inside the window.
fn heading(ui: &mut egui::Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .small()
            .strong()
            .color(EguiColor::from_gray(170)),
    );
}

impl IronRoom {
    pub(super) fn settings_window(&mut self, ctx: &egui::Context) {
        let mut open = self.settings;
        egui::Window::new("Audio / MIDI / Recovery")
            .open(&mut open)
            .default_width(520.)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 8.;
                heading(ui, "AUDIO OUTPUT");
                let label = self
                    .device
                    .and_then(|i| self.devices.get(i))
                    .map_or("System default", String::as_str)
                    .to_string();
                egui::ComboBox::from_id_salt("device")
                    .selected_text(label)
                    .width(320.)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.device, None, "System default");
                        for (i, name) in self.devices.iter().enumerate() {
                            ui.selectable_value(&mut self.device, Some(i), name);
                        }
                    });
                heading(ui, "MIDI INPUT");
                let label = self
                    .midi
                    .and_then(|i| self.ports.get(i))
                    .map_or("None", String::as_str)
                    .to_string();
                egui::ComboBox::from_id_salt("midiport")
                    .selected_text(label)
                    .width(320.)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.midi, None, "None");
                        for (i, name) in self.ports.iter().enumerate() {
                            ui.selectable_value(&mut self.midi, Some(i), name);
                        }
                    });
                ui.horizontal(|ui| {
                    if ui.button("Refresh devices").clicked() {
                        self.devices = crate::audio::Audio::devices();
                        self.ports = crate::audio::Audio::midi_inputs();
                    }
                    if ui
                        .button(RichText::new("Connect / restart audio").color(Accent::GREEN))
                        .clicked()
                    {
                        self.no_audio = false;
                        self.studio.stop();
                        self.prepare_sound();
                    }
                });
                ui.small("Dawn of Drums plays at the device's default sample rate, through Ichos.");
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("MIDI channel");
                    let mut channel = self.project.midi_channel;
                    if ui
                        .add(egui::DragValue::new(&mut channel).range(0..=16).speed(0.05))
                        .changed()
                    {
                        self.project.midi_channel = channel;
                        self.changed();
                    }
                    ui.small("0 accepts all channels");
                });
                if ui
                    .checkbox(
                        &mut self.project.pedal_closed_high,
                        "CC4: high values close the hi-hat",
                    )
                    .changed()
                {
                    self.changed();
                }
                heading(ui, "NOTE MAP");
                egui::ScrollArea::vertical()
                    .max_height(240.)
                    .show(ui, |ui| {
                        egui::Grid::new("midi-map")
                            .num_columns(2)
                            .spacing([16., 6.])
                            .show(ui, |ui| {
                                for i in 0..LANES {
                                    ui.label(&self.content.library.lanes[i].name);
                                    let mut note = self.project.midi[i];
                                    if ui
                                        .add(
                                            egui::DragValue::new(&mut note)
                                                .range(0..=127)
                                                .speed(0.1)
                                                .prefix("note "),
                                        )
                                        .changed()
                                    {
                                        self.project.midi[i] = note;
                                        self.changed();
                                    }
                                    ui.end_row();
                                }
                            });
                    });
                ui.separator();
                if ui
                    .add_enabled(
                        self.autosave.is_file(),
                        egui::Button::new("Restore latest autosave"),
                    )
                    .clicked()
                {
                    self.open(Some(self.autosave.clone()));
                }
                ui.small(
                    "Factory-only edits autosave every 15 seconds. Save projects containing \
                     custom recordings explicitly.",
                );
                ui.small(
                    "Hardware latency, macOS and Windows audio require testing on the target \
                     machine.",
                );
            });
        self.settings = open;
    }
}
