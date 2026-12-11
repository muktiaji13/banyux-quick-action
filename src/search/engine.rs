// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use crate::model::{ActionCategory, ActionItem};
use crate::search::query::parse_query;
use crate::search::ranking::{
    score_precomputed, MatchTier, PrecomputedItem, RecentBoostMap, ScoredItem,
};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Default)]
pub struct SearchEngine {
    raw_items: Vec<ActionItem>,
    entries: Vec<PrecomputedItem>,
    favorites: BTreeSet<String>,
    recents: RecentBoostMap,
}

impl SearchEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_items(&mut self, items: Vec<ActionItem>) {
        self.entries = items
            .iter()
            .cloned()
            .map(PrecomputedItem::from_item)
            .collect();
        self.raw_items = items;
    }

    pub fn items(&self) -> &[ActionItem] {
        &self.raw_items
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
        self.entries.len()
    }

    pub fn search(
        &self,
        raw_query: &str,
        category_override: Option<ActionCategory>,
        limit: usize,
    ) -> Vec<ScoredItem> {
        if limit == 0 || self.entries.is_empty() {
            return Vec::new();
        }
        let parsed = parse_query(raw_query);
        let effective_cat = parsed.category_prefix.or(category_override);

        let use_semantic_groups = !parsed.tokens.is_empty() && effective_cat.is_none();
        let mut hits: Vec<(usize, u8, MatchTier, u32)> = Vec::with_capacity(64);
        for (idx, entry) in self.entries.iter().enumerate() {
            if effective_cat.is_some_and(|c| entry.item.category != c) {
                continue;
            }
            if let Some((tier, score)) =
                score_precomputed(entry, &parsed, &self.favorites, &self.recents)
            {
                let group = if use_semantic_groups {
                    semantic_group(&entry.item, tier)
                } else {
                    0
                };
                hits.push((idx, group, tier, score));
            }
        }

        hits.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| b.2.cmp(&a.2))
                .then_with(|| b.3.cmp(&a.3))
                .then_with(|| {
                    self.entries[a.0]
                        .item
                        .title
                        .cmp(&self.entries[b.0].item.title)
                })
                .then_with(|| self.entries[a.0].item.id.cmp(&self.entries[b.0].item.id))
        });

        hits.truncate(limit);
        hits.into_iter()
            .map(|(idx, _, tier, score)| ScoredItem {
                item: self.entries[idx].item.clone(),
                tier,
                score,
            })
            .collect()
    }
}

fn semantic_group(item: &ActionItem, tier: MatchTier) -> u8 {
    match item.category {
        ActionCategory::Folder => 3,
        ActionCategory::File => {
            if tier >= MatchTier::KeywordMatch {
                2
            } else {
                1
            }
        }
        _ => {
            if tier >= MatchTier::KeywordMatch {
                4
            } else {
                2
            }
        }
    }
}
