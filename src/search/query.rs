// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use crate::model::ActionCategory;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedQuery {
    pub category_prefix: Option<ActionCategory>,
    pub normalized: String,
    pub tokens: Vec<String>,
}

pub fn parse_query(raw: &str) -> ParsedQuery {
    let trimmed = raw.trim();
    let (category_prefix, remainder) = extract_category_prefix(trimmed);
    let tokens: Vec<String> = remainder
        .split_whitespace()
        .map(|t| t.to_ascii_lowercase())
        .filter(|t| !t.is_empty())
        .collect();
    let normalized = tokens.join(" ");
    ParsedQuery {
        category_prefix,
        normalized,
        tokens,
    }
}

fn extract_category_prefix(input: &str) -> (Option<ActionCategory>, &str) {
    let Some((prefix, rest)) = input.split_once(':') else {
        return (None, input);
    };
    if prefix.contains(char::is_whitespace) {
        return (None, input);
    }
    let cat = match prefix.to_ascii_lowercase().as_str() {
        "app" | "apps" => Some(ActionCategory::Application),
        "file" | "files" => Some(ActionCategory::File),
        "dir" | "dirs" | "folder" | "folders" => Some(ActionCategory::Folder),
        "sys" | "system" => Some(ActionCategory::System),
        "set" | "setting" | "settings" => Some(ActionCategory::Settings),
        "custom" | "cmd" => Some(ActionCategory::Custom),
        "wf" | "flow" | "workflow" | "workflows" | "mkti" => Some(ActionCategory::Workflow),
        _ => None,
    };
    match cat {
        Some(c) => (Some(c), rest.trim_start()),
        None => (None, input),
    }
}
