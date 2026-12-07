// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use crate::error::QaError;
use std::path::Path;

/// Tokenize and expand a FreeDesktop `Exec=` line into `(program, args)` with zero shell usage.
pub fn parse_desktop_exec(
    exec_raw: &str,
    name: &str,
    icon: Option<&str>,
    desktop_path: &Path,
) -> Result<(String, Vec<String>), QaError> {
    if exec_raw.chars().any(char::is_control) {
        return Err(QaError::Validation(
            "Desktop Exec= contains forbidden control characters".to_string(),
        ));
    }

    let raw_tokens = tokenize_exec(exec_raw)?;
    if raw_tokens.is_empty() {
        return Err(QaError::Validation("Empty Desktop Exec= field".to_string()));
    }

    let mut expanded: Vec<String> = Vec::with_capacity(raw_tokens.len() + 2);
    for (idx, tok) in raw_tokens.iter().enumerate() {
        if idx == 0 {
            let prog = expand_token_codes(tok, name, desktop_path)?;
            if prog.is_empty() {
                return Err(QaError::Validation(
                    "Desktop Exec= resolved to empty program".to_string(),
                ));
            }
            expanded.push(prog);
            continue;
        }

        match tok.as_str() {
            // Standalone file/URI/deprecated placeholders vanish when launching an app without file args
            "%f" | "%F" | "%u" | "%U" | "%d" | "%D" | "%n" | "%N" | "%v" | "%m" => continue,
            "%i" => {
                if let Some(ic) = icon {
                    if !ic.trim().is_empty() {
                        expanded.push("--icon".to_string());
                        expanded.push(ic.trim().to_string());
                    }
                }
            }
            "%c" => {
                expanded.push(name.to_string());
            }
            "%k" => {
                expanded.push(desktop_path.to_string_lossy().into_owned());
            }
            other => {
                let val = expand_token_codes(other, name, desktop_path)?;
                if !val.is_empty() || other == "\"\"" {
                    expanded.push(val);
                }
            }
        }
    }

    let mut iter = expanded.into_iter();
    let Some(program) = iter.next() else {
        return Err(QaError::Validation("Missing program in Exec=".to_string()));
    };
    if program.contains('\0') {
        return Err(QaError::SafetyViolation(
            "Program contains NUL byte".to_string(),
        ));
    }
    let args: Vec<String> = iter.collect();
    Ok((program, args))
}

fn tokenize_exec(input: &str) -> Result<Vec<String>, QaError> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut in_token = false;
    let mut quote: Option<char> = None;
    let mut chars = input.chars().peekable();

    while let Some(ch) = chars.next() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            } else if ch == '\\' && q == '"' {
                if let Some(escaped) = chars.next() {
                    cur.push(escaped);
                } else {
                    return Err(QaError::Validation(
                        "Trailing backslash inside double quotes in Exec=".to_string(),
                    ));
                }
            } else {
                cur.push(ch);
            }
        } else {
            match ch {
                '"' | '\'' => {
                    in_token = true;
                    quote = Some(ch);
                }
                '\\' => {
                    in_token = true;
                    if let Some(escaped) = chars.next() {
                        cur.push(escaped);
                    } else {
                        return Err(QaError::Validation(
                            "Trailing backslash in Exec=".to_string(),
                        ));
                    }
                }
                c if c.is_whitespace() => {
                    if in_token {
                        tokens.push(std::mem::take(&mut cur));
                        in_token = false;
                    }
                }
                c => {
                    in_token = true;
                    cur.push(c);
                }
            }
        }
    }

    if quote.is_some() {
        return Err(QaError::Validation(
            "Unclosed quote in Desktop Exec=".to_string(),
        ));
    }
    if in_token {
        tokens.push(cur);
    }
    Ok(tokens)
}

fn expand_token_codes(tok: &str, name: &str, desktop_path: &Path) -> Result<String, QaError> {
    let mut out = String::with_capacity(tok.len());
    let mut chars = tok.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '%' {
            match chars.next() {
                Some('%') => out.push('%'),
                Some('c') => out.push_str(name),
                Some('k') => out.push_str(&desktop_path.to_string_lossy()),
                Some('f' | 'F' | 'u' | 'U' | 'd' | 'D' | 'n' | 'N' | 'v' | 'm' | 'i') => {}
                Some(other) => {
                    return Err(QaError::Validation(format!(
                        "Unknown Desktop Exec field code '%{other}'"
                    )));
                }
                None => {
                    return Err(QaError::Validation(
                        "Dangling '%' at end of Exec= token".to_string(),
                    ));
                }
            }
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}
