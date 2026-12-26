// SPDX-License-Identifier: MPL-2.0

//! Handles retrieving resources from the `res` folder for Moto.

use std::io::Read;
use std::path::PathBuf;
use std::sync::Mutex;

static RESOURCE_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Opens a file from the `internal` directory under Moto's `res` directory.
/// Returns `None` if the resources directory or the file cannot be found, or
/// if the path would escape the `internal` directory.
pub(crate) fn open_resource_protocol_file(path: &str) -> Option<Box<dyn Read + Send>> {
    let dir = resource_root_dir_path()?.join("internal");
    let file_path = dir.join(path);

    if !file_path.is_file() {
        return None;
    }

    // Ensure symlinks and other path aliases cannot escape the internal
    // resources directory.
    let canonical_dir = dir.canonicalize().ok()?;
    let canonical_file = file_path.canonicalize().ok()?;
    if !canonical_file.starts_with(&canonical_dir) {
        return None;
    }

    let file = std::fs::File::open(canonical_file).ok()?;
    Some(Box::new(file))
}

/// Returns path to `res` directory. Returns cached path on subsequent calls,
/// and `None` if it's somehow missing or can't be found.
fn resource_root_dir_path() -> Option<PathBuf> {
    let mut dir = RESOURCE_DIR.lock().unwrap();
    if let Some(path) = dir.as_ref() {
        return Some(path.clone());
    }

    // Search for the `res` directory either relative to the executable (release),
    // or relative to the current working directory (development).
    let start_dirs = [
        std::env::current_exe()
            .ok()
            .and_then(|path| path.canonicalize().ok())
            .and_then(|path| path.parent().map(PathBuf::from)),
        std::env::current_dir().ok(),
    ];

    for mut path in start_dirs.into_iter().flatten() {
        loop {
            let candidate = path.join("res");
            if candidate.join("internal").is_dir() {
                *dir = Some(candidate.clone());
                return Some(candidate);
            }
            if !path.pop() {
                break;
            }
        }
    }

    None
}
