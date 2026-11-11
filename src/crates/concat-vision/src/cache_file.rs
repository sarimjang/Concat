// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Concat contributors

//! Atomic publication of one cache file through a writer-unique partial.

use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

/// Publishes `bytes` at `path`, forced to the disk first: a power cut
/// leaves the old file or the new one, whole.
pub(crate) fn publish(path: &Path, bytes: &[u8]) -> Result<(), String> {
    write_then_replace(path, bytes, true)
}

/// [`publish`] without forcing the bytes to the disk. A crash still shows
/// readers the old file or the new one, whole; a power cut can leave the
/// new name on bytes that never landed, so a caller must take a file
/// that does not read back as not there.
pub(crate) fn publish_unsynced(path: &Path, bytes: &[u8]) -> Result<(), String> {
    write_then_replace(path, bytes, false)
}

fn write_then_replace(path: &Path, bytes: &[u8], sync: bool) -> Result<(), String> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("cache");
    let partial = path.with_file_name(format!(
        "{name}.part-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let outcome = (|| {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&partial)
            .map_err(|error| format!("could not create {}: {error}", partial.display()))?;
        file.write_all(bytes)
            .and_then(|()| if sync { file.sync_all() } else { Ok(()) })
            .map_err(|error| format!("could not write {}: {error}", partial.display()))?;
        replace(&partial, path)
            .map_err(|error| format!("could not publish {}: {error}", path.display()))
    })();
    if outcome.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    outcome
}

#[cfg(not(windows))]
fn replace(partial: &Path, target: &Path) -> std::io::Result<()> {
    std::fs::rename(partial, target)
}

#[cfg(windows)]
fn replace(partial: &Path, target: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    };

    let from: Vec<u16> = partial.as_os_str().encode_wide().chain([0]).collect();
    let to: Vec<u16> = target.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: both pointers name NUL-terminated buffers alive for the call.
    let moved = unsafe {
        MoveFileExW(
            from.as_ptr(),
            to.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if moved != 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}
