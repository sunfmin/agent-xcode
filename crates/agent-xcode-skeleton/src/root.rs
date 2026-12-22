//! What an app `new --in-repo` writes into a subdirectory leaves to the
//! repository's root: what a repository has one of (its gate, factorium's
//! record, the fits' configuration and baselines, its agents' role) is the
//! root's, so `new` writes none of it and says, as findings, what to add.

use agent_xcode_core::{Finding, New};

/// The role an app's agents are given.
pub const ROLE: &str = "felix/ios-app-coder";

/// What the root of the repository holding the app `new` asked for, at
/// `place` (its path from the root), needs: each with its fix.
pub fn needs(new: &New, place: &str) -> Vec<Finding> {
    let name = &new.name;
    let (ios, _) = crate::platforms(&new.platforms, &mut Vec::new());
    let simulator = if ios {
        ", `resources` hold `\"simhangar\"`, the pool of simulators the app's gate leases its iOS render tests' device from,"
    } else {
        ""
    };
    let finding = |finding: String, fix: String| Finding { finding, fix };
    vec![
        finding(
            format!(
                "the repository's root gate runs no `{place}/gate.sh`: the app's gate runs alone, in {place}"
            ),
            format!(
                "add the line `./{place}/gate.sh` to the root's gate.sh, which runs `docfit check` and `slimfit check` once for the whole repository"
            ),
        ),
        finding(
            format!(
                "no slimfit suite holds {name}Kit's tests: {place}/gate.sh runs them with `swift test`, and slimfit keeps its configuration and baseline only at the root"
            ),
            format!(
                "in the root's slimfit.toml (`slimfit init` writes one where there is none), add a `[[suite]]` with `name = \"{}-kit\"`, `preset = \"swift\"` and `root = \"{place}/Packages/{name}Kit\"`, then run `slimfit init` at the root",
                name.to_ascii_lowercase()
            ),
        ),
        finding(
            format!(
                "docfit registers none of {place}'s documents (README.md, GLOSSARY.md, docs/adr): it keeps its configuration and baseline only at the root"
            ),
            String::from("run `docfit init` at the repository's root, which registers them"),
        ),
        finding(
            String::from(
                "factorium gates the repository by the root's factorium.toml, the one it has",
            ),
            format!(
                "in the root's factorium.toml, have `[gate]` run the root's `./gate.sh`, its `regenerated` list `\".slimfit/baseline.json\"` and `\".docfit/baseline.json\"`{simulator} and `[idle]`'s `tasks` run `slimfit next --all && docfit next --all && (cd {place} && swift build --build-tests --package-path Packages/{name}Kit >&2 && truefit next --all) && agent-xcode next --all --dir {place} && lightbox next --all`; a release, a `[cut]` running `agent-xcode release` in {place}, is the root's to add when it ships"
            ),
        ),
        finding(
            format!(
                "the repository's rolesmith.toml gives no agent the role {ROLE}, by which {name} is built"
            ),
            format!("run `rolesmith use {ROLE} --into claude-code` at the repository's root"),
        ),
    ]
}
