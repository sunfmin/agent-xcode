//! `agent-xcode inventory`: walks the repository for what the render
//! harness wrote, `<name>.json` beside each `<name>.png`, and answers each
//! screen. It writes nothing and runs nothing.

use std::{fs, path::Path};

use agent_xcode_core::{Answer, Fault, Inventory, Refusal, Screen, Written};

use crate::{repository, walk::walk};

/// Answers `agent-xcode inventory`.
pub fn inventory(asked: &Inventory) -> Answer {
    let dir = match repository(asked.dir.as_deref()) {
        Ok(dir) => dir,
        Err(refused) => return refused,
    };
    let mut files = Vec::new();
    walk(&dir, "", &mut files);
    let pictures: Vec<&String> = files.iter().filter(|path| path.ends_with(".png")).collect();
    let mut screens: Vec<Screen> = pictures
        .iter()
        .filter_map(|png| {
            let json = format!("{}.json", png.trim_end_matches(".png"));
            let text = fs::read_to_string(dir.join(&json)).ok()?;
            let written: Written = serde_json::from_str(&text).ok()?;
            let file = in_repository(&dir, &written.file);
            Some(written.screen((*png).clone(), file))
        })
        .collect();
    if screens.is_empty() {
        return Answer::refused(vec![not_rendered(&dir, pictures.len())]);
    }
    screens.sort_by(|a, b| (&a.name, &a.png).cmp(&(&b.name, &b.png)));
    Answer::Inventory { screens }
}

/// `file`, as the test was compiled with it, from `dir` when it is there:
/// each resolved through links, as `/tmp` is `/private/tmp`.
fn in_repository(dir: &Path, file: &str) -> String {
    let inside = fs::canonicalize(dir)
        .and_then(|root| Ok((root, fs::canonicalize(file)?)))
        .ok()
        .and_then(|(root, file)| Some(file.strip_prefix(root).ok()?.to_owned()));
    match inside {
        Some(path) => path.to_string_lossy().into_owned(),
        None => file.to_owned(),
    }
}

/// Why `dir` lists no screen, `pictures` the PNGs it holds without one.
fn not_rendered(dir: &Path, pictures: usize) -> Fault {
    let fix = if pictures == 0 {
        String::from(
            "run the app's render tests on the iOS simulator first, `./gate.sh` (it runs them through `xcodebuild test`), so each `render` writes `<name>.png` and `<name>.json` into the repository; then run `agent-xcode inventory` again",
        )
    } else {
        String::from(
            "the app's AgentXcodeRuntime writes no `<name>.json` yet: move its `revision` in project.yml to the commit this agent-xcode pins (`agent-xcode new` writes it), run the render tests again, then `agent-xcode inventory`",
        )
    };
    Fault {
        code: Refusal::NotRendered,
        message: format!(
            "{} holds no render test's output: no `<name>.json` beside a `<name>.png`, of {pictures} PNG(s)",
            dir.display()
        ),
        fix,
    }
}
