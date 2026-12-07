// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use crate::config::QaPaths;
use crate::error::QaError;
use crate::fs_safe::{read_regular_file_nofollow, sanitize_text, write_regular_file_atomic};
use crate::search::ranking::RecentBoostMap;
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

pub const HISTORY_SCHEMA_VERSION: u32 = 1;
pub const MAX_HISTORY_ENTRIES: usize = 50;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentEntry {
    pub action_id: String,
    pub last_used_unix_secs: u64,
    pub run_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsageHistory {
    pub schema_version: u32,
    pub entries: Vec<RecentEntry>,
}

impl Default for UsageHistory {
    fn default() -> Self {
        Self {
            schema_version: HISTORY_SCHEMA_VERSION,
            entries: Vec::new(),
        }
    }
}

impl UsageHistory {
    pub fn to_boost_map(&self) -> RecentBoostMap {
        let mut map = RecentBoostMap::new();
        for (idx, entry) in self.entries.iter().take(MAX_HISTORY_ENTRIES).enumerate() {
            let recency_points = (MAX_HISTORY_ENTRIES.saturating_sub(idx) as u32).saturating_mul(3);
            let freq_points = entry.run_count.min(30).saturating_mul(4);
            map.insert(
                entry.action_id.clone(),
                recency_points.saturating_add(freq_points).min(280),
            );
        }
        map
    }
}

pub fn load_history(paths: &QaPaths) -> UsageHistory {
    let Ok(Some((bytes, _))) = read_regular_file_nofollow(&paths.data_dir, "history.json", 262_144)
    else {
        return UsageHistory::default();
    };
    serde_json::from_slice::<UsageHistory>(&bytes).unwrap_or_default()
}

pub fn record_execution(paths: &QaPaths, action_id: &str) -> Result<UsageHistory, QaError> {
    let cleaned_id = sanitize_text(action_id);
    if cleaned_id.is_empty() {
        return Err(QaError::Validation("Empty action_id rejected".to_string()));
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let mut hist = load_history(paths);
    hist.schema_version = HISTORY_SCHEMA_VERSION;

    let prev_count = hist
        .entries
        .iter()
        .find(|e| e.action_id == cleaned_id)
        .map(|e| e.run_count)
        .unwrap_or(0);
    hist.entries.retain(|e| e.action_id != cleaned_id);
    hist.entries.insert(
        0,
        RecentEntry {
            action_id: cleaned_id,
            last_used_unix_secs: now,
            run_count: prev_count.saturating_add(1),
        },
    );
    hist.entries.truncate(MAX_HISTORY_ENTRIES);

    let mut payload = serde_json::to_vec_pretty(&hist)
        .map_err(|e| QaError::Validation(format!("Failed serializing history.json: {e}")))?;
    payload.push(b'\n');
    write_regular_file_atomic(&paths.data_dir, "history.json", &payload, 0o600, 0o700)?;
    Ok(hist)
}
