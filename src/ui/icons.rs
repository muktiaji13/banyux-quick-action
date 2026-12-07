// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use crate::model::ActionCategory;
use gtk4::prelude::*;

pub fn build_category_icon_widget(
    category: ActionCategory,
    icon_name: Option<&str>,
) -> gtk4::Widget {
    let badge = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    badge.add_css_class("qa-icon-badge");
    badge.set_halign(gtk4::Align::Center);
    badge.set_valign(gtk4::Align::Center);

    if let Some(name) = icon_name {
        if !name.is_empty() {
            if let Some(display) = gtk4::gdk::Display::default() {
                let theme = gtk4::IconTheme::for_display(&display);
                if theme.has_icon(name) {
                    let img = gtk4::Image::from_icon_name(name);
                    img.set_pixel_size(18);
                    img.set_hexpand(true);
                    img.set_halign(gtk4::Align::Center);
                    img.set_valign(gtk4::Align::Center);
                    badge.append(&img);
                    return badge.upcast();
                }
            }
        }
    }

    let glyph = match category {
        ActionCategory::Application => "◆",
        ActionCategory::File => "📄",
        ActionCategory::Folder => "📁",
        ActionCategory::System => "⚙",
        ActionCategory::Settings => "⚡",
        ActionCategory::Custom => "⌘",
        ActionCategory::Workflow => "🧩",
    };
    let lbl = gtk4::Label::new(Some(glyph));
    lbl.set_hexpand(true);
    lbl.set_halign(gtk4::Align::Center);
    lbl.set_valign(gtk4::Align::Center);
    badge.append(&lbl);
    badge.upcast()
}

pub fn build_search_prefix_icon() -> gtk4::Label {
    let lbl = gtk4::Label::new(Some("⌕"));
    lbl.add_css_class("qa-row-title");
    lbl
}
