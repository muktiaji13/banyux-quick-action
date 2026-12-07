// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use crate::model::{ActionItem, Availability};
use crate::ui::icons::build_category_icon_widget;
use gtk4::pango::EllipsizeMode;
use gtk4::prelude::*;

pub fn build_result_row(item: &ActionItem, is_favorite: bool) -> gtk4::ListBoxRow {
    let row = gtk4::ListBoxRow::new();
    row.set_selectable(true);
    row.set_activatable(true);

    let hbox = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
    hbox.set_hexpand(true);

    let icon_w = build_category_icon_widget(item.category, item.icon_name.as_deref());
    hbox.append(&icon_w);

    let text_col = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
    text_col.set_hexpand(true);
    text_col.set_valign(gtk4::Align::Center);

    let title_lbl = gtk4::Label::new(Some(&item.title));
    title_lbl.add_css_class("qa-row-title");
    title_lbl.set_halign(gtk4::Align::Start);
    title_lbl.set_ellipsize(EllipsizeMode::End);
    title_lbl.set_max_width_chars(52);
    text_col.append(&title_lbl);

    let desc_text = match &item.availability {
        Availability::Available => item.description.clone(),
        Availability::Unavailable { reason } => format!("{} — ({reason})", item.description),
    };
    if !desc_text.is_empty() {
        let desc_lbl = gtk4::Label::new(Some(&desc_text));
        desc_lbl.add_css_class("qa-row-desc");
        desc_lbl.set_halign(gtk4::Align::Start);
        desc_lbl.set_ellipsize(EllipsizeMode::End);
        desc_lbl.set_max_width_chars(64);
        text_col.append(&desc_lbl);
    }
    hbox.append(&text_col);

    let meta_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    meta_box.set_valign(gtk4::Align::Center);

    if is_favorite {
        let fav_lbl = gtk4::Label::new(Some("★"));
        fav_lbl.add_css_class("qa-badge-fav");
        meta_box.append(&fav_lbl);
    }

    if !item.availability.is_available() {
        let unavail_lbl = gtk4::Label::new(Some("Unavailable"));
        unavail_lbl.add_css_class("qa-badge-unavail");
        meta_box.append(&unavail_lbl);
    }

    let cat_lbl = gtk4::Label::new(Some(item.category.badge_label()));
    cat_lbl.add_css_class("qa-badge-cat");
    meta_box.append(&cat_lbl);

    hbox.append(&meta_box);
    row.set_child(Some(&hbox));
    row
}
