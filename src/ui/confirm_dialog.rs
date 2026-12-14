// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use gtk4::prelude::*;
use std::cell::Cell;
use std::rc::Rc;

#[derive(Clone)]
pub struct ConfirmBanner {
    root: gtk4::Box,
    title_lbl: gtk4::Label,
    warning_lbl: gtk4::Label,
    confirm_btn: gtk4::Button,
    cancel_btn: gtk4::Button,
    open_flag: Rc<Cell<bool>>,
}

impl ConfirmBanner {
    pub fn new() -> Self {
        let root = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
        root.add_css_class("qa-confirm-banner");
        root.set_visible(false);

        let title_lbl = gtk4::Label::new(Some("Confirm Action"));
        title_lbl.add_css_class("qa-confirm-title");
        title_lbl.set_xalign(0.0);
        title_lbl.set_halign(gtk4::Align::Start);
        title_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        root.append(&title_lbl);

        let warning_lbl = gtk4::Label::new(None);
        warning_lbl.add_css_class("qa-confirm-desc");
        warning_lbl.set_xalign(0.0);
        warning_lbl.set_halign(gtk4::Align::Start);
        warning_lbl.set_wrap(true);
        warning_lbl.set_wrap_mode(gtk4::pango::WrapMode::WordChar);
        root.append(&warning_lbl);

        let btn_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        btn_row.set_halign(gtk4::Align::End);

        let cancel_btn = gtk4::Button::with_label("Cancel (Esc)");
        cancel_btn.add_css_class("qa-btn-secondary");

        let confirm_btn = gtk4::Button::with_label("Confirm & Execute");
        confirm_btn.add_css_class("qa-btn-danger");

        btn_row.append(&cancel_btn);
        btn_row.append(&confirm_btn);
        root.append(&btn_row);

        Self {
            root,
            title_lbl,
            warning_lbl,
            confirm_btn,
            cancel_btn,
            open_flag: Rc::new(Cell::new(false)),
        }
    }

    pub fn widget(&self) -> &gtk4::Box {
        &self.root
    }

    pub fn confirm_button(&self) -> &gtk4::Button {
        &self.confirm_btn
    }

    pub fn cancel_button(&self) -> &gtk4::Button {
        &self.cancel_btn
    }

    pub fn present(&self, action_title: &str, warning: &str) {
        self.title_lbl.set_text(&format!("Confirm: {action_title}"));
        self.warning_lbl.set_text(warning);
        self.open_flag.set(true);
        self.root.set_visible(true);
    }

    pub fn hide(&self) {
        self.open_flag.set(false);
        self.root.set_visible(false);
    }

    pub fn is_open(&self) -> bool {
        self.open_flag.get() && self.root.is_visible()
    }
}

impl Default for ConfirmBanner {
    fn default() -> Self {
        Self::new()
    }
}
