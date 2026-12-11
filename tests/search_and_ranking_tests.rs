// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use banyux_quick_action::model::{
    ActionCategory, ActionItem, ActionPayload, Availability, ConfirmationPolicy,
};
use banyux_quick_action::search::engine::SearchEngine;
use banyux_quick_action::search::query::parse_query;
use banyux_quick_action::search::ranking::{MatchTier, RecentBoostMap};
use std::collections::BTreeSet;

fn mk_item(
    id: &str,
    title: &str,
    desc: &str,
    cat: ActionCategory,
    keywords: &[&str],
) -> ActionItem {
    ActionItem {
        id: id.to_string(),
        title: title.to_string(),
        description: desc.to_string(),
        category: cat,
        icon_name: None,
        keywords: keywords.iter().map(|s| (*s).to_string()).collect(),
        availability: Availability::Available,
        confirmation: ConfirmationPolicy::None,
        payload: ActionPayload::MockNoop {
            summary: title.to_string(),
        },
    }
}

#[test]
fn query_parser_extracts_category_prefixes_and_normalized_tokens() {
    let q = parse_query("  app:  Firefox   Web  ");
    assert_eq!(q.category_prefix, Some(ActionCategory::Application));
    assert_eq!(q.normalized, "firefox web");
    assert_eq!(q.tokens, vec!["firefox".to_string(), "web".to_string()]);

    assert_eq!(
        parse_query("wf:ports").category_prefix,
        Some(ActionCategory::Workflow)
    );
    assert_eq!(
        parse_query("dir:projects").category_prefix,
        Some(ActionCategory::Folder)
    );
    assert_eq!(
        parse_query("file:readme").category_prefix,
        Some(ActionCategory::File)
    );
    assert_eq!(
        parse_query("sys:reboot").category_prefix,
        Some(ActionCategory::System)
    );
    assert_eq!(
        parse_query("set:power").category_prefix,
        Some(ActionCategory::Settings)
    );
    assert_eq!(
        parse_query("custom:dev").category_prefix,
        Some(ActionCategory::Custom)
    );
}

#[test]
fn deterministic_ranking_orders_exact_prefix_word_boundary_keyword_and_description() {
    let mut engine = SearchEngine::new();
    engine.set_items(vec![
        mk_item(
            "desc",
            "System Monitor",
            "Open a terminal-like process view",
            ActionCategory::Application,
            &["proc"],
        ),
        mk_item(
            "kw",
            "GNOME Console",
            "Command line window",
            ActionCategory::Application,
            &["terminal", "shell"],
        ),
        mk_item(
            "sub",
            "XTerminalEmulator",
            "Legacy wrapper",
            ActionCategory::Application,
            &[],
        ),
        mk_item(
            "wb",
            "BANYUX Terminal",
            "Native OS shell",
            ActionCategory::Application,
            &[],
        ),
        mk_item(
            "pref",
            "Terminal Preferences",
            "Configure colors",
            ActionCategory::Settings,
            &[],
        ),
        mk_item(
            "exact",
            "Terminal",
            "Standard desktop shell",
            ActionCategory::Application,
            &[],
        ),
    ]);

    let results = engine.search("terminal", None, 10);
    let ids: Vec<&str> = results.iter().map(|r| r.item.id.as_str()).collect();
    assert_eq!(ids, vec!["exact", "pref", "wb", "sub", "kw", "desc"]);
    assert_eq!(results[0].tier, MatchTier::ExactTitle);
    assert_eq!(results[1].tier, MatchTier::PrefixTitle);
    assert_eq!(results[2].tier, MatchTier::WordBoundaryTitle);
    assert_eq!(results[3].tier, MatchTier::SubstringTitle);
    assert_eq!(results[4].tier, MatchTier::KeywordMatch);
    assert_eq!(results[5].tier, MatchTier::DescriptionMatch);
}

#[test]
fn favorites_and_recent_usage_boost_ties_and_empty_query_ordering() {
    let mut engine = SearchEngine::new();
    engine.set_items(vec![
        mk_item(
            "a",
            "Alpha Tool",
            "Tool A",
            ActionCategory::Application,
            &[],
        ),
        mk_item(
            "b",
            "Alpha Browser",
            "Tool B",
            ActionCategory::Application,
            &[],
        ),
        mk_item(
            "c",
            "Alpha Editor",
            "Tool C",
            ActionCategory::Application,
            &[],
        ),
    ]);

    let mut favs = BTreeSet::new();
    favs.insert("c".to_string());
    engine.set_favorites(favs);

    let mut recents = RecentBoostMap::new();
    recents.insert("b".to_string(), 25);
    engine.set_recents(recents);

    // Empty query puts favorite 'c' first, then recent 'b', then 'a'
    let browse = engine.search("", None, 10);
    let browse_ids: Vec<&str> = browse.iter().map(|r| r.item.id.as_str()).collect();
    assert_eq!(browse_ids, vec!["c", "b", "a"]);

    // Prefix tie on "alpha" also boosts favorite 'c' and recent 'b' ahead of 'a'
    let tied = engine.search("alpha", None, 10);
    let tied_ids: Vec<&str> = tied.iter().map(|r| r.item.id.as_str()).collect();
    assert_eq!(tied_ids, vec!["c", "b", "a"]);
}

#[test]
fn relevant_apps_rank_ahead_of_folders_and_nested_files() {
    let mut engine = SearchEngine::new();
    engine.set_items(vec![
        mk_item(
            "unrelated_app",
            "GIMP Image Editor",
            "Create and edit graphics",
            ActionCategory::Application,
            &["photo", "graphics"],
        ),
        mk_item(
            "nested_file",
            "index.html",
            "Source / Config · ~/Projects/browser/index.html",
            ActionCategory::File,
            &["html"],
        ),
        mk_item(
            "folder_browser",
            "browser",
            "Folder · ~/Projects/browser",
            ActionCategory::Folder,
            &["folder"],
        ),
        mk_item(
            "app_firefox",
            "Firefox",
            "Browse the World Wide Web",
            ActionCategory::Application,
            &["browser", "webbrowser", "firefox"],
        ),
        mk_item(
            "app_banyux_browser",
            "BANYUX Browser",
            "Desktop web browser",
            ActionCategory::Application,
            &["banyux-browser", "browser"],
        ),
        mk_item(
            "weak_desc_app",
            "Markdown Viewer",
            "Can export pages for viewing in a browser",
            ActionCategory::Application,
            &["markdown", "viewer"],
        ),
    ]);

    let results = engine.search("browser", None, 10);
    let ids: Vec<&str> = results.iter().map(|r| r.item.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "app_banyux_browser",
            "app_firefox",
            "folder_browser",
            "weak_desc_app",
            "nested_file",
        ]
    );
}
