//! Which file of the repository builds Metal: a Metal source it holds, or a
//! `Package.resolved` that pins a package compiling Metal sources of its own,
//! so a build of the app needs Xcode's Metal Toolchain. The effect crate asks
//! this host's Xcode for that component only of such a repository.

use crate::{File, base, privacy::pins, vendored};

/// The packages, by their identity in `Package.resolved`, that compile Metal
/// sources of their own as the app builds: MLX's kernels.
const METAL_PACKAGES: [&str; 1] = ["mlx-swift"];

/// The path of the first Metal source (`.metal`) of `files`; else of the
/// first `Package.resolved`, none vendored, that pins a package of
/// [`METAL_PACKAGES`]; none where the repository builds no Metal.
pub fn metal(files: &[File]) -> Option<&str> {
    let source = files
        .iter()
        .find(|file| file.path.ends_with(".metal") && !vendored(&file.path));
    let pinned = || {
        files.iter().find(|file| {
            base(&file.path) == "Package.resolved"
                && !vendored(&file.path)
                && file.text.as_deref().is_some_and(|text| {
                    pins(text)
                        .iter()
                        .any(|pin| METAL_PACKAGES.contains(&pin.identity.as_str()))
                })
        })
    };
    source.or_else(pinned).map(|file| file.path.as_str())
}
