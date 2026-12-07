// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QaError {
    Io(String),
    NotFound(String),
    PermissionDenied(String),
    SafetyViolation(String),
    Validation(String),
    ConfirmationRequired(String),
    Unsupported(String),
    ExecutionFailed(String),
    Cancelled(String),
}

impl fmt::Display for QaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(m) => write!(f, "I/O error: {m}"),
            Self::NotFound(m) => write!(f, "Not found: {m}"),
            Self::PermissionDenied(m) => write!(f, "Permission denied: {m}"),
            Self::SafetyViolation(m) => write!(f, "Safety violation: {m}"),
            Self::Validation(m) => write!(f, "Validation error: {m}"),
            Self::ConfirmationRequired(m) => write!(f, "Confirmation required: {m}"),
            Self::Unsupported(m) => write!(f, "Unsupported: {m}"),
            Self::ExecutionFailed(m) => write!(f, "Execution failed: {m}"),
            Self::Cancelled(m) => write!(f, "Cancelled: {m}"),
        }
    }
}

impl std::error::Error for QaError {}
