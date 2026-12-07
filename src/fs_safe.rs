// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukutist

use crate::error::QaError;
use std::ffi::{CString, OsStr};
use std::fs::File;
use std::io::{Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::io::FromRawFd;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TMP_NONCE: AtomicU64 = AtomicU64::new(1);

#[derive(Debug)]
pub struct OwnedFd(pub libc::c_int);

impl Drop for OwnedFd {
    fn drop(&mut self) {
        if self.0 >= 0 {
            // SAFETY: `self.0` is an owned file descriptor closed once on drop.
            unsafe {
                let _ = libc::close(self.0);
            }
        }
    }
}

pub fn sanitize_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut last_space = false;
    for ch in input.chars() {
        if matches!(
            ch,
            '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{200E}' | '\u{200F}'
        ) {
            continue;
        }
        if ch.is_control() {
            if matches!(ch, '\n' | '\r' | '\t') && !last_space && !out.is_empty() {
                out.push(' ');
                last_space = true;
            }
            continue;
        }
        last_space = ch == ' ';
        out.push(ch);
    }
    out.trim().to_string()
}

pub fn validate_single_filename(name: &str) -> Result<(), QaError> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\0')
        || name.chars().any(char::is_control)
    {
        return Err(QaError::SafetyViolation(format!(
            "Unsafe filename '{}' rejected",
            sanitize_text(name)
        )));
    }
    Ok(())
}

fn split_validated_abs_segments(path: &Path) -> Result<Vec<Vec<u8>>, QaError> {
    let mut bytes = path.as_os_str().as_bytes();
    if bytes.is_empty() || bytes.contains(&0) {
        return Err(QaError::SafetyViolation(
            "Empty or NUL-containing path rejected".to_string(),
        ));
    }
    if bytes[0] != b'/' {
        return Err(QaError::SafetyViolation(format!(
            "Non-absolute path '{}' rejected",
            sanitize_text(&path.display().to_string())
        )));
    }
    while bytes.len() > 1 && bytes.last() == Some(&b'/') {
        bytes = &bytes[..bytes.len() - 1];
    }
    if bytes == b"/" {
        return Ok(Vec::new());
    }
    let mut segments = Vec::new();
    for seg in bytes[1..].split(|&b| b == b'/') {
        if seg.is_empty() || seg == b"." || seg == b".." {
            return Err(QaError::SafetyViolation(format!(
                "Unsafe dot or empty segment rejected in '{}'",
                sanitize_text(&path.display().to_string())
            )));
        }
        segments.push(seg.to_vec());
    }
    Ok(segments)
}

pub fn strip_trailing_slashes_path(path: &Path) -> Result<PathBuf, QaError> {
    let segments = split_validated_abs_segments(path)?;
    if segments.is_empty() {
        return Ok(PathBuf::from("/"));
    }
    let mut out = PathBuf::from("/");
    for seg in &segments {
        out.push(OsStr::from_bytes(seg));
    }
    Ok(out)
}

pub fn open_dir_nofollow(dir: &Path) -> Result<OwnedFd, QaError> {
    let segments = split_validated_abs_segments(dir)?;
    let root_c = CString::new("/").map_err(|_| QaError::Io("Root CString failed".to_string()))?;
    // SAFETY: Opening `/` with `O_RDONLY | O_DIRECTORY | O_CLOEXEC`.
    let root_raw = unsafe {
        libc::open(
            root_c.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_CLOEXEC,
        )
    };
    if root_raw < 0 {
        return Err(QaError::Io(format!(
            "Failed opening '/': {}",
            std::io::Error::last_os_error()
        )));
    }
    let mut cur_fd = OwnedFd(root_raw);
    let mut visited = PathBuf::from("/");

    for seg in &segments {
        visited.push(OsStr::from_bytes(seg));
        let seg_c = CString::new(seg.as_slice())
            .map_err(|_| QaError::SafetyViolation("Path segment contains NUL".to_string()))?;
        // SAFETY: `cur_fd.0` is an open directory FD; `O_NOFOLLOW | O_DIRECTORY` blocks symlinks at every hop.
        let next_raw = unsafe {
            libc::openat(
                cur_fd.0,
                seg_c.as_ptr(),
                libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
            )
        };
        if next_raw < 0 {
            let err = std::io::Error::last_os_error();
            let raw_os = err.raw_os_error();
            if raw_os == Some(libc::ELOOP) || raw_os == Some(libc::ENOTDIR) {
                return Err(QaError::SafetyViolation(format!(
                    "Symlink or non-directory component rejected at '{}'",
                    sanitize_text(&visited.display().to_string())
                )));
            }
            if raw_os == Some(libc::ENOENT) {
                return Err(QaError::NotFound(format!(
                    "Directory does not exist: '{}'",
                    sanitize_text(&visited.display().to_string())
                )));
            }
            if err.kind() == std::io::ErrorKind::PermissionDenied {
                return Err(QaError::PermissionDenied(format!(
                    "Permission denied opening '{}'",
                    sanitize_text(&visited.display().to_string())
                )));
            }
            return Err(QaError::Io(format!(
                "Cannot open directory '{}': {}",
                sanitize_text(&visited.display().to_string()),
                err
            )));
        }
        cur_fd = OwnedFd(next_raw);
    }
    Ok(cur_fd)
}

pub fn ensure_safe_dir_chain(dir: &Path, dir_mode: u32) -> Result<OwnedFd, QaError> {
    let segments = split_validated_abs_segments(dir)?;
    let root_c = CString::new("/").map_err(|_| QaError::Io("Root CString failed".to_string()))?;
    // SAFETY: Opening `/`.
    let root_raw = unsafe {
        libc::open(
            root_c.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_CLOEXEC,
        )
    };
    if root_raw < 0 {
        return Err(QaError::Io(format!(
            "Failed opening '/': {}",
            std::io::Error::last_os_error()
        )));
    }
    let mut cur_fd = OwnedFd(root_raw);
    let mut visited = PathBuf::from("/");

    for seg in &segments {
        visited.push(OsStr::from_bytes(seg));
        let seg_c = CString::new(seg.as_slice())
            .map_err(|_| QaError::SafetyViolation("Directory segment contains NUL".to_string()))?;
        // SAFETY: `mkdirat` creates directory if absent without following symlinks.
        let mk_rc = unsafe { libc::mkdirat(cur_fd.0, seg_c.as_ptr(), dir_mode as libc::mode_t) };
        let created_now = mk_rc == 0;
        if mk_rc != 0 {
            let err = std::io::Error::last_os_error();
            if err.raw_os_error() != Some(libc::EEXIST) {
                if err.kind() == std::io::ErrorKind::PermissionDenied {
                    return Err(QaError::PermissionDenied(format!(
                        "Permission denied creating directory '{}'",
                        sanitize_text(&visited.display().to_string())
                    )));
                }
                return Err(QaError::Io(format!(
                    "Failed creating directory '{}': {}",
                    sanitize_text(&visited.display().to_string()),
                    err
                )));
            }
        }
        // SAFETY: `openat` with `O_NOFOLLOW | O_DIRECTORY` verifies directory without following symlinks.
        let next_raw = unsafe {
            libc::openat(
                cur_fd.0,
                seg_c.as_ptr(),
                libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
            )
        };
        if next_raw < 0 {
            let err = std::io::Error::last_os_error();
            let raw_os = err.raw_os_error();
            if raw_os == Some(libc::ELOOP) || raw_os == Some(libc::ENOTDIR) {
                return Err(QaError::SafetyViolation(format!(
                    "Refusing symlink or non-directory component '{}'",
                    sanitize_text(&visited.display().to_string())
                )));
            }
            if err.kind() == std::io::ErrorKind::PermissionDenied {
                return Err(QaError::PermissionDenied(format!(
                    "Permission denied entering '{}'",
                    sanitize_text(&visited.display().to_string())
                )));
            }
            return Err(QaError::Io(format!(
                "Cannot enter directory '{}': {}",
                sanitize_text(&visited.display().to_string()),
                err
            )));
        }
        let next_fd = OwnedFd(next_raw);
        if created_now {
            // SAFETY: Ensure exact directory mode regardless of caller umask.
            unsafe {
                let _ = libc::fchmod(next_fd.0, dir_mode as libc::mode_t);
            }
        }
        cur_fd = next_fd;
    }
    Ok(cur_fd)
}

pub fn read_regular_file_nofollow(
    parent_dir: &Path,
    filename: &str,
    max_bytes: usize,
) -> Result<Option<(Vec<u8>, u32)>, QaError> {
    validate_single_filename(filename)?;
    let dir_fd = match open_dir_nofollow(parent_dir) {
        Ok(fd) => fd,
        Err(QaError::NotFound(_)) => return Ok(None),
        Err(e) => return Err(e),
    };
    let c_name = CString::new(filename.as_bytes())
        .map_err(|_| QaError::SafetyViolation("Filename contains NUL".to_string()))?;

    let mut st = std::mem::MaybeUninit::<libc::stat>::zeroed();
    // SAFETY: `dir_fd.0` is valid and `c_name` is NUL-terminated.
    let stat_rc = unsafe {
        libc::fstatat(
            dir_fd.0,
            c_name.as_ptr(),
            st.as_mut_ptr(),
            libc::AT_SYMLINK_NOFOLLOW,
        )
    };
    if stat_rc != 0 {
        let err = std::io::Error::last_os_error();
        if err.raw_os_error() == Some(libc::ENOENT) {
            return Ok(None);
        }
        if err.kind() == std::io::ErrorKind::PermissionDenied {
            return Err(QaError::PermissionDenied(format!(
                "Permission denied stating '{filename}'"
            )));
        }
        return Err(QaError::Io(format!(
            "fstatat failed on '{filename}': {err}"
        )));
    }
    // SAFETY: `fstatat` returned 0.
    let st = unsafe { st.assume_init() };
    let file_type = st.st_mode & libc::S_IFMT;
    if file_type == libc::S_IFLNK {
        return Err(QaError::SafetyViolation(format!(
            "Symlink file rejected: '{}/{}'",
            sanitize_text(&parent_dir.display().to_string()),
            sanitize_text(filename)
        )));
    }
    if file_type != libc::S_IFREG {
        return Err(QaError::SafetyViolation(format!(
            "Non-regular file rejected: '{}/{}'",
            sanitize_text(&parent_dir.display().to_string()),
            sanitize_text(filename)
        )));
    }

    // SAFETY: `openat` with `O_NOFOLLOW | O_RDONLY | O_CLOEXEC`.
    let raw_fd = unsafe {
        libc::openat(
            dir_fd.0,
            c_name.as_ptr(),
            libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
        )
    };
    if raw_fd < 0 {
        let err = std::io::Error::last_os_error();
        if err.raw_os_error() == Some(libc::ELOOP) {
            return Err(QaError::SafetyViolation(format!(
                "Symlink race rejected opening '{filename}'"
            )));
        }
        if err.raw_os_error() == Some(libc::ENOENT) {
            return Ok(None);
        }
        return Err(QaError::Io(format!("Failed opening '{filename}': {err}")));
    }

    let mut opened_st = std::mem::MaybeUninit::<libc::stat>::zeroed();
    // SAFETY: `raw_fd` is valid; `fstat` verifies opened inode is regular.
    let fstat_rc = unsafe { libc::fstat(raw_fd, opened_st.as_mut_ptr()) };
    if fstat_rc != 0 {
        // SAFETY: Closing owned raw_fd on error.
        unsafe {
            let _ = libc::close(raw_fd);
        }
        return Err(QaError::Io(format!(
            "fstat failed on opened '{filename}': {}",
            std::io::Error::last_os_error()
        )));
    }
    // SAFETY: `fstat` returned 0.
    let opened_st = unsafe { opened_st.assume_init() };
    if (opened_st.st_mode & libc::S_IFMT) != libc::S_IFREG {
        unsafe {
            let _ = libc::close(raw_fd);
        }
        return Err(QaError::SafetyViolation(format!(
            "Opened descriptor for '{filename}' is not a regular file"
        )));
    }

    #[allow(clippy::unnecessary_cast)]
    let mode = (opened_st.st_mode & 0o7777) as u32;
    // SAFETY: `raw_fd` is uniquely owned here.
    let file = unsafe { File::from_raw_fd(raw_fd) };
    let mut buf = Vec::new();
    let limit = (max_bytes as u64).saturating_add(1);
    file.take(limit)
        .read_to_end(&mut buf)
        .map_err(|e| QaError::Io(format!("Read error on '{filename}': {e}")))?;
    if buf.len() > max_bytes {
        return Err(QaError::Validation(format!(
            "File '{filename}' exceeds {max_bytes}-byte safety bound"
        )));
    }
    Ok(Some((buf, mode)))
}

pub fn write_regular_file_atomic(
    parent_dir: &Path,
    filename: &str,
    content: &[u8],
    file_mode: u32,
    dir_mode: u32,
) -> Result<(), QaError> {
    validate_single_filename(filename)?;
    let dir_fd = ensure_safe_dir_chain(parent_dir, dir_mode)?;
    let c_target = CString::new(filename.as_bytes())
        .map_err(|_| QaError::SafetyViolation("Filename contains NUL".to_string()))?;

    let mut existing_st = std::mem::MaybeUninit::<libc::stat>::zeroed();
    // SAFETY: `dir_fd.0` is open and `c_target` is NUL-terminated.
    let rc = unsafe {
        libc::fstatat(
            dir_fd.0,
            c_target.as_ptr(),
            existing_st.as_mut_ptr(),
            libc::AT_SYMLINK_NOFOLLOW,
        )
    };
    if rc == 0 {
        // SAFETY: `fstatat` returned 0.
        let st = unsafe { existing_st.assume_init() };
        let ft = st.st_mode & libc::S_IFMT;
        if ft == libc::S_IFLNK || ft != libc::S_IFREG {
            return Err(QaError::SafetyViolation(format!(
                "Refusing to overwrite symlink or non-regular file '{}/{}'",
                sanitize_text(&parent_dir.display().to_string()),
                sanitize_text(filename)
            )));
        }
    }

    let nonce = TMP_NONCE.fetch_add(1, Ordering::Relaxed);
    let tmp_name = format!(".{filename}.banyux-qa-tmp-{}-{nonce}", std::process::id());
    let c_tmp = CString::new(tmp_name.as_bytes())
        .map_err(|_| QaError::SafetyViolation("Temp filename contains NUL".to_string()))?;

    // SAFETY: `openat` creates exclusive temporary file inside pinned `dir_fd`.
    let tmp_fd = unsafe {
        libc::openat(
            dir_fd.0,
            c_tmp.as_ptr(),
            libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW | libc::O_CLOEXEC,
            file_mode as libc::c_uint,
        )
    };
    if tmp_fd < 0 {
        let err = std::io::Error::last_os_error();
        if err.kind() == std::io::ErrorKind::PermissionDenied {
            return Err(QaError::PermissionDenied(format!(
                "Permission denied creating staging file in '{}'",
                sanitize_text(&parent_dir.display().to_string())
            )));
        }
        return Err(QaError::Io(format!(
            "Failed creating staging file in '{}': {}",
            sanitize_text(&parent_dir.display().to_string()),
            err
        )));
    }

    // SAFETY: Transfer ownership to `File` for write + fchmod + fdatasync.
    let mut tmp_file = unsafe { File::from_raw_fd(tmp_fd) };
    let write_res = (|| -> Result<(), QaError> {
        // SAFETY: `tmp_fd` remains valid while `tmp_file` is alive; enforces exact mode despite umask.
        let chmod_rc = unsafe { libc::fchmod(tmp_fd, file_mode as libc::mode_t) };
        if chmod_rc != 0 {
            return Err(QaError::Io(format!(
                "fchmod failed for '{filename}': {}",
                std::io::Error::last_os_error()
            )));
        }
        tmp_file
            .write_all(content)
            .map_err(|e| QaError::Io(format!("Write failed for '{filename}': {e}")))?;
        tmp_file
            .sync_data()
            .map_err(|e| QaError::Io(format!("fdatasync failed for '{filename}': {e}")))?;
        Ok(())
    })();
    drop(tmp_file);

    if let Err(e) = write_res {
        unsafe {
            let _ = libc::unlinkat(dir_fd.0, c_tmp.as_ptr(), 0);
        }
        return Err(e);
    }

    // SAFETY: Atomically replace target inside pinned directory descriptor.
    let ren = unsafe { libc::renameat(dir_fd.0, c_tmp.as_ptr(), dir_fd.0, c_target.as_ptr()) };
    if ren != 0 {
        let err = std::io::Error::last_os_error();
        unsafe {
            let _ = libc::unlinkat(dir_fd.0, c_tmp.as_ptr(), 0);
        }
        return Err(QaError::Io(format!(
            "Atomic rename failed for '{filename}': {err}"
        )));
    }

    unsafe {
        let _ = libc::fsync(dir_fd.0);
    }
    Ok(())
}
