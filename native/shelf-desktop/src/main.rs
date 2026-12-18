// SPDX-License-Identifier: MPL-2.0
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod backend;
mod commands;
mod links;
mod journal;
mod templates;
mod ui;
mod vpm;
use eframe::egui;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}
fn arr<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v[k].as_array().map(Vec::as_slice).unwrap_or_default()
}
fn read(p: impl AsRef<Path>) -> Value {
    std::fs::read(p)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}
fn main() -> eframe::Result {
    let incoming = links::argument(std::env::args_os().skip(1));
    #[cfg(windows)]
    {
        use windows::Win32::{
            Foundation::{ERROR_ALREADY_EXISTS, GetLastError},
            System::Threading::CreateMutexW,
        };
        // The kernel releases this process-lifetime handle on exit.
        unsafe {
            let _guard = CreateMutexW(None, false, windows::core::w!("Local\\VRCShelfPlusNative"));
            if _guard.is_err() {
                return Ok(());
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                links::forward(&incoming);
                return Ok(());
            }
        }
    }
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("VRC Shelf")
        .with_inner_size([1340., 860.])
        .with_min_inner_size([860., 560.]);
    if let Ok(icon) =
        eframe::icon_data::from_png_bytes(include_bytes!("../../vrc-get-gui/components/shelf.png"))
    {
        viewport = viewport.with_icon(icon)
    }
    eframe::run_native(
        "VRC Shelf",
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(move |cc| Ok(Box::new(ui::Shelf::new(&cc.egui_ctx, incoming)))),
    )
}
