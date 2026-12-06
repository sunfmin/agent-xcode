//! What `agent-xcode upgrade` writes into an app `agent-xcode new` made, to
//! bring it to this skeleton: each file of the skeleton's own still under its
//! header as written, or missing, whole as `new` writes it now for the
//! choices the app's record holds; each seed an older skeleton wrote that
//! this one supersedes, held untouched; the runtime's pins at this binary's
//! commit; and the record, last. A file the app made its own, or edited
//! under its header, is never written: each is a finding.

use agent_xcode_core::{Fault, Finding, RUNTIME_URL, Refusal};

use crate::{
    Choices, File, MARK, Mode, VERSION, chosen, fault, hash, is_name, recorded_list, recorded_name,
    recorded_with,
};

/// What `upgrade` writes, in order, the record last; and what it leaves for
/// the app to do by hand, each with its fix.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Upgraded {
    pub files: Vec<File>,
    pub findings: Vec<Finding>,
}

/// What `agent-xcode upgrade` writes into the app at `dir`, whose
/// `agent-xcode.toml` holds `record` (none when it has none), `read`
/// answering what a path of the app holds (none when it is missing) and its
/// runtime pinned to `runtime` (none when this binary was built at no
/// commit): what brings it to this skeleton, or every fault at once.
pub fn upgrade(
    dir: &str,
    record: Option<&str>,
    runtime: Option<&str>,
    read: &impl Fn(&str) -> Option<String>,
) -> Result<Upgraded, Vec<Fault>> {
    let record = record.unwrap_or_default();
    let Some(recorded) = recorded_skeleton(record) else {
        return Err(vec![no_skeleton(dir)]);
    };
    let mut faults = Vec::new();
    if recorded > VERSION {
        faults.push(fault(
            Refusal::NewerSkeleton,
            format!("{dir}/agent-xcode.toml records skeleton {recorded}, newer than this agent-xcode's, {VERSION}"),
            "upgrade agent-xcode (`brew upgrade sunfmin/tap/agent-xcode`), then run `agent-xcode upgrade` again",
        ));
    }
    let choices = recorded_choices(record);
    if choices.is_none() {
        faults.push(fault(
            Refusal::NotAnApp,
            format!("{dir}/agent-xcode.toml names no app and its platforms"),
            "give --dir the directory of an app `agent-xcode new` made, whose agent-xcode.toml records its `name` and `platforms`",
        ));
    }
    let (Some(choices), true) = (choices, faults.is_empty()) else {
        return Err(faults);
    };
    let at = |path: &str| format!("{}/{path}", dir.trim_end_matches('/'));
    let mut upgraded = Upgraded::default();
    let headed = |mode| mode != Mode::Seed;
    for file in chosen(&choices, runtime.unwrap_or_default(), headed) {
        match read(&file.path) {
            None => upgraded.files.push(file),
            Some(held) if held == file.contents => {}
            Some(held) => match header(&held) {
                Some((recorded, body)) if recorded == hash(&body) => upgraded.files.push(file),
                Some(_) => upgraded.findings.push(Finding {
                    finding: format!("{} was edited under its header, which says it is the skeleton's, so `upgrade` left it as it is", at(&file.path)),
                    fix: format!("move what the app changed in it into a file of its own, then delete it and run `agent-xcode upgrade` again, which writes skeleton {VERSION}'s whole; or delete its header line to keep it as the app's own"),
                }),
                None if header(&file.contents).is_some_and(|(_, body)| body == held) => {}
                None => upgraded.findings.push(Finding {
                    finding: format!("{} is the app's own (it has no header), so `upgrade` left it as it is", at(&file.path)),
                    fix: format!("to take skeleton {VERSION}'s, move it aside and run `agent-xcode upgrade` again, which writes the file it lacks whole, then carry over from the one moved aside what the app needs"),
                }),
            },
        }
    }
    for file in chosen(&choices, runtime.unwrap_or_default(), |mode| {
        mode == Mode::Seed
    }) {
        if read(&file.path)
            .is_some_and(|held| held != file.contents && superseded(&held, &choices.name))
        {
            upgraded.files.push(file);
        }
    }
    repin(&choices, runtime, read, &at, &mut upgraded);
    if recorded < VERSION || !upgraded.files.is_empty() {
        upgraded.files.push(File {
            path: String::from("agent-xcode.toml"),
            contents: reskeletoned(record),
            executable: false,
        });
    }
    Ok(upgraded)
}

/// Each seed an older skeleton wrote that a newer one writes otherwise, as
/// it wrote it: the hash of its text, the app's name in it put back as
/// `{{Name}}`, for each way the app's choices wrote it. Such a seed, held
/// untouched, holds nothing of the app's, so `upgrade` writes this
/// skeleton's in its place (docs/adr/0018). Skeleton 24's client of
/// support, which spoke no backend's contract, and its tests and screens
/// (without and with `push`); and skeleton 25's render tests of the
/// counter, which named lightbox no screen, for each UI, language, edition
/// and capability that wrote them otherwise.
const SUPERSEDED: [u64; 23] = [
    0x00a6_dc30_ccfb_8c2e, // Support/SupportServer.swift
    0x7151_77c5_52dd_0027, // Support/FeedbackForm.swift
    0x307c_ac9f_e931_fdc7, // Support/Inbox.swift
    0xfa16_0dd3_edbe_ca21, // SupportTests.swift
    0x647e_6d5a_663a_d99a, // Apps/Shared/FeedbackScreen.swift
    0x7c55_1754_b84e_a72b, // Apps/Shared/FeedbackScreen.swift, with push
    0x12f6_1d9b_8163_9a8e, // Apps/Shared/InboxScreen.swift
    0xf4c4_2bd1_cead_d7e3, // Tests/Render/*/SupportRenderTests.swift
    0x0d06_fdf1_10d6_45ec, // Tests/Render/iOS/CounterScreenRenderTests.swift
    0x1866_469b_f07b_904e, // Tests/Render/iOS/CounterScreenRenderTests.swift
    0x3507_af71_f625_f05e, // Tests/Render/iOS/CounterScreenRenderTests.swift
    0x5a00_49b8_dbf1_05ba, // Tests/Render/iOS/CounterScreenRenderTests.swift
    0x746f_ae4d_7198_7860, // Tests/Render/iOS/CounterScreenRenderTests.swift
    0xef14_01b0_6f43_add2, // Tests/Render/iOS/CounterScreenRenderTests.swift
    0xfbca_8e11_f6ce_91d0, // Tests/Render/iOS/CounterScreenRenderTests.swift
    0x3176_00d3_1570_eccc, // Tests/Render/macOS/CounterScreenRenderTests.swift
    0x3c9f_bf2b_249c_3c73, // Tests/Render/macOS/CounterScreenRenderTests.swift
    0x6c9a_a28f_cbea_b7de, // Tests/Render/macOS/CounterScreenRenderTests.swift
    0x808b_78af_455f_646a, // Tests/Render/macOS/CounterScreenRenderTests.swift
    0xb2da_27e0_b67f_bf19, // Tests/Render/macOS/CounterScreenRenderTests.swift
    0xd731_453c_aa4f_63a9, // Tests/Render/macOS/CounterScreenRenderTests.swift
    0xf9fe_b154_c0cb_10fc, // Tests/Render/macOS/CounterScreenRenderTests.swift
    0xfb6e_4e5a_da83_2107, // Tests/Render/macOS/CounterScreenRenderTests.swift
];

/// Whether `held`, a seed of the app named `name`, is one an older skeleton
/// wrote and a newer one superseded, untouched since.
fn superseded(held: &str, name: &str) -> bool {
    SUPERSEDED.contains(&hash(&held.replace(name, "{{Name}}")))
}

/// The refusal of a directory whose record records no skeleton.
fn no_skeleton(dir: &str) -> Fault {
    fault(
        Refusal::NoSkeleton,
        format!("{dir} holds no agent-xcode.toml recording a `skeleton`"),
        "give --dir the directory of an app `agent-xcode new` made, where its agent-xcode.toml is; for an app made by hand, run `agent-xcode doctor`",
    )
}

/// The skeleton a record says its app was made from or last upgraded to: its
/// line `skeleton = <n>`.
fn recorded_skeleton(record: &str) -> Option<u32> {
    record
        .lines()
        .find_map(|line| line.strip_prefix("skeleton = "))
        .and_then(|version| version.trim().parse().ok())
}

/// What the app chose, as its record holds it: none when it names no app or
/// no platform. What only its seeds take (the deployment targets, the bundle
/// identifier, the languages, the backend's document and where the app is in
/// its repository) `upgrade` never writes, so it reads none of it.
fn recorded_choices(record: &str) -> Option<Choices> {
    let name = recorded_name(record).filter(|name| is_name(name))?;
    let platforms = recorded_list(record, "platforms");
    let (ios, macos) = (platforms.contains(&"ios"), platforms.contains(&"macos"));
    if !ios && !macos {
        return None;
    }
    Some(Choices {
        name: String::from(name),
        ios,
        macos,
        native: record.lines().any(|line| line == "ui = \"native\""),
        min_ios: String::new(),
        min_macos: String::new(),
        bundle_id_prefix: String::new(),
        with: recorded_with(record),
        languages: Vec::new(),
        document: None,
        in_repo: record.lines().any(|line| line == "in_repo = true"),
        place: None,
        editions: crate::edition::recorded(record),
    })
}

/// The hash a file's header records, and what it heads: none when it has no
/// header, its first line or, after a script's `#!` line, its second.
fn header(text: &str) -> Option<(u64, String)> {
    let (first, rest) = text.split_once('\n')?;
    let (line, body) = if first.starts_with("#!") {
        let (line, rest) = rest.split_once('\n')?;
        (line, format!("{first}\n{rest}"))
    } else {
        (first, String::from(rest))
    };
    let (_, recorded) = line.split_once(MARK)?;
    let (_, hex) = recorded.split_once(", ")?;
    let recorded = u64::from_str_radix(hex.trim(), 16).ok()?;
    Some((recorded, body))
}

/// Each pin of the runtime the app's own files hold, `project.yml`'s and,
/// with `api`, its package's, moved to `runtime`: each file it changes, or
/// the finding that one pins it by no line `new` writes.
fn repin(
    choices: &Choices,
    runtime: Option<&str>,
    read: &impl Fn(&str) -> Option<String>,
    at: &impl Fn(&str) -> String,
    upgraded: &mut Upgraded,
) {
    let Some(runtime) = runtime else {
        upgraded.findings.push(Finding {
            finding: String::from("this agent-xcode was built outside git, so `upgrade` moved the runtime's pins to no commit"),
            fix: String::from("run `agent-xcode upgrade` again with an agent-xcode built from a commit, such as the one Homebrew installs"),
        });
        return;
    };
    let project = format!("    url: {RUNTIME_URL}\n    revision: ");
    repin_one("project.yml", &project, '\n', runtime, read, at, upgraded);
    if choices.with.contains(&"api") {
        let package = format!("Packages/{}Kit/Package.swift", choices.name);
        let opening = format!(".package(url: \"{RUNTIME_URL}\", revision: \"");
        repin_one(&package, &opening, '"', runtime, read, at, upgraded);
    }
}

/// The pin of the runtime the file at `path` holds after `opening`, up to
/// `end`, moved to `runtime`: the file when that changes it, the finding
/// when it holds no such pin.
fn repin_one(
    path: &str,
    opening: &str,
    end: char,
    runtime: &str,
    read: &impl Fn(&str) -> Option<String>,
    at: &impl Fn(&str) -> String,
    upgraded: &mut Upgraded,
) {
    let held = read(path).unwrap_or_default();
    let Some(contents) = pinned(&held, opening, end, runtime) else {
        upgraded
            .findings
            .push(unpinned(&at(path), opening, end, runtime));
        return;
    };
    if contents != held {
        upgraded.files.push(File {
            path: String::from(path),
            contents,
            executable: false,
        });
    }
}

/// The finding that the file at `path` pins the runtime by no line
/// `opening`…`end` and its fix, the line pinning it at `runtime`.
fn unpinned(path: &str, opening: &str, end: char, runtime: &str) -> Finding {
    let shown = |text: String| text.replace('\n', "\\n");
    Finding {
        finding: shown(format!(
            "{path} pins the runtime by no `{}…{end}`, so `upgrade` moved no pin there",
            opening.trim_start()
        )),
        fix: shown(format!(
            "pin agent-xcode's runtime there at {runtime}, as `agent-xcode new` writes it: `{opening}{runtime}{end}`"
        )),
    }
}

/// `text` with the pin that follows `opening`, up to `end`, set to
/// `runtime`: none when it holds no such pin.
fn pinned(text: &str, opening: &str, end: char, runtime: &str) -> Option<String> {
    let (before, after) = text.split_once(opening)?;
    let (_, rest) = after.split_once(end)?;
    Some(format!("{before}{opening}{runtime}{end}{rest}"))
}

/// `record` with its line `skeleton = ` recording this skeleton.
fn reskeletoned(record: &str) -> String {
    record
        .split_inclusive('\n')
        .map(|line| match line.strip_prefix("skeleton = ") {
            Some(rest) => {
                let newline = if rest.ends_with('\n') { "\n" } else { "" };
                format!("skeleton = {VERSION}{newline}")
            }
            None => String::from(line),
        })
        .collect()
}

#[cfg(test)]
mod tests;
