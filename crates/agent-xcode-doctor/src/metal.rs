//! Which file makes the repository build Metal, so its build needs Xcode's
//! Metal Toolchain: the effect crate asks Xcode for it only then.

use crate::{File, base, privacy::pins, vendored};

/// The path of the first Metal source (`.metal`) of `files`, else of the
/// first `Package.resolved` pinning a package that compiles its own Metal
/// (MLX's kernels); none vendored.
pub fn metal(files: &[File]) -> Option<&str> {
    let files = || files.iter().filter(|file| !vendored(&file.path));
    let pins_mlx = |file: &&File| {
        base(&file.path) == "Package.resolved"
            && pins(file.text.as_deref().unwrap_or_default())
                .iter()
                .any(|pin| pin.identity == "mlx-swift")
    };
    files()
        .find(|file| file.path.ends_with(".metal"))
        .or_else(|| files().find(pins_mlx))
        .map(|file| file.path.as_str())
}
