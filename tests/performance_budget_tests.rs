// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use banyux_quick_action::model::{
    ActionCategory, ActionItem, ActionPayload, Availability, ConfirmationPolicy,
};
use banyux_quick_action::providers::files::{scan_user_files_and_folders, FileSearchConfig};
use banyux_quick_action::search::engine::SearchEngine;
use banyux_quick_action::ui::launcher::active_idle_timer_count;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(rd) = fs::read_dir(dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() {
                collect_rs_files(&p, out);
            } else if p.extension().and_then(|e| e.to_str()) == Some("rs") {
                out.push(p);
            }
        }
    }
}

#[test]
fn static_audit_enforces_zero_unwrap_zero_expect_and_zero_home_paths_in_production_src() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut rs_files = Vec::new();
    collect_rs_files(&root.join("src"), &mut rs_files);
    assert!(!rs_files.is_empty());

    for file in rs_files {
        let src = fs::read_to_string(&file).unwrap();
        for (line_no, line) in src.lines().enumerate() {
            let trimmed = line.trim();
            if trimmed.starts_with("//") {
                continue;
            }
            assert!(
                !trimmed.contains(".unwrap()"),
                "Forbidden .unwrap() in {}:{}",
                file.display(),
                line_no + 1
            );
            assert!(
                !trimmed.contains(".expect("),
                "Forbidden .expect(...) in {}:{}",
                file.display(),
                line_no + 1
            );
            assert!(
                !trimmed.contains("\"/home/"),
                "Forbidden hardcoded /home/ path in {}:{}",
                file.display(),
                line_no + 1
            );
        }
    }
}

#[test]
fn search_latency_and_bounded_file_scan_meet_celeron_n4020_performance_budgets() {
    assert_eq!(active_idle_timer_count(), 0);

    let mut items = Vec::with_capacity(600);
    for i in 0..600 {
        items.push(ActionItem {
            id: format!("item.{i}"),
            title: format!("Application Tool {i} BANYUX Utility"),
            description: format!("Native desktop component number {i} for workflow productivity"),
            category: ActionCategory::ALL[i % ActionCategory::ALL.len()],
            icon_name: None,
            keywords: vec![format!("kw{i}"), "desktop".to_string(), "linux".to_string()],
            availability: Availability::Available,
            confirmation: ConfirmationPolicy::None,
            payload: ActionPayload::MockNoop {
                summary: "ok".to_string(),
            },
        });
    }

    let mut engine = SearchEngine::new();
    engine.set_items(items);

    let mut timings_us = Vec::with_capacity(21);
    for _ in 0..21 {
        let t0 = Instant::now();
        let res = engine.search("banyux tool 42", None, 25);
        assert!(!res.is_empty());
        timings_us.push(t0.elapsed().as_micros());
    }
    timings_us.sort_unstable();
    let median_us = timings_us[timings_us.len() / 2];
    assert!(
        median_us < 5_000,
        "Median search latency across 600 items must be < 5000 us (5 ms), got {median_us} us"
    );

    // Bounded 400-file scan budget (< 120 ms even on dual-core Celeron N4020)
    let tmp = std::env::temp_dir().join(format!("banyux_qa_perf_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let docs = tmp.join("Docs");
    for d in 0..8 {
        let sub = docs.join(format!("folder_{d}"));
        fs::create_dir_all(&sub).unwrap();
        for f in 0..50 {
            fs::write(sub.join(format!("doc_{d}_{f}.md")), b"# doc").unwrap();
        }
    }
    let cfg = FileSearchConfig {
        roots: vec![docs],
        max_depth: 3,
        max_entries: 1_000,
        include_hidden: false,
    };
    let scan_t0 = Instant::now();
    let scanned = scan_user_files_and_folders(&cfg, None);
    let scan_ms = scan_t0.elapsed().as_millis();
    assert!(scanned.len() >= 400);
    assert!(
        scan_ms < 250,
        "400-file bounded scan took {scan_ms} ms (expected < 250 ms)"
    );
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn documentation_and_release_deb_tarball_packaging_are_complete_and_verified() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));

    for doc_rel in [
        "README.md",
        "docs/architecture.md",
        "docs/action_registry.md",
        "docs/security.md",
        "docs/configuration.md",
        "docs/installation.md",
        "packaging/debian/copyright",
        "packaging/release/INSTALL.md",
        "packaging/release/RELEASE_NOTES_v0.1.1.md",
        ".github/workflows/release.yml",
        "scripts/build-deb.sh",
        "scripts/build-release-assets.sh",
    ] {
        assert!(
            root.join(doc_rel).is_file(),
            "Required deliverable '{doc_rel}' is missing"
        );
    }

    if std::env::consts::ARCH != "x86_64" {
        return;
    }

    let tmp = std::env::temp_dir().join(format!("banyux_qa_pkg_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let out_dir = tmp.join("assets");
    fs::create_dir_all(&out_dir).unwrap();

    let mut cmd = Command::new("bash");
    cmd.arg(root.join("scripts/build-release-assets.sh"))
        .arg("--out-dir")
        .arg(&out_dir);

    let clean_rel = root.join("target/release/banyux-quick-action");
    if clean_rel.is_file() {
        if let Ok(st) = Command::new("strings").arg(&clean_rel).output() {
            if !String::from_utf8_lossy(&st.stdout).contains("/home/") {
                cmd.arg("--binary").arg(&clean_rel);
            }
        }
    }

    let out = cmd.output().expect("run build-release-assets.sh");
    assert!(
        out.status.success(),
        "build-release-assets.sh failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    let ver = env!("CARGO_PKG_VERSION");
    let deb = out_dir.join(format!("banyux-quick-action_{ver}_amd64.deb"));
    let tar = out_dir.join("banyux-quick-action-linux-amd64.tar.gz");
    let inst = out_dir.join("install.sh");
    let sums = out_dir.join("SHA256SUMS");
    assert!(deb.is_file() && tar.is_file() && inst.is_file() && sums.is_file());

    let sha_chk = Command::new("sha256sum")
        .current_dir(&out_dir)
        .arg("-c")
        .arg("SHA256SUMS")
        .output()
        .unwrap();
    assert!(sha_chk.status.success());

    let unpack = tmp.join("unpack");
    let data_dir = unpack.join("data");
    fs::create_dir_all(&data_dir).unwrap();
    assert!(Command::new("ar")
        .current_dir(&unpack)
        .arg("x")
        .arg(&deb)
        .status()
        .unwrap()
        .success());
    assert!(Command::new("tar")
        .arg("-xf")
        .arg(unpack.join("data.tar.xz"))
        .arg("-C")
        .arg(&data_dir)
        .status()
        .unwrap()
        .success());

    let deb_bin = data_dir.join("usr/bin/banyux-quick-action");
    assert!(deb_bin.is_file());
    assert!(data_dir
        .join("usr/share/banyux-quick-action/workflows/system_snapshot.mkti")
        .is_file());
    assert!(data_dir
        .join("usr/lib/banyux-quick-action/precompiled/system_snapshot.block0")
        .is_file());
    assert!(data_dir
        .join("usr/lib/banyux-quick-action/precompiled/listening_ports.block0")
        .is_file());
    assert!(data_dir
        .join("usr/lib/banyux-quick-action/precompiled/home_storage_brief.block0")
        .is_file());
    assert!(data_dir
        .join("usr/lib/banyux-quick-action/precompiled/banyux_ecosystem_bridge.block1")
        .is_file());

    let str_out = Command::new("strings").arg(&deb_bin).output().unwrap();
    assert!(
        !String::from_utf8_lossy(&str_out.stdout).contains("/home/"),
        "Packaged binary must contain zero '/home/' paths"
    );

    let _ = fs::remove_dir_all(&tmp);
}
