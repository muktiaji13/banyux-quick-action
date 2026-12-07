// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use crate::model::{ActionCategory, ActionItem};
use crate::search::query::parse_query;
use crate::search::ranking::{score_item, RecentBoostMap, ScoredItem};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Default)]
pub struct SearchEngine {
    items: Vec<ActionItem>,
    favorites: BTreeSet<String>,
    recents: RecentBoostMap,
}

impl SearchEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_items(&mut self, items: Vec<ActionItem>) {
        self.items = items;
    }

    pub fn items(&self) -> &[ActionItem] {
        &self.items
    }

    pub fn set_favorites(&mut self, favs: BTreeSet<String>) {
        self.favorites = favs;
    }

    pub fn favorites(&self) -> &BTreeSet<String> {
        &self.favorites
    }

    pub fn set_recents(&mut self, recents: RecentBoostMap) {
        self.recents = recents;
    }

    pub fn item_count(&self) -> usize {
        self.items.len()
    }

    pub fn search(
        &self,
        raw_query: &str,
        category_override: Option<ActionCategory>,
        limit: usize,
    ) -> Vec<ScoredItem> {
        if limit == 0 {
            return Vec::new();
        }
        let parsed = parse_query(raw_query);
        let effective_cat = parsed.category_prefix.or(category_override);

        let mut scored: Vec<ScoredItem> = self
            .items
            .iter()
            .filter(|item| effective_cat.is_none_or(|c| item.category == c))
            .filter_map(|item| score_item(item, &parsed, &self.favorites, &self.recents))
            .collect();

        scored.sort_by(|a, b| {
            b.tier
                .cmp(&a.tier)
                .then_with(|| b.score.cmp(&a.score))
                .then_with(|| a.item.title.cmp(&b.item.title))
                .then_with(|| a.item.id.cmp(&b.item.id))
        });

        scored.truncate(limit);
        scored
    }
}
