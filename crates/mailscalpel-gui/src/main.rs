// SPDX-License-Identifier: MPL-2.0
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
use eframe::egui;

struct PrototypeApp;

impl eframe::App for PrototypeApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading(mailscalpel_core::APP_NAME);
            ui.label(mailscalpel_core::STARTUP_STATUS);
            ui.label("Read-only prototype. Connections arrive in a later P0 milestone.");
        });
    }
}

fn main() -> eframe::Result {
    eframe::run_native(
        mailscalpel_core::APP_NAME,
        eframe::NativeOptions::default(),
        Box::new(|_creation_context| Ok(Box::new(PrototypeApp))),
    )
}
