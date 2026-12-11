// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use crate::config::{load_config, save_config, AppConfig, QaPaths, ThemePreference};
use crate::error::QaError;
use crate::execution::mukutistsh_runner::{
    execute_workflow_direct_verified, precompile_workflows_dir,
};
use crate::execution::process_runner::{spawn_cancellable_workflow_verified, WorkflowCancelToken};
use crate::execution::Dispatcher;
use crate::fs_safe::{read_regular_file_nofollow, write_regular_file_atomic};
use crate::history::{load_history, record_execution};
use crate::integration::desktop_env::{probe_live_session, probe_live_session_with_index};
use crate::integration::shortcuts::{
    register_gnome_shortcut, render_manual_shortcut_guide, ShortcutStatus,
};
use crate::model::{ActionItem, ActionPayload, ExecutionOutcome};
use crate::providers::applications::{
    default_xdg_application_dirs, discover_applications_with_index, PathExecutableIndex,
};
use crate::providers::custom_actions::build_custom_actions;
use crate::providers::files::scan_user_files_and_folders;
use crate::providers::quick_settings::build_quick_settings_actions;
use crate::providers::system_actions::build_system_actions;
use crate::providers::workflows::discover_approved_workflows;
use crate::search::engine::SearchEngine;
use crate::ui::launcher::LauncherWindow;
use crate::ui::load_css_provider;
use gtk4::gio::ApplicationFlags;
use gtk4::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

pub const APP_ID: &str = "org.banyux.QuickAction";
pub const APP_NAME: &str = "BANYUX Quick Action";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    LaunchGui {
        toggle: bool,
        initial_query: Option<String>,
    },
    SearchCli {
        query: String,
        json: bool,
    },
    RegisterShortcut {
        accelerator: Option<String>,
        force: bool,
    },
    Doctor,
    RunWorkflowInternal {
        workflow_id: String,
        script_path: String,
        precompiled_dir: Option<String>,
        expected_sha256: Option<String>,
        timeout_secs: u64,
        args: Vec<String>,
    },
    PrecompileWorkflows {
        workflows_dir: String,
        out_dir: String,
    },
    Help,
    Version,
}

pub fn is_running_as_root(euid: u32) -> bool {
    euid == 0
}

pub fn parse_cli_args(args: &[String]) -> Result<CliCommand, QaError> {
    let mut idx = 0;
    let mut toggle = false;
    let mut initial_query: Option<String> = None;
    let mut search_cli: Option<String> = None;
    let mut json = false;
    let mut register_shortcut = false;
    let mut shortcut_accel: Option<String> = None;
    let mut force = false;

    while idx < args.len() {
        match args[idx].as_str() {
            "-h" | "--help" => return Ok(CliCommand::Help),
            "-V" | "--version" => return Ok(CliCommand::Version),
            "--doctor" => return Ok(CliCommand::Doctor),
            "--toggle" => {
                toggle = true;
                idx += 1;
            }
            "--json" => {
                json = true;
                idx += 1;
            }
            "--force" => {
                force = true;
                idx += 1;
            }
            "--query" => {
                let Some(val) = args.get(idx + 1) else {
                    return Err(QaError::Validation(
                        "--query requires a text argument".to_string(),
                    ));
                };
                initial_query = Some(val.clone());
                idx += 2;
            }
            "--search-cli" => {
                let Some(val) = args.get(idx + 1) else {
                    return Err(QaError::Validation(
                        "--search-cli requires a query string".to_string(),
                    ));
                };
                search_cli = Some(val.clone());
                idx += 2;
            }
            "--register-shortcut" => {
                register_shortcut = true;
                if let Some(next) = args.get(idx + 1) {
                    if !next.starts_with('-') {
                        shortcut_accel = Some(next.clone());
                        idx += 2;
                        continue;
                    }
                }
                idx += 1;
            }
            "--precompile-workflows" => {
                let Some(wf_dir) = args.get(idx + 1) else {
                    return Err(QaError::Validation(
                        "--precompile-workflows requires <WORKFLOWS_DIR> <OUT_DIR>".to_string(),
                    ));
                };
                let Some(out_dir) = args.get(idx + 2) else {
                    return Err(QaError::Validation(
                        "--precompile-workflows requires <WORKFLOWS_DIR> <OUT_DIR>".to_string(),
                    ));
                };
                return Ok(CliCommand::PrecompileWorkflows {
                    workflows_dir: wf_dir.clone(),
                    out_dir: out_dir.clone(),
                });
            }
            "--run-workflow-internal" => {
                let Some(wf_id) = args.get(idx + 1) else {
                    return Err(QaError::Validation(
                        "Missing workflow_id for internal runner".to_string(),
                    ));
                };
                let Some(script_path) = args.get(idx + 2) else {
                    return Err(QaError::Validation(
                        "Missing script_path for internal runner".to_string(),
                    ));
                };
                let mut precompiled_dir: Option<String> = None;
                let mut expected_sha256: Option<String> = None;
                let mut timeout_secs: u64 = 30;
                let mut wf_args: Vec<String> = Vec::new();
                let mut j = idx + 3;
                while j < args.len() {
                    match args[j].as_str() {
                        "--precompiled-dir" => {
                            if let Some(d) = args.get(j + 1) {
                                precompiled_dir = Some(d.clone());
                                j += 2;
                            } else {
                                return Err(QaError::Validation(
                                    "--precompiled-dir requires a path".to_string(),
                                ));
                            }
                        }
                        "--expected-sha256" => {
                            if let Some(sha) = args.get(j + 1) {
                                expected_sha256 = Some(sha.clone());
                                j += 2;
                            } else {
                                return Err(QaError::Validation(
                                    "--expected-sha256 requires a hex digest".to_string(),
                                ));
                            }
                        }
                        "--timeout-secs" => {
                            if let Some(t) = args.get(j + 1) {
                                timeout_secs = t.parse::<u64>().unwrap_or(30).max(1);
                                j += 2;
                            } else {
                                return Err(QaError::Validation(
                                    "--timeout-secs requires an integer".to_string(),
                                ));
                            }
                        }
                        "--" => {
                            wf_args.extend_from_slice(&args[j + 1..]);
                            break;
                        }
                        other => {
                            wf_args.push(other.to_string());
                            j += 1;
                        }
                    }
                }
                return Ok(CliCommand::RunWorkflowInternal {
                    workflow_id: wf_id.clone(),
                    script_path: script_path.clone(),
                    precompiled_dir,
                    expected_sha256,
                    timeout_secs,
                    args: wf_args,
                });
            }
            unknown => {
                return Err(QaError::Validation(format!(
                    "Unknown option '{unknown}'. Run 'banyux-quick-action --help' for usage."
                )));
            }
        }
    }

    if let Some(q) = search_cli {
        return Ok(CliCommand::SearchCli { query: q, json });
    }
    if register_shortcut {
        return Ok(CliCommand::RegisterShortcut {
            accelerator: shortcut_accel,
            force,
        });
    }
    Ok(CliCommand::LaunchGui {
        toggle,
        initial_query,
    })
}

pub fn print_help() {
    println!(
        "\
{APP_NAME} ({} v{})
Native GTK4 desktop action launcher and command palette for BANYUX OS.

USAGE:
  banyux-quick-action [OPTIONS]

OPTIONS:
  --toggle                       Toggle visibility of an active instance or launch
  --query <TEXT>                 Open launcher with <TEXT> pre-filled in search
  --search-cli <TEXT> [--json]   Run headless search & deterministic ranking to stdout
  --register-shortcut [ACCEL]    Check & register desktop shortcut (default: <Alt>space)
  --force                        Override existing shortcut conflict during registration
  --doctor                       Inspect desktop environment, shortcut & MukutistSh runtimes
  -V, --version                  Print version information
  -h, --help                     Print help message",
        env!("CARGO_PKG_NAME"),
        env!("CARGO_PKG_VERSION")
    );
}

pub fn run() -> i32 {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    let parsed = match parse_cli_args(&raw_args) {
        Ok(cmd) => cmd,
        Err(err) => {
            eprintln!("Error: {err}");
            return 2;
        }
    };

    match parsed {
        CliCommand::Help => {
            print_help();
            0
        }
        CliCommand::Version => {
            println!("{} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));
            0
        }
        CliCommand::SearchCli { query, json } => run_headless_search(&query, json),
        CliCommand::RegisterShortcut { accelerator, force } => {
            let paths = QaPaths::live_default();
            let mut cfg = load_config(&paths).unwrap_or_default();
            let accel = accelerator.unwrap_or_else(|| cfg.shortcut_accelerator.clone());
            match register_gnome_shortcut(&accel, "banyux-quick-action --toggle", force) {
                Ok(ShortcutStatus::Registered {
                    accelerator: reg_accel,
                    slot_path,
                }) => {
                    cfg.shortcut_accelerator = reg_accel.clone();
                    let _ = save_config(&paths, &cfg);
                    println!(
                        "Registered shortcut '{reg_accel}' at {slot_path} -> 'banyux-quick-action --toggle'"
                    );
                    0
                }
                Ok(ShortcutStatus::ConflictDetected { remediation, .. }) => {
                    eprintln!("Shortcut conflict detected:\n  {remediation}");
                    1
                }
                Ok(ShortcutStatus::ManualSetupRequired { instructions, .. }) => {
                    println!("Automatic shortcut registration is not supported in this desktop environment.\n\n{instructions}");
                    0
                }
                Ok(ShortcutStatus::SupportedViaGSettings { accelerator: a }) => {
                    println!("Shortcut '{a}' is supported via gsettings.");
                    0
                }
                Err(err) => {
                    eprintln!("Error registering shortcut: {err}");
                    1
                }
            }
        }
        CliCommand::Doctor => run_doctor(),
        CliCommand::PrecompileWorkflows {
            workflows_dir,
            out_dir,
        } => match precompile_workflows_dir(
            std::path::Path::new(&workflows_dir),
            std::path::Path::new(&out_dir),
        ) {
            Ok(n) => {
                println!("Precompiled {n} native workflow blocks into {out_dir}");
                0
            }
            Err(e) => {
                eprintln!("Error precompiling workflows: {e}");
                1
            }
        },
        CliCommand::RunWorkflowInternal {
            workflow_id,
            script_path,
            precompiled_dir,
            expected_sha256,
            timeout_secs,
            args,
        } => {
            let paths = QaPaths::live_default();
            match execute_workflow_direct_verified(
                &workflow_id,
                std::path::Path::new(&script_path),
                precompiled_dir.as_deref().map(std::path::Path::new),
                expected_sha256.as_deref(),
                &paths.data_dir,
                &args,
                timeout_secs,
            ) {
                Ok(out) => {
                    println!("{out}");
                    0
                }
                Err(err) => {
                    eprintln!("{err}");
                    1
                }
            }
        }
        CliCommand::LaunchGui { .. } => run_gtk_application(),
    }
}

fn run_doctor() -> i32 {
    let probe = probe_live_session();
    let paths = QaPaths::live_default();
    let cfg = load_config(&paths).unwrap_or_default();
    println!("{APP_NAME} - Environment & Integration Doctor");
    println!("  Desktop Environment : {}", probe.desktop.label());
    println!("  Session Protocol    : {}", probe.protocol.label());
    println!("  Config Directory    : {}", paths.config_dir.display());
    println!(
        "  Workflows Directory : {}",
        paths.builtin_workflows_dir.display()
    );
    println!(
        "  Control Center      : {}",
        probe
            .banyux_control_center
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "not installed".to_string())
    );
    println!(
        "  System Tuner CLI    : {}",
        probe
            .banyux_tuner
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "not installed".to_string())
    );
    println!("\nShortcut Guide ({}):", cfg.shortcut_accelerator);
    println!(
        "  {}",
        render_manual_shortcut_guide(&cfg.shortcut_accelerator, probe.desktop)
    );
    0
}

fn run_gtk_application() -> i32 {
    if std::env::var_os("GSK_RENDERER").is_none() {
        std::env::set_var("GSK_RENDERER", "cairo");
    }
    let app = gtk4::Application::builder()
        .application_id(APP_ID)
        .flags(ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();

    let active_launcher: Rc<RefCell<Option<LauncherWindow>>> = Rc::new(RefCell::new(None));

    app.connect_startup(|_| {
        let css = load_css_provider();
        if let Some(display) = gtk4::gdk::Display::default() {
            gtk4::style_context_add_provider_for_display(
                &display,
                &css,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
    });

    let launcher_slot = Rc::clone(&active_launcher);
    app.connect_command_line(move |app, cmd_line| {
        let argv: Vec<String> = cmd_line
            .arguments()
            .into_iter()
            .skip(1)
            .map(|os| os.to_string_lossy().into_owned())
            .collect();
        let (toggle, init_q) = match parse_cli_args(&argv) {
            Ok(CliCommand::LaunchGui {
                toggle,
                initial_query,
            }) => (toggle, initial_query),
            _ => (false, None),
        };

        let existing = launcher_slot.borrow().clone();
        if let Some(existing_win) = existing {
            if existing_win.window().is_visible() && toggle && init_q.is_none() {
                existing_win.window().close();
                return 0;
            }
            if let Some(q) = init_q {
                existing_win.set_query(&q);
            }
            existing_win.window().present();
            existing_win.focus_search();
            return 0;
        }

        let paths = QaPaths::live_default();
        let cfg = load_config(&paths).unwrap_or_default();
        let hist = load_history(&paths);

        let mut merged_favs = cfg.favorites.clone();
        for ca in &cfg.custom_actions {
            if ca.enabled && ca.favorite {
                merged_favs.insert(format!("custom.{}", ca.id));
            }
        }

        let cached_items = load_items_cache(&paths, &cfg);
        let had_cache = !cached_items.is_empty();

        let launcher = LauncherWindow::new_for_app(app, cached_items);
        launcher.set_light_theme(cfg.theme == ThemePreference::Light);
        launcher.set_favorites(merged_favs);
        launcher.set_recents(hist.to_boost_map());

        let fav_paths = paths.clone();
        launcher.set_favorite_toggle_handler(Rc::new(move |action_id, is_fav| {
            if let Ok(mut current) = load_config(&fav_paths) {
                if is_fav {
                    current.favorites.insert(action_id.to_string());
                } else {
                    current.favorites.remove(action_id);
                }
                let _ = save_config(&fav_paths, &current);
            }
        }));

        let active_cancel_token: Arc<Mutex<Option<WorkflowCancelToken>>> =
            Arc::new(Mutex::new(None));
        let cancel_slot_btn = Arc::clone(&active_cancel_token);
        launcher.set_cancel_running_handler(Rc::new(move || {
            if let Ok(guard) = cancel_slot_btn.lock() {
                if let Some(tok) = guard.as_ref() {
                    tok.cancel();
                }
            }
        }));

        let exec_paths = paths.clone();
        let cancel_slot_exec = Arc::clone(&active_cancel_token);
        launcher.set_activate_handler(Rc::new(move |item, confirmed, win| {
            if let ActionPayload::Workflow {
                workflow_id,
                script_path,
                args,
                timeout_secs,
                builtin,
                expected_sha256,
            } = &item.payload
            {
                if let Ok(mut guard) = cancel_slot_exec.lock() {
                    if let Some(prev) = guard.take() {
                        prev.cancel();
                    }
                }
                let Ok(cur_exe) = std::env::current_exe() else {
                    win.show_feedback(
                        "Workflow Failed",
                        "Cannot resolve current executable",
                        false,
                    );
                    return;
                };
                let precomp_opt = if *builtin {
                    exec_paths.precompiled_dir.as_deref()
                } else {
                    None
                };
                match spawn_cancellable_workflow_verified(
                    &cur_exe,
                    workflow_id,
                    script_path,
                    precomp_opt,
                    expected_sha256.as_deref(),
                    args,
                    *timeout_secs,
                ) {
                    Ok(handle) => {
                        let run_pgid = handle.pgid();
                        if let Ok(mut guard) = cancel_slot_exec.lock() {
                            *guard = Some(handle.cancel_token());
                        }
                        win.show_feedback(
                            &format!("Running '{}'…", item.title),
                            "Executing polyglot MukutistSh blocks in isolated process group…",
                            true,
                        );
                        if let Ok(updated_hist) = record_execution(&exec_paths, &item.id) {
                            win.set_recents(updated_hist.to_boost_map());
                        }
                        let title_owned = item.title.clone();
                        let cancel_slot_done = Arc::clone(&cancel_slot_exec);
                        std::thread::spawn(move || {
                            let res = handle.wait();
                            let replaced_by_newer = if let Ok(mut guard) = cancel_slot_done.lock() {
                                match guard.as_ref().map(WorkflowCancelToken::pgid) {
                                    Some(active_pgid) if active_pgid == run_pgid => {
                                        *guard = None;
                                        false
                                    }
                                    Some(_) => true,
                                    None => false,
                                }
                            } else {
                                false
                            };
                            gtk4::glib::MainContext::default().invoke(move || {
                                if replaced_by_newer {
                                    return;
                                }
                                MAIN_LAUNCHER_SLOT.with(|slot| {
                                    if let Some(ui) = slot.borrow().as_ref() {
                                        match res {
                                            Ok(ExecutionOutcome::CompletedWithOutput {
                                                output,
                                                ..
                                            }) => {
                                                ui.show_feedback(
                                                    &format!("Completed: {title_owned}"),
                                                    &output,
                                                    false,
                                                );
                                            }
                                            Ok(ExecutionOutcome::Cancelled { summary }) => {
                                                ui.show_feedback("Cancelled", &summary, false);
                                            }
                                            Ok(_) => {
                                                ui.show_feedback(
                                                    &format!("Completed: {title_owned}"),
                                                    "",
                                                    false,
                                                );
                                            }
                                            Err(err) => {
                                                ui.show_feedback(
                                                    "Workflow Failed",
                                                    &err.to_string(),
                                                    false,
                                                );
                                            }
                                        }
                                    }
                                });
                            });
                        });
                    }
                    Err(err) => {
                        win.show_feedback("Workflow Failed", &err.to_string(), false);
                    }
                }
                return;
            }

            match Dispatcher::execute_item(item, confirmed, false) {
                Ok(outcome) => {
                    if let Ok(updated_hist) = record_execution(&exec_paths, &item.id) {
                        win.set_recents(updated_hist.to_boost_map());
                    }
                    match outcome {
                        ExecutionOutcome::Launched { .. } => {
                            win.window().close();
                        }
                        ExecutionOutcome::OpenedSettingsPage { summary } => {
                            win.show_feedback("Opened Settings Page", &summary, false);
                            win.window().close();
                        }
                        ExecutionOutcome::AppliedDirectly { summary } => {
                            win.show_feedback("Setting Applied", &summary, false);
                        }
                        ExecutionOutcome::CompletedWithOutput { summary, output } => {
                            win.show_feedback(&summary, &output, false);
                        }
                        ExecutionOutcome::Cancelled { summary } => {
                            win.show_feedback("Cancelled", &summary, false);
                        }
                    }
                }
                Err(err) => {
                    win.show_feedback("Action Failed", &err.to_string(), false);
                }
            }
        }));
        if let Some(q) = init_q {
            launcher.set_query(&q);
        }
        spawn_background_provider_load(&launcher, paths, cfg, had_cache);
        let slot_cleanup = Rc::clone(&launcher_slot);
        let cancel_slot_close = Arc::clone(&active_cancel_token);
        launcher.window().connect_close_request(move |_| {
            if let Ok(mut guard) = cancel_slot_close.lock() {
                if let Some(prev) = guard.take() {
                    prev.cancel();
                }
            }
            slot_cleanup.borrow_mut().take();
            MAIN_LAUNCHER_SLOT.with(|s| {
                s.borrow_mut().take();
            });
            gtk4::glib::Propagation::Proceed
        });
        *launcher_slot.borrow_mut() = Some(launcher.clone());
        launcher.window().present();
        launcher.focus_search();
        0
    });

    let code = app.run();
    if code == gtk4::glib::ExitCode::SUCCESS {
        0
    } else {
        1
    }
}

const ITEMS_CACHE_FILE: &str = "items_v1.json";

fn load_items_cache(paths: &QaPaths, cfg: &AppConfig) -> Vec<ActionItem> {
    let Ok(Some((raw, _mode))) =
        read_regular_file_nofollow(&paths.cache_dir, ITEMS_CACHE_FILE, 4 * 1024 * 1024)
    else {
        return Vec::new();
    };
    let Ok(mut items) = serde_json::from_slice::<Vec<ActionItem>>(&raw) else {
        return Vec::new();
    };
    items.retain(|i| cfg.enabled_categories.contains(&i.category));
    items
}

fn save_items_cache(paths: &QaPaths, items: &[ActionItem]) {
    let Ok(bytes) = serde_json::to_vec(items) else {
        return;
    };
    if bytes.len() <= 4 * 1024 * 1024 {
        let _ = write_regular_file_atomic(&paths.cache_dir, ITEMS_CACHE_FILE, &bytes, 0o600, 0o700);
    }
}

pub fn collect_base_items(paths: &QaPaths, cfg: &AppConfig) -> Vec<crate::model::ActionItem> {
    let path_os = std::env::var_os("PATH");
    let path_index = PathExecutableIndex::build(path_os.as_deref());
    let probe = probe_live_session_with_index(&path_index);
    let mut all = build_system_actions(&probe);
    all.extend(build_quick_settings_actions(&probe));
    all.extend(build_custom_actions(&cfg.custom_actions, None));
    all.extend(discover_approved_workflows(paths, cfg, None));
    let dirs = default_xdg_application_dirs();
    let cur_desktop = std::env::var("XDG_CURRENT_DESKTOP").ok();
    all.extend(discover_applications_with_index(
        &dirs,
        cur_desktop.as_deref(),
        &path_index,
    ));
    all.retain(|item| cfg.enabled_categories.contains(&item.category));
    all
}

fn run_headless_search(query: &str, json: bool) -> i32 {
    let paths = QaPaths::live_default();
    let cfg = load_config(&paths).unwrap_or_default();
    let hist = load_history(&paths);

    let mut items = collect_base_items(&paths, &cfg);
    if cfg.enabled_categories.iter().any(|c| {
        matches!(
            c,
            crate::model::ActionCategory::File | crate::model::ActionCategory::Folder
        )
    }) {
        let mut files = scan_user_files_and_folders(&cfg.file_search, None);
        files.retain(|i| cfg.enabled_categories.contains(&i.category));
        items.extend(files);
    }

    let mut engine = SearchEngine::new();
    engine.set_favorites(cfg.favorites);
    engine.set_recents(hist.to_boost_map());
    engine.set_items(items);
    let results = engine.search(query, None, 25);
    if json {
        let out_items: Vec<&crate::model::ActionItem> = results.iter().map(|s| &s.item).collect();
        match serde_json::to_string_pretty(&out_items) {
            Ok(s) => {
                println!("{s}");
                0
            }
            Err(e) => {
                eprintln!("Error serializing search output: {e}");
                1
            }
        }
    } else {
        if results.is_empty() {
            println!("No matching actions for '{query}'.");
        } else {
            for r in &results {
                println!(
                    "[{}] {} - {}",
                    r.item.category.badge_label(),
                    r.item.title,
                    r.item.description
                );
            }
        }
        0
    }
}

thread_local! {
    static MAIN_LAUNCHER_SLOT: RefCell<Option<LauncherWindow>> = const { RefCell::new(None) };
}

fn spawn_background_provider_load(
    launcher: &LauncherWindow,
    paths: QaPaths,
    cfg: AppConfig,
    had_cache: bool,
) {
    MAIN_LAUNCHER_SLOT.with(|slot| {
        *slot.borrow_mut() = Some(launcher.clone());
    });

    std::thread::spawn(move || {
        let base_items = collect_base_items(&paths, &cfg);
        if !had_cache {
            let base_ui = base_items.clone();
            gtk4::glib::MainContext::default().invoke(move || {
                MAIN_LAUNCHER_SLOT.with(|slot| {
                    if let Some(ui) = slot.borrow().as_ref() {
                        ui.append_items_dedup(base_ui);
                    }
                });
            });
        }

        let mut all_fresh = base_items;
        if cfg.enabled_categories.iter().any(|c| {
            matches!(
                c,
                crate::model::ActionCategory::File | crate::model::ActionCategory::Folder
            )
        }) {
            let mut file_items = scan_user_files_and_folders(&cfg.file_search, None);
            file_items.retain(|i| cfg.enabled_categories.contains(&i.category));
            if !had_cache && !file_items.is_empty() {
                let files_ui = file_items.clone();
                gtk4::glib::MainContext::default().invoke(move || {
                    MAIN_LAUNCHER_SLOT.with(|slot| {
                        if let Some(ui) = slot.borrow().as_ref() {
                            ui.append_items_dedup(files_ui);
                        }
                    });
                });
            }
            all_fresh.extend(file_items);
        }

        save_items_cache(&paths, &all_fresh);

        if had_cache {
            gtk4::glib::MainContext::default().invoke(move || {
                MAIN_LAUNCHER_SLOT.with(|slot| {
                    if let Some(ui) = slot.borrow().as_ref() {
                        ui.set_items(all_fresh);
                    }
                });
            });
        }
    });
}
