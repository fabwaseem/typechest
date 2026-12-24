// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Prevents an extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some(typechest_lib::worker::ARGUMENT) => typechest_lib::worker::serve(),
        // Used by the uninstaller, and safe to run by hand.
        Some("--deactivate-all") => std::process::exit(typechest_lib::deactivate_all()),
        _ => typechest_lib::run(),
    }
}
