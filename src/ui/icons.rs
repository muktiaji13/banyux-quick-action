// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use crate::model::ActionCategory;
use gtk4::prelude::*;

pub fn build_category_icon_widget(
    category: ActionCategory,
    icon_name: Option<&str>,
) -> gtk4::Widget {
    let badge = gtk4::CenterBox::new();
    badge.add_css_class("qa-icon-badge");
    badge.set_size_request(34, 34);
    badge.set_hexpand(false);
    badge.set_vexpand(false);
    badge.set_halign(gtk4::Align::Start);
    badge.set_valign(gtk4::Align::Center);

    if let Some(name) = icon_name {
        if !name.is_empty() {
            if let Some(display) = gtk4::gdk::Display::default() {
                let theme = gtk4::IconTheme::for_display(&display);
                if theme.has_icon(name) {
                    let img = gtk4::Image::from_icon_name(name);
                    img.set_pixel_size(18);
                    img.set_hexpand(false);
                    img.set_halign(gtk4::Align::Center);
                    img.set_valign(gtk4::Align::Center);
                    badge.set_center_widget(Some(&img));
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
    lbl.set_hexpand(false);
    lbl.set_halign(gtk4::Align::Center);
    lbl.set_valign(gtk4::Align::Center);
    badge.set_center_widget(Some(&lbl));
    badge.upcast()
}

pub fn build_search_prefix_icon() -> gtk4::Label {
    let lbl = gtk4::Label::new(Some("⌕"));
    lbl.add_css_class("qa-row-title");
    lbl
}
