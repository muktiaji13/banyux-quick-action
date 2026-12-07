// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

pub mod confirm_dialog;
pub mod feedback_drawer;
pub mod icons;
pub mod launcher;
pub mod result_row;

pub fn load_css_provider() -> gtk4::CssProvider {
    let provider = gtk4::CssProvider::new();
    #[allow(deprecated)]
    provider.load_from_data(include_str!("../../resources/style.css"));
    provider
}
