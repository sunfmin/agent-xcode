//! Which file makes the repository build Metal, so its build needs Xcode's
//! Metal Toolchain: the effect crate asks Xcode for it only then.

use crate::{File, base, privacy::pins, vendored};

/// The path of the first Metal source (`.metal`) of `files`, else of the
/// first `Package.resolved` pinning a package that compiles its own Metal
/// (MLX's kernels); none vendored.
pub fn metal(files: &[File]) -> Option<&str> {
    let kept = files.iter().filter(|file| !vendored(&file.path));
    let mut pinned = None;
    for file in kept {
        if file.path.ends_with(".metal") {
            return Some(&file.path);
        }
        let text = file.text.as_deref().unwrap_or_default();
        if pinned.is_none()
            && base(&file.path) == "Package.resolved"
            && pins(text).iter().any(|pin| pin.identity == "mlx-swift")
        {
            pinned = Some(file.path.as_str());
        }
    }
    pinned
}
