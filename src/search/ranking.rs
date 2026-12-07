// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use crate::model::{ActionCategory, ActionItem};
use crate::search::query::ParsedQuery;
use std::collections::{BTreeMap, BTreeSet};

pub type RecentBoostMap = BTreeMap<String, u32>;

#[derive(Debug, Clone)]
pub struct PrecomputedItem {
    pub item: ActionItem,
    pub title_lc: String,
    pub desc_lc: String,
    pub kw_lc: Vec<String>,
}

impl PrecomputedItem {
    pub fn from_item(item: ActionItem) -> Self {
        let title_lc = item.title.to_ascii_lowercase();
        let desc_lc = item.description.to_ascii_lowercase();
        let kw_lc = item
            .keywords
            .iter()
            .map(|k| k.to_ascii_lowercase())
            .collect();
        Self {
            item,
            title_lc,
            desc_lc,
            kw_lc,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MatchTier {
    EmptyBrowse,
    DescriptionMatch,
    KeywordMatch,
    SubstringTitle,
    WordBoundaryTitle,
    PrefixTitle,
    ExactTitle,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoredItem {
    pub item: ActionItem,
    pub tier: MatchTier,
    pub score: u32,
}

pub fn score_precomputed(
    entry: &PrecomputedItem,
    query: &ParsedQuery,
    favs: &BTreeSet<String>,
    recents: &RecentBoostMap,
) -> Option<(MatchTier, u32)> {
    let item = &entry.item;
    let fav_bonus: u32 = if favs.contains(&item.id) { 500 } else { 0 };
    let recent_bonus: u32 = recents.get(&item.id).copied().unwrap_or(0).min(300);
    let avail_bonus: u32 = if item.availability.is_available() {
        20
    } else {
        0
    };

    if query.tokens.is_empty() {
        let cat_browse_bonus: u32 = match item.category {
            ActionCategory::Application | ActionCategory::Workflow | ActionCategory::Custom => 15,
            ActionCategory::System | ActionCategory::Settings => 10,
            ActionCategory::File | ActionCategory::Folder => 0,
        };
        let base = 100u32
            .saturating_add(fav_bonus)
            .saturating_add(recent_bonus)
            .saturating_add(avail_bonus)
            .saturating_add(cat_browse_bonus);
        return Some((MatchTier::EmptyBrowse, base));
    }

    let title_lc = entry.title_lc.as_str();
    let desc_lc = entry.desc_lc.as_str();
    let kw_lc = &entry.kw_lc;

    for tok in &query.tokens {
        let t = tok.as_str();
        if !title_lc.contains(t) && !kw_lc.iter().any(|k| k.contains(t)) && !desc_lc.contains(t) {
            return None;
        }
    }

    let full_q = query.normalized.as_str();
    let (tier, tier_base) = if title_lc == full_q {
        (MatchTier::ExactTitle, 10_000u32)
    } else if title_lc.starts_with(full_q) {
        let len_bonus = 80u32.saturating_sub((title_lc.len().saturating_sub(full_q.len())) as u32);
        (MatchTier::PrefixTitle, 8_000u32.saturating_add(len_bonus))
    } else if matches_word_boundary(title_lc, full_q)
        || (query.tokens.len() > 1
            && query
                .tokens
                .iter()
                .all(|t| matches_word_boundary(title_lc, t)))
    {
        (MatchTier::WordBoundaryTitle, 6_000u32)
    } else if title_lc.contains(full_q)
        || query.tokens.iter().all(|t| title_lc.contains(t.as_str()))
    {
        (MatchTier::SubstringTitle, 4_500u32)
    } else if kw_lc.iter().any(|k| k == full_q || k.starts_with(full_q))
        || query
            .tokens
            .iter()
            .all(|t| kw_lc.iter().any(|k| k.contains(t.as_str())) || title_lc.contains(t.as_str()))
    {
        let exact_kw = if kw_lc.iter().any(|k| k == full_q) {
            150
        } else {
            0
        };
        (MatchTier::KeywordMatch, 3_000u32.saturating_add(exact_kw))
    } else {
        (MatchTier::DescriptionMatch, 1_500u32)
    };

    let total_score = tier_base
        .saturating_add(fav_bonus)
        .saturating_add(recent_bonus)
        .saturating_add(avail_bonus);

    Some((tier, total_score))
}

pub fn score_item(
    item: &ActionItem,
    query: &ParsedQuery,
    favs: &BTreeSet<String>,
    recents: &RecentBoostMap,
) -> Option<ScoredItem> {
    let pre = PrecomputedItem::from_item(item.clone());
    let (tier, score) = score_precomputed(&pre, query, favs, recents)?;
    Some(ScoredItem {
        item: pre.item,
        tier,
        score,
    })
}

fn matches_word_boundary(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    for (idx, _) in haystack.match_indices(needle) {
        if idx == 0 {
            return true;
        }
        if let Some(prev_ch) = haystack[..idx].chars().next_back() {
            if !prev_ch.is_ascii_alphanumeric() {
                return true;
            }
        }
    }
    false
}
