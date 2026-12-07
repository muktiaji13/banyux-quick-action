// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub type ActionId = String;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionCategory {
    Application,
    File,
    Folder,
    System,
    Settings,
    Custom,
    Workflow,
}

impl ActionCategory {
    pub const ALL: [ActionCategory; 7] = [
        Self::Application,
        Self::File,
        Self::Folder,
        Self::System,
        Self::Settings,
        Self::Custom,
        Self::Workflow,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Application => "Apps",
            Self::File => "Files",
            Self::Folder => "Folders",
            Self::System => "System",
            Self::Settings => "Settings",
            Self::Custom => "Custom",
            Self::Workflow => "Workflows",
        }
    }

    pub fn badge_label(self) -> &'static str {
        match self {
            Self::Application => "App",
            Self::File => "File",
            Self::Folder => "Folder",
            Self::System => "System",
            Self::Settings => "Settings",
            Self::Custom => "Custom",
            Self::Workflow => "Workflow",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Availability {
    Available,
    Unavailable { reason: String },
}

impl Availability {
    pub fn is_available(&self) -> bool {
        matches!(self, Self::Available)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "policy", rename_all = "snake_case")]
pub enum ConfirmationPolicy {
    None,
    Required { warning: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ActionPayload {
    DesktopApp {
        desktop_id: String,
        program: String,
        args: Vec<String>,
        working_dir: Option<PathBuf>,
        terminal: bool,
    },
    OpenFile {
        path: PathBuf,
    },
    OpenFolder {
        path: PathBuf,
    },
    DirectCommand {
        program: String,
        args: Vec<String>,
        working_dir: Option<PathBuf>,
        outcome_kind: DirectOutcomeKind,
    },
    Workflow {
        workflow_id: String,
        script_path: PathBuf,
        args: Vec<String>,
        timeout_secs: u64,
        builtin: bool,
        #[serde(default)]
        expected_sha256: Option<String>,
    },
    MockNoop {
        summary: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DirectOutcomeKind {
    LaunchedDetached,
    AppliedDirectly,
    OpenedSettingsPage,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionItem {
    pub id: ActionId,
    pub title: String,
    pub description: String,
    pub category: ActionCategory,
    pub icon_name: Option<String>,
    pub keywords: Vec<String>,
    pub availability: Availability,
    pub confirmation: ConfirmationPolicy,
    pub payload: ActionPayload,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum ExecutionOutcome {
    Launched { summary: String },
    AppliedDirectly { summary: String },
    OpenedSettingsPage { summary: String },
    CompletedWithOutput { summary: String, output: String },
    Cancelled { summary: String },
}
