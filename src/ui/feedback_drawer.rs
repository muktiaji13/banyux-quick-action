// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use gtk4::prelude::*;

#[derive(Clone)]
pub struct FeedbackDrawer {
    root: gtk4::Box,
    status_lbl: gtk4::Label,
    output_lbl: gtk4::Label,
    output_scroll: gtk4::ScrolledWindow,
    cancel_btn: gtk4::Button,
    copy_btn: gtk4::Button,
    close_btn: gtk4::Button,
}

impl FeedbackDrawer {
    pub fn new() -> Self {
        let root = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
        root.add_css_class("qa-feedback-drawer");
        root.set_visible(false);

        let top_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let status_lbl = gtk4::Label::new(None);
        status_lbl.add_css_class("qa-feedback-status");
        status_lbl.set_xalign(0.0);
        status_lbl.set_halign(gtk4::Align::Start);
        status_lbl.set_hexpand(true);
        status_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        top_row.append(&status_lbl);

        let cancel_btn = gtk4::Button::with_label("Cancel");
        cancel_btn.add_css_class("qa-btn-danger");
        cancel_btn.set_visible(false);
        top_row.append(&cancel_btn);

        let copy_btn = gtk4::Button::with_label("Copy");
        copy_btn.add_css_class("qa-btn-secondary");
        top_row.append(&copy_btn);

        let close_btn = gtk4::Button::with_label("Dismiss");
        close_btn.add_css_class("qa-btn-secondary");
        top_row.append(&close_btn);

        root.append(&top_row);

        let output_lbl = gtk4::Label::new(None);
        output_lbl.add_css_class("qa-feedback-output");
        output_lbl.set_xalign(0.0);
        output_lbl.set_halign(gtk4::Align::Fill);
        output_lbl.set_hexpand(true);
        output_lbl.set_valign(gtk4::Align::Start);
        output_lbl.set_selectable(true);
        output_lbl.set_wrap(true);
        output_lbl.set_wrap_mode(gtk4::pango::WrapMode::WordChar);

        let output_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Automatic)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .min_content_height(64)
            .max_content_height(140)
            .propagate_natural_height(true)
            .child(&output_lbl)
            .build();
        root.append(&output_scroll);

        let copy_lbl_ref = output_lbl.clone();
        copy_btn.connect_clicked(move |btn| {
            let txt = copy_lbl_ref.text();
            btn.clipboard().set_text(txt.as_str());
        });

        let root_ref = root.clone();
        close_btn.connect_clicked(move |_| {
            root_ref.set_visible(false);
        });

        Self {
            root,
            status_lbl,
            output_lbl,
            output_scroll,
            cancel_btn,
            copy_btn,
            close_btn,
        }
    }

    pub fn widget(&self) -> &gtk4::Box {
        &self.root
    }

    pub fn cancel_button(&self) -> &gtk4::Button {
        &self.cancel_btn
    }

    pub fn show(&self, status: &str, detail: &str, running: bool) {
        self.status_lbl.set_text(status);
        self.output_lbl.set_text(detail);
        self.output_scroll.set_visible(!detail.trim().is_empty());
        self.cancel_btn.set_visible(running);
        self.copy_btn
            .set_visible(!running && !detail.trim().is_empty());
        self.close_btn.set_visible(!running);
        self.root.set_visible(true);
    }

    pub fn hide(&self) {
        self.root.set_visible(false);
    }

    pub fn is_visible(&self) -> bool {
        self.root.is_visible()
    }
}

impl Default for FeedbackDrawer {
    fn default() -> Self {
        Self::new()
    }
}
