//! The rules of what files the repository holds: no storyboards or XIBs, no
//! models, no large files.

use std::collections::BTreeSet;

use agent_xcode_core::{Drift, Rule};

use crate::{Repo, at, vendored};

/// Past this many bytes a file is data, not code: never committed.
const LARGEST: u64 = 5 * 1024 * 1024;

/// The extensions of a Core ML model, a file or a directory.
const MODELS: [&str; 3] = [".mlmodel", ".mlpackage", ".mlmodelc"];

/// `storyboard`: each `.storyboard` and `.xib` the repository wrote.
pub(crate) fn storyboard(repo: &Repo) -> Vec<Drift> {
    let mut drifts = Vec::new();
    for file in repo.files {
        let path = file.path.as_str();
        if (path.ends_with(".storyboard") || path.ends_with(".xib")) && !vendored(path) {
            drifts.push(at(
                Rule::Storyboard,
                path,
                None,
                format!("{path} lays out a screen in Interface Builder, the file parallel changes conflict on"),
                String::from("lay the screen out in code (SwiftUI, or Auto Layout anchors), and delete it; a launch screen is the Info.plist's `UILaunchScreen` (`INFOPLIST_KEY_UILaunchScreen_Generation: YES` in project.yml)"),
            ));
        }
    }
    drifts
}

/// `committed_data`: each model, once at the path that ends in its
/// extension, and each other file past [`LARGEST`].
pub(crate) fn committed_data(repo: &Repo) -> Vec<Drift> {
    let fix = "`git rm --cached` it and keep it out of git: the app or its tests read it from the cache directory the repo names, fetched by a script, and a test that needs it is skipped with a stated reason when it is absent";
    let mut drifts = Vec::new();
    let mut models: BTreeSet<&str> = BTreeSet::new();
    for file in repo.files {
        let path = file.path.as_str();
        // The outermost part that is a model: `X.mlpackage` of
        // `X.mlpackage/Data/weights.bin`.
        let model = path
            .match_indices('/')
            .map(|(end, _)| end)
            .chain([path.len()])
            .find_map(|end| {
                let prefix = path.get(..end)?;
                MODELS
                    .iter()
                    .any(|extension| prefix.ends_with(extension))
                    .then_some(prefix)
            });
        if let Some(model) = model {
            if models.insert(model) {
                drifts.push(at(
                    Rule::CommittedData,
                    model,
                    None,
                    format!("{model} is a Core ML model committed to git"),
                    String::from(fix),
                ));
            }
        } else if file.size > LARGEST {
            drifts.push(at(
                Rule::CommittedData,
                &file.path,
                None,
                format!(
                    "{} is {} bytes, past 5 MB: data, not code",
                    file.path, file.size
                ),
                String::from(fix),
            ));
        }
    }
    drifts
}
