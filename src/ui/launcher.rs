// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use crate::model::{
    ActionCategory, ActionItem, ActionPayload, Availability, ConfirmationPolicy, DirectOutcomeKind,
};
use crate::search::engine::SearchEngine;
use crate::search::ranking::RecentBoostMap;
use crate::ui::confirm_dialog::ConfirmBanner;
use crate::ui::feedback_drawer::FeedbackDrawer;
use crate::ui::icons::build_search_prefix_icon;
use crate::ui::result_row::build_result_row;
use gtk4::gdk::{Key, ModifierType};
use gtk4::glib::Propagation;
use gtk4::prelude::*;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

static ACTIVE_IDLE_TIMERS: AtomicUsize = AtomicUsize::new(0);

pub fn active_idle_timer_count() -> usize {
    ACTIVE_IDLE_TIMERS.load(Ordering::Relaxed)
}

pub type ActivateHandler = Rc<dyn Fn(&ActionItem, bool, &LauncherWindow)>;
pub type FavoriteToggleHandler = Rc<dyn Fn(&str, bool)>;

struct LauncherState {
    engine: SearchEngine,
    visible_items: Vec<ActionItem>,
    active_category: Option<ActionCategory>,
    pending_confirm_item: Option<ActionItem>,
    on_activate: Option<ActivateHandler>,
    on_favorite_toggle: Option<FavoriteToggleHandler>,
    on_cancel_running: Option<Rc<dyn Fn()>>,
}

#[derive(Clone)]
pub struct LauncherWindow {
    window: gtk4::Window,
    search_entry: gtk4::Entry,
    category_buttons: Vec<(Option<ActionCategory>, gtk4::Button)>,
    list_box: gtk4::ListBox,
    results_scroll: gtk4::ScrolledWindow,
    empty_box: gtk4::Box,
    confirm_banner: ConfirmBanner,
    feedback_drawer: FeedbackDrawer,
    stat_label: gtk4::Label,
    state: Rc<RefCell<LauncherState>>,
}

impl LauncherWindow {
    pub fn new_with_items(items: Vec<ActionItem>) -> Self {
        Self::build_internal(None, items)
    }

    pub fn new_for_app(app: &gtk4::Application, items: Vec<ActionItem>) -> Self {
        Self::build_internal(Some(app), items)
    }

    fn build_internal(app: Option<&gtk4::Application>, items: Vec<ActionItem>) -> Self {
        let window = match app {
            Some(a) => gtk4::ApplicationWindow::builder()
                .application(a)
                .title("BANYUX Quick Action")
                .default_width(680)
                .default_height(440)
                .resizable(false)
                .decorated(false)
                .build()
                .upcast::<gtk4::Window>(),
            None => gtk4::Window::builder()
                .title("BANYUX Quick Action")
                .default_width(680)
                .default_height(440)
                .resizable(false)
                .decorated(false)
                .build(),
        };
        window.add_css_class("banyux-launcher-window");

        let outer = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
        outer.add_css_class("qa-outer-shell");

        // Search input header
        let search_header = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
        search_header.add_css_class("qa-search-header");
        search_header.append(&build_search_prefix_icon());

        let search_entry = gtk4::Entry::builder()
            .placeholder_text("Search applications, files, folders, settings, or .mkti workflows…")
            .hexpand(true)
            .build();
        search_entry.add_css_class("qa-search-entry");
        search_header.append(&search_entry);
        outer.append(&search_header);

        // Category pills bar (All + 7 categories)
        let cat_bar = gtk4::Box::new(gtk4::Orientation::Horizontal, 5);
        cat_bar.add_css_class("qa-category-bar");

        let mut category_buttons: Vec<(Option<ActionCategory>, gtk4::Button)> =
            Vec::with_capacity(8);
        let all_btn = gtk4::Button::with_label("All");
        all_btn.add_css_class("qa-cat-pill");
        all_btn.add_css_class("active");
        all_btn.set_can_focus(false);
        cat_bar.append(&all_btn);
        category_buttons.push((None, all_btn));

        for cat in ActionCategory::ALL {
            let btn = gtk4::Button::with_label(cat.label());
            btn.add_css_class("qa-cat-pill");
            btn.set_can_focus(false);
            cat_bar.append(&btn);
            category_buttons.push((Some(cat), btn));
        }
        let cat_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Automatic)
            .vscrollbar_policy(gtk4::PolicyType::Never)
            .propagate_natural_width(false)
            .hexpand(true)
            .child(&cat_bar)
            .build();
        outer.append(&cat_scroll);

        // Confirmation banner (hidden by default)
        let confirm_banner = ConfirmBanner::new();
        outer.append(confirm_banner.widget());

        // Results list + empty state stack
        let list_box = gtk4::ListBox::new();
        list_box.add_css_class("qa-result-list");
        list_box.set_selection_mode(gtk4::SelectionMode::Single);

        let results_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .propagate_natural_width(false)
            .vexpand(true)
            .min_content_height(240)
            .child(&list_box)
            .build();
        results_scroll.add_css_class("qa-results-scroll");
        outer.append(&results_scroll);

        let empty_box = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
        empty_box.add_css_class("qa-empty-box");
        empty_box.set_valign(gtk4::Align::Center);
        empty_box.set_vexpand(true);
        empty_box.set_visible(false);

        let empty_title = gtk4::Label::new(Some("No matching actions found"));
        empty_title.add_css_class("qa-empty-title");
        let empty_sub = gtk4::Label::new(Some(
            "Try another keyword or press Tab to switch categories.",
        ));
        empty_sub.add_css_class("qa-empty-sub");
        empty_box.append(&empty_title);
        empty_box.append(&empty_sub);
        outer.append(&empty_box);

        // Execution feedback drawer (hidden by default)
        let feedback_drawer = FeedbackDrawer::new();
        outer.append(feedback_drawer.widget());

        // Footer bar with live item statistics + keyboard navigation hints
        let footer = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
        footer.add_css_class("qa-footer-bar");
        let stat_label = gtk4::Label::new(Some("Ready"));
        stat_label.add_css_class("qa-footer-stat");
        stat_label.set_halign(gtk4::Align::Start);
        stat_label.set_hexpand(true);
        stat_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        let hints_label = gtk4::Label::new(Some(
            "↑↓ Navigate  ·  ↵ Run  ·  Tab Category  ·  Ctrl+D Pin  ·  Esc Close",
        ));
        hints_label.add_css_class("qa-footer-hint");
        hints_label.set_halign(gtk4::Align::End);
        footer.append(&stat_label);
        footer.append(&hints_label);
        outer.append(&footer);

        window.set_child(Some(&outer));

        let mut engine = SearchEngine::new();
        engine.set_items(items);

        let state = Rc::new(RefCell::new(LauncherState {
            engine,
            visible_items: Vec::new(),
            active_category: None,
            pending_confirm_item: None,
            on_activate: None,
            on_favorite_toggle: None,
            on_cancel_running: None,
        }));

        let launcher = Self {
            window,
            search_entry,
            category_buttons,
            list_box,
            results_scroll,
            empty_box,
            confirm_banner,
            feedback_drawer,
            stat_label,
            state,
        };

        launcher.wire_signals();
        launcher.refresh_results();
        launcher
    }

    fn wire_signals(&self) {
        // Search entry live filter (in-memory, < 1 ms, zero subprocess spawning)
        let self_q = self.clone();
        self.search_entry.connect_changed(move |_| {
            self_q.cancel_confirm_dialog();
            self_q.refresh_results();
        });

        // Category filter pill clicks
        for (cat_opt, btn) in &self.category_buttons {
            let cat_val = *cat_opt;
            let self_c = self.clone();
            btn.connect_clicked(move |_| {
                self_c.set_category_filter(cat_val);
                let _ = self_c.search_entry.grab_focus();
            });
        }

        // Row double-click / Enter activation
        let self_act = self.clone();
        self.list_box.connect_row_activated(move |_, row| {
            let idx = row.index();
            if idx >= 0 {
                self_act.activate_index(idx as usize);
            }
        });

        // Confirmation dialog Cancel & Confirm buttons
        let self_cancel = self.clone();
        self.confirm_banner
            .cancel_button()
            .connect_clicked(move |_| {
                self_cancel.cancel_confirm_dialog();
            });

        let self_confirm = self.clone();
        self.confirm_banner
            .confirm_button()
            .connect_clicked(move |_| {
                self_confirm.confirm_pending_action();
            });

        // Feedback drawer Cancel button for running workflows
        let self_wf_cancel = self.clone();
        self.feedback_drawer
            .cancel_button()
            .connect_clicked(move |_| {
                let cb = self_wf_cancel.state.borrow().on_cancel_running.clone();
                if let Some(f) = cb {
                    f();
                }
            });

        // Capture-phase keyboard navigation on window so arrow keys, Tab, Enter, Ctrl+D, and Esc always respond immediately
        let key_ctrl = gtk4::EventControllerKey::new();
        key_ctrl.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let self_k = self.clone();
        key_ctrl.connect_key_pressed(move |_, keyval, _keycode, modifier| {
            let ctrl = modifier.contains(ModifierType::CONTROL_MASK);
            match keyval {
                Key::Escape => {
                    if self_k.is_confirm_dialog_open() {
                        self_k.cancel_confirm_dialog();
                    } else if self_k.is_feedback_visible() {
                        self_k.feedback_drawer.hide();
                    } else {
                        self_k.window.close();
                    }
                    Propagation::Stop
                }
                Key::Down => {
                    self_k.select_next();
                    Propagation::Stop
                }
                Key::Up => {
                    self_k.select_prev();
                    Propagation::Stop
                }
                Key::Page_Down => {
                    for _ in 0..5 {
                        self_k.select_next();
                    }
                    Propagation::Stop
                }
                Key::Page_Up => {
                    for _ in 0..5 {
                        self_k.select_prev();
                    }
                    Propagation::Stop
                }
                Key::Tab | Key::ISO_Left_Tab => {
                    self_k.cycle_category_next();
                    Propagation::Stop
                }
                Key::Return | Key::KP_Enter => {
                    if self_k.is_confirm_dialog_open() {
                        self_k.confirm_pending_action();
                    } else {
                        self_k.trigger_activate_selected();
                    }
                    Propagation::Stop
                }
                Key::d | Key::D if ctrl => {
                    self_k.toggle_selected_favorite();
                    Propagation::Stop
                }
                _ => Propagation::Proceed,
            }
        });
        self.window.add_controller(key_ctrl);
    }

    pub fn window(&self) -> &gtk4::Window {
        &self.window
    }

    pub fn list_box(&self) -> &gtk4::ListBox {
        &self.list_box
    }

    pub fn focus_search(&self) {
        let _ = self.search_entry.grab_focus();
    }

    pub fn set_light_theme(&self, light: bool) {
        if light {
            self.window.add_css_class("light-theme");
        } else {
            self.window.remove_css_class("light-theme");
        }
    }

    pub fn set_items(&self, items: Vec<ActionItem>) {
        self.state.borrow_mut().engine.set_items(items);
        self.refresh_results();
    }

    pub fn append_items_dedup(&self, more: Vec<ActionItem>) {
        {
            let mut st = self.state.borrow_mut();
            let mut cur = st.engine.items().to_vec();
            let seen: BTreeSet<String> = cur.iter().map(|i| i.id.clone()).collect();
            for item in more {
                if !seen.contains(&item.id) {
                    cur.push(item);
                }
            }
            st.engine.set_items(cur);
        }
        self.refresh_results();
    }

    pub fn set_favorites(&self, favs: BTreeSet<String>) {
        self.state.borrow_mut().engine.set_favorites(favs);
        self.refresh_results();
    }

    pub fn set_recents(&self, recents: RecentBoostMap) {
        self.state.borrow_mut().engine.set_recents(recents);
        self.refresh_results();
    }

    pub fn set_activate_handler(&self, handler: ActivateHandler) {
        self.state.borrow_mut().on_activate = Some(handler);
    }

    pub fn set_favorite_toggle_handler(&self, handler: FavoriteToggleHandler) {
        self.state.borrow_mut().on_favorite_toggle = Some(handler);
    }

    pub fn set_cancel_running_handler(&self, handler: Rc<dyn Fn()>) {
        self.state.borrow_mut().on_cancel_running = Some(handler);
    }

    pub fn set_query(&self, text: &str) {
        self.search_entry.set_text(text);
        self.search_entry.set_position(-1);
    }

    pub fn query_text(&self) -> String {
        self.search_entry.text().to_string()
    }

    pub fn set_category_filter(&self, category: Option<ActionCategory>) {
        self.cancel_confirm_dialog();
        self.state.borrow_mut().active_category = category;
        for (cat_opt, btn) in &self.category_buttons {
            if *cat_opt == category {
                btn.add_css_class("active");
            } else {
                btn.remove_css_class("active");
            }
        }
        self.refresh_results();
    }

    pub fn active_category_filter(&self) -> Option<ActionCategory> {
        self.state.borrow().active_category
    }

    pub fn cycle_category_next(&self) {
        let next = match self.active_category_filter() {
            None => Some(ActionCategory::Application),
            Some(ActionCategory::Application) => Some(ActionCategory::File),
            Some(ActionCategory::File) => Some(ActionCategory::Folder),
            Some(ActionCategory::Folder) => Some(ActionCategory::System),
            Some(ActionCategory::System) => Some(ActionCategory::Settings),
            Some(ActionCategory::Settings) => Some(ActionCategory::Custom),
            Some(ActionCategory::Custom) => Some(ActionCategory::Workflow),
            Some(ActionCategory::Workflow) => None,
        };
        self.set_category_filter(next);
    }

    pub fn refresh_results(&self) {
        let raw_q = self.search_entry.text().to_string();
        let (visible, favs, total_count) = {
            let st = self.state.borrow();
            let row_limit = if raw_q.trim().is_empty() { 16 } else { 24 };
            let scored = st.engine.search(&raw_q, st.active_category, row_limit);
            let items: Vec<ActionItem> = scored.into_iter().map(|s| s.item).collect();
            (items, st.engine.favorites().clone(), st.engine.item_count())
        };

        while let Some(child) = self.list_box.first_child() {
            self.list_box.remove(&child);
        }

        for item in &visible {
            let row = build_result_row(item, favs.contains(&item.id));
            self.list_box.append(&row);
        }

        let count = visible.len();
        self.state.borrow_mut().visible_items = visible;

        if count == 0 {
            self.results_scroll.set_visible(false);
            self.empty_box.set_visible(true);
            self.stat_label
                .set_text(&format!("0 matches (out of {total_count} indexed items)"));
        } else {
            self.empty_box.set_visible(false);
            self.results_scroll.set_visible(true);
            if let Some(first_row) = self.list_box.row_at_index(0) {
                self.list_box.select_row(Some(&first_row));
            }
            self.results_scroll.vadjustment().set_value(0.0);
            self.stat_label
                .set_text(&format!("Showing {count} of {total_count} indexed actions"));
        }
    }

    pub fn visible_result_count(&self) -> usize {
        self.state.borrow().visible_items.len()
    }

    pub fn selected_index(&self) -> Option<usize> {
        self.list_box.selected_row().and_then(|r| {
            let idx = r.index();
            if idx >= 0 {
                Some(idx as usize)
            } else {
                None
            }
        })
    }

    pub fn selected_action_id(&self) -> Option<String> {
        let idx = self.selected_index()?;
        self.state
            .borrow()
            .visible_items
            .get(idx)
            .map(|i| i.id.clone())
    }

    pub fn select_next(&self) {
        self.cancel_confirm_dialog();
        let count = self.visible_result_count();
        if count == 0 {
            return;
        }
        let next_idx = match self.selected_index() {
            Some(cur) if cur + 1 < count => cur + 1,
            Some(cur) => cur,
            None => 0,
        };
        if let Some(row) = self.list_box.row_at_index(next_idx as i32) {
            self.list_box.select_row(Some(&row));
            row.grab_focus();
            let _ = self.search_entry.grab_focus();
            self.search_entry.set_position(-1);
        }
    }

    pub fn select_prev(&self) {
        self.cancel_confirm_dialog();
        let count = self.visible_result_count();
        if count == 0 {
            return;
        }
        let prev_idx = match self.selected_index() {
            Some(cur) if cur > 0 => cur - 1,
            _ => 0,
        };
        if let Some(row) = self.list_box.row_at_index(prev_idx as i32) {
            self.list_box.select_row(Some(&row));
            row.grab_focus();
            let _ = self.search_entry.grab_focus();
            self.search_entry.set_position(-1);
        }
    }

    pub fn toggle_selected_favorite(&self) {
        self.cancel_confirm_dialog();
        let Some(id) = self.selected_action_id() else {
            return;
        };
        let (now_fav, cb) = {
            let mut st = self.state.borrow_mut();
            let mut favs = st.engine.favorites().clone();
            let added = if favs.contains(&id) {
                favs.remove(&id);
                false
            } else {
                favs.insert(id.clone());
                true
            };
            st.engine.set_favorites(favs);
            (added, st.on_favorite_toggle.clone())
        };
        if let Some(handler) = cb {
            handler(&id, now_fav);
        }
        self.refresh_results();
    }

    pub fn trigger_activate_selected(&self) {
        if let Some(idx) = self.selected_index() {
            self.activate_index(idx);
        }
    }

    fn activate_index(&self, idx: usize) {
        let item_opt = self.state.borrow().visible_items.get(idx).cloned();
        let Some(item) = item_opt else {
            return;
        };
        if let Availability::Unavailable { reason } = &item.availability {
            self.show_feedback("Action Unavailable", reason, false);
            return;
        }
        if let ConfirmationPolicy::Required { warning } = &item.confirmation {
            self.state.borrow_mut().pending_confirm_item = Some(item.clone());
            self.confirm_banner.present(&item.title, warning);
            return;
        }
        self.dispatch_confirmed(&item, false);
    }

    fn confirm_pending_action(&self) {
        let pending = self.state.borrow_mut().pending_confirm_item.take();
        self.confirm_banner.hide();
        if let Some(item) = pending {
            self.dispatch_confirmed(&item, true);
        }
    }

    fn dispatch_confirmed(&self, item: &ActionItem, confirmed: bool) {
        let handler = self.state.borrow().on_activate.clone();
        if let Some(cb) = handler {
            cb(item, confirmed, self);
        } else if let ActionPayload::MockNoop { summary } = &item.payload {
            self.show_feedback("Executed", summary, false);
        }
    }

    pub fn cancel_confirm_dialog(&self) {
        self.state.borrow_mut().pending_confirm_item = None;
        self.confirm_banner.hide();
    }

    pub fn is_confirm_dialog_open(&self) -> bool {
        self.confirm_banner.is_open()
    }

    pub fn is_empty_state_visible(&self) -> bool {
        self.empty_box.is_visible()
    }

    pub fn show_feedback(&self, status: &str, detail: &str, running: bool) {
        self.feedback_drawer.show(status, detail, running);
    }

    pub fn hide_feedback(&self) {
        self.feedback_drawer.hide();
    }

    pub fn is_feedback_visible(&self) -> bool {
        self.feedback_drawer.is_visible()
    }
}

pub fn build_mock_seed_items() -> Vec<ActionItem> {
    vec![
        ActionItem {
            id: "app.banyux-control-center".to_string(),
            title: "BANYUX Control Center".to_string(),
            description: "System health, storage analyzer, startup & backup utility".to_string(),
            category: ActionCategory::Application,
            icon_name: Some("org.banyux.ControlCenter".to_string()),
            keywords: vec![
                "control".to_string(),
                "panel".to_string(),
                "health".to_string(),
            ],
            availability: Availability::Available,
            confirmation: ConfirmationPolicy::None,
            payload: ActionPayload::MockNoop {
                summary: "Launched BANYUX Control Center".to_string(),
            },
        },
        ActionItem {
            id: "file.sample-readme".to_string(),
            title: "README.md".to_string(),
            description: "~/Documents/README.md".to_string(),
            category: ActionCategory::File,
            icon_name: None,
            keywords: vec!["doc".to_string(), "markdown".to_string()],
            availability: Availability::Available,
            confirmation: ConfirmationPolicy::None,
            payload: ActionPayload::OpenFile {
                path: PathBuf::from("/tmp/README.md"),
            },
        },
        ActionItem {
            id: "dir.projects".to_string(),
            title: "Projects".to_string(),
            description: "~/Projects".to_string(),
            category: ActionCategory::Folder,
            icon_name: None,
            keywords: vec!["code".to_string(), "workspace".to_string()],
            availability: Availability::Available,
            confirmation: ConfirmationPolicy::None,
            payload: ActionPayload::OpenFolder {
                path: PathBuf::from("/tmp"),
            },
        },
        ActionItem {
            id: "sys.reboot".to_string(),
            title: "Reboot System".to_string(),
            description: "Safely restart the computer via systemd".to_string(),
            category: ActionCategory::System,
            icon_name: None,
            keywords: vec!["restart".to_string(), "power".to_string()],
            availability: Availability::Available,
            confirmation: ConfirmationPolicy::Required {
                warning: "Unsaved work in open applications may be lost if you reboot now."
                    .to_string(),
            },
            payload: ActionPayload::DirectCommand {
                program: "systemctl".to_string(),
                args: vec!["reboot".to_string()],
                working_dir: None,
                outcome_kind: DirectOutcomeKind::AppliedDirectly,
            },
        },
        ActionItem {
            id: "set.power-balanced".to_string(),
            title: "Switch Power Profile: Balanced".to_string(),
            description: "Apply balanced CPU & platform power profile".to_string(),
            category: ActionCategory::Settings,
            icon_name: None,
            keywords: vec!["battery".to_string(), "governor".to_string()],
            availability: Availability::Available,
            confirmation: ConfirmationPolicy::None,
            payload: ActionPayload::MockNoop {
                summary: "Power profile set to balanced".to_string(),
            },
        },
        ActionItem {
            id: "custom.open-editor".to_string(),
            title: "Open BANYUX Workspace".to_string(),
            description: "Custom user shortcut for BANYUX OS development".to_string(),
            category: ActionCategory::Custom,
            icon_name: None,
            keywords: vec!["dev".to_string(), "editor".to_string()],
            availability: Availability::Available,
            confirmation: ConfirmationPolicy::None,
            payload: ActionPayload::MockNoop {
                summary: "Opened configured workspace".to_string(),
            },
        },
        ActionItem {
            id: "wf.os.health-snapshot".to_string(),
            title: "OS Health & Disk Snapshot (.mkti C+Py)".to_string(),
            description: "Run precompiled C sysinfo/statvfs + Python diagnostic report".to_string(),
            category: ActionCategory::Workflow,
            icon_name: None,
            keywords: vec![
                "mukutistsh".to_string(),
                "mkti".to_string(),
                "ram".to_string(),
            ],
            availability: Availability::Available,
            confirmation: ConfirmationPolicy::None,
            payload: ActionPayload::MockNoop {
                summary: "OS Health Snapshot complete".to_string(),
            },
        },
    ]
}
