//! The walk of a directory, where git does not say what it holds: every
//! file under it but those of git and of builds.

use std::{fs, path::Path};

/// Directories a walk does not enter: git's own, and builds'.
const UNWALKED: [&str; 5] = [".git", ".build", "DerivedData", "node_modules", ".swiftpm"];

/// Each file under `dir`, its path from the walk's root prefixed by
/// `prefix`, into `files`; links are not followed.
pub fn walk(dir: &Path, prefix: &str, files: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = format!("{prefix}{name}");
        match entry.file_type() {
            Ok(kind) if kind.is_dir() && !UNWALKED.contains(&name.as_str()) => {
                walk(&entry.path(), &format!("{path}/"), files);
            }
            Ok(kind) if kind.is_file() => files.push(path),
            _ => {}
        }
    }
}
