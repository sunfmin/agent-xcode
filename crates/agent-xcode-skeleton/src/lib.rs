//! How a new app's files look: the skeleton `agent-xcode new` writes, each
//! file an embedded template under `templates/`, filled with what the app
//! chose. Pure: the effect crate reads the target directory and writes what
//! [`plan`] answers. What a release of such an app does is decided here too,
//! where the app's record and its schemes are known: [`release`] for the
//! project and its `xcodebuild` runs, [`connect`] for App Store Connect.

// Flux's refinements of the standard library: without them a slice has no
// length Flux knows of. Both are empty outside Flux.
extern crate flux_alloc;
extern crate flux_core;

use agent_xcode_core::{Deployment, Fault, Finding, MAX_NAME, New, Os, Refusal};

use capability::CAPABILITIES;
use template::Mode;

mod api;
mod auth;
mod capability;
mod compliance;
pub mod connect;
mod consent;
mod edition;
mod l10n;
mod purchase;
mod push;
pub mod release;
mod root;
pub mod store;
mod support;
mod telemetry;
mod template;
mod upgrade;

pub use api::{Document, Pulled, pull, recorded_source, unparsable};
pub use capability::{OF_AN_EDITION, listed, quoted, whole_app};
pub use compliance::{
    SDKS as SDK_INVENTORY, Sdk, declared, linked as linked_sdks, taken as takes_compliance,
};
pub use l10n::listed as listed_languages;
pub use root::{ROLE, needs as root_needs};
pub use telemetry::{
    Collected, HEADER as TELEMETRY_HEADER, INVENTORY as DATA_INVENTORY, PLAN as TRACKING_PLAN,
    collected, regenerate, tracked_events,
};
pub use template::{Header, header_of};
pub use upgrade::{Upgraded, edited_fix, upgrade};

/// The skeleton's version: its home is `agent_xcode_core::SKELETON`, which
/// doctor reads too.
pub use agent_xcode_core::{MARK, SKELETON as VERSION};

/// The agent-xcode commit this binary was built from: a new app's Swift
/// runtime package is pinned to it.
pub const COMMIT: &str = env!("AGENT_XCODE_COMMIT");

/// Modules a new app imports: an app of one of these names would shadow it.
const IMPORTED: [&str; 21] = [
    "AgentXcodeHTTP",
    "AgentXcodeRenderTesting",
    "AppKit",
    "CoreGraphics",
    "CryptoKit",
    "Foundation",
    "HTTPTypes",
    "MetricKit",
    "Observation",
    "OpenAPIRuntime",
    "PhotosUI",
    "StoreKit",
    "StoreKitTest",
    "Swift",
    "SwiftData",
    "SwiftUI",
    "Synchronization",
    "Testing",
    "UIKit",
    "UserNotifications",
    "XCTest",
];

/// What the effect crate found where the app is to go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// Nothing is there.
    Missing,
    /// An empty directory.
    Empty,
    /// A directory holding something.
    NotEmpty,
    /// A file.
    File,
}

/// A file to write: its path inside the app's directory, its contents, and
/// whether it is executable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub path: String,
    pub contents: String,
    pub executable: bool,
}

/// Where an app made `--in-repo` goes in the git repository it is in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// Its directory, `/`-separated from the root.
    pub path: String,
    /// The repository's ADRs, each a path git tracks under a `docs/adr`,
    /// from the root.
    pub adrs: Vec<String>,
}

/// One past the highest number any of `adrs` starts its file name with, so
/// a citation `ADR <n>` names one decision across the repository; 1 when
/// none does.
fn next_adr(adrs: &[String]) -> u32 {
    let mut highest: u32 = 0;
    for adr in adrs {
        let name = adr.rsplit('/').next().unwrap_or_default();
        let digits = name
            .split(|character: char| !character.is_ascii_digit())
            .next();
        if let Some(number) = digits.and_then(number) {
            highest = highest.max(number);
        }
    }
    highest.saturating_add(1)
}

/// What the app chose, checked.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Choices {
    name: String,
    ios: bool,
    macos: bool,
    native: bool,
    min_ios: String,
    min_macos: String,
    bundle_id_prefix: String,
    /// Each capability chosen, in [`CAPABILITIES`]' order.
    with: Vec<&'static str>,
    /// The languages `l10n` seeds its catalog with, the development one
    /// first; none without `l10n`.
    languages: Vec<&'static str>,
    /// The backend's document `api` generates its client from; none
    /// without `api`.
    document: Option<Document>,
    /// Written into a subdirectory of an existing git repository.
    in_repo: bool,
    /// Where it is in that repository; none for an app that is a
    /// repository of its own.
    place: Option<Place>,
    /// Its editions, in the order chosen; none for an app that is one
    /// edition, unnamed.
    editions: Vec<edition::Edition>,
}

/// What `agent-xcode new` asked for writes into `dir`, found as `target`,
/// its runtime pinned to `runtime`, with the document `--openapi` named as
/// the effect crate read it (none when not given) and, with `--in-repo`,
/// `place`, where `dir` is in the git repository it is in (none when it is
/// in none): the files, or every fault at once.
pub fn plan(
    new: &New,
    dir: &str,
    target: Target,
    runtime: &str,
    openapi: Option<Result<Document, Fault>>,
    place: Option<&Place>,
) -> Result<Vec<File>, Vec<Fault>> {
    let place = place.filter(|_| new.in_repo);
    let mut faults = Vec::new();
    if !is_name(&new.name) {
        faults.push(fault(
            Refusal::BadName,
            format!("`{}` is not an app's name", new.name),
            "name it with an ASCII letter, then letters and digits, such as `Tally` or `Notes2`, and not after a module it imports (SwiftUI, UIKit, AppKit, Foundation, Testing)",
        ));
    }
    let (ios, macos) = platforms(&new.platforms, &mut faults);
    let native = match new.ui.as_str() {
        "swiftui" => false,
        "native" => true,
        ui => {
            faults.push(fault(
                Refusal::UnknownUi,
                format!("--ui names `{ui}`, which is no UI"),
                "choose `swiftui` or `native` (UIKit on iOS, AppKit on macOS)",
            ));
            false
        }
    };
    let min_ios = version("--min-ios", "iOS", &new.min_ios, Os::Ios, &mut faults);
    let min_macos = version(
        "--min-macos",
        "macOS",
        &new.min_macos,
        Os::Macos,
        &mut faults,
    );
    if !is_bundle_id_prefix(&new.bundle_id_prefix) {
        faults.push(fault(
            Refusal::BadBundleIdPrefix,
            format!("`{}` is not a bundle identifier's prefix", new.bundle_id_prefix),
            "give a reverse-DNS prefix such as `com.example`: two or more parts of letters, digits and `-`, each starting with a letter, joined by `.`",
        ));
    }
    let (whole, alone) = edition::split(&new.with, &mut faults);
    let with = capability::chosen(&whole, &mut faults);
    let editions = edition::chosen(&new.editions, &alone, &mut faults);
    let languages = l10n::languages(&new.languages, with.contains(&"l10n"), &mut faults);
    let document = api::chosen(with.contains(&"api"), openapi, &mut faults);
    for capability in CAPABILITIES {
        // One of the package's that an edition takes alone is refused above.
        let of_an_edition = OF_AN_EDITION.contains(&capability)
            && alone.iter().any(|(taken, _)| *taken == capability);
        if with.contains(&capability) || of_an_edition {
            let has = |name: &str| with.contains(&name);
            faults.extend(capability::needs(capability, &has, native, "--with"));
        }
    }
    match target {
        Target::Missing | Target::Empty => {}
        Target::NotEmpty => faults.push(fault(
            Refusal::NotEmpty,
            format!("{dir} exists and is not empty"),
            "give --dir a directory that is missing or empty, or move what is in it away",
        )),
        Target::File => faults.push(fault(
            Refusal::NotADirectory,
            format!("{dir} is a file"),
            "give --dir a directory that is missing or empty",
        )),
    }
    if new.in_repo && place.is_none() {
        faults.push(fault(
            Refusal::NotInRepo,
            format!("{dir} is in no git repository, and --in-repo writes into a subdirectory of one"),
            "give --dir a subdirectory of an existing git repository, such as a product repository's `apps/`, or leave out --in-repo to make the app a repository of its own",
        ));
    }
    if !faults.is_empty() {
        return Err(faults);
    }
    let choices = Choices {
        name: new.name.clone(),
        ios,
        macos,
        native,
        min_ios,
        min_macos,
        bundle_id_prefix: new.bundle_id_prefix.clone(),
        with,
        languages,
        document,
        in_repo: new.in_repo,
        place: place.cloned(),
        editions,
    };
    Ok(files(&choices, runtime))
}

/// What `agent-xcode add` writes into an app: each file of the capability
/// the app lacks, and its record, `agent-xcode.toml`, listing it; each file
/// of the capability the app already has, which it leaves as it is; and
/// what is left to do by hand.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Added {
    pub files: Vec<File>,
    /// Paths the app has but its record does not say came from the
    /// capability: the app's own, to be compared by hand.
    pub kept: Vec<String>,
    /// What the capability changes in files the app has, which `add` never
    /// writes: each with its fix.
    pub by_hand: Vec<Finding>,
}

/// What `agent-xcode add <capability>` writes into the app at `dir`, whose
/// `agent-xcode.toml` holds `record` and its `project.yml` `project` (none
/// when it has none), `exists` saying whether the app has a path,
/// `languages` as `new --languages` and `openapi` as `plan`'s: what `new
/// --with` it would have written, or every fault at once.
pub fn add(
    capability: &str,
    languages: &str,
    openapi: Option<Result<Document, Fault>>,
    dir: &str,
    record: Option<&str>,
    project: Option<&str>,
    exists: &impl Fn(&str) -> bool,
) -> Result<Added, Vec<Fault>> {
    let mut faults = Vec::new();
    let chosen = capability::chosen(&[capability], &mut faults);
    let languages = l10n::languages(languages, chosen == ["l10n"], &mut faults);
    let document = api::chosen(chosen == ["api"], openapi, &mut faults);
    let name = record.and_then(recorded_name).filter(|name| is_name(name));
    let (Some(name), Some(record), [capability], true) =
        (name, record, chosen.as_slice(), faults.is_empty())
    else {
        if name.is_none() {
            faults.push(fault(
                Refusal::NotAnApp,
                format!("{dir} holds no agent-xcode.toml naming an app"),
                "give --dir the repository of an app `agent-xcode new` made, where its agent-xcode.toml is",
            ));
        }
        return Err(faults);
    };
    let had = recorded_with(record);
    let native = record.lines().any(|line| line == "ui = \"native\"");
    if !had.contains(capability) {
        let has = |name: &str| had.contains(&name);
        let faults = capability::needs(capability, &has, native, "the app's agent-xcode.toml");
        if !faults.is_empty() {
            return Err(faults);
        }
    }
    let editions = edition::recorded(record);
    // A capability's files are filled from the app's name, its platforms,
    // UI and editions and the capabilities it has, as recorded (one an
    // edition takes alone among them): the test that `add` writes what `new
    // --with` writes fails when one takes more.
    let platforms = recorded_list(record, "platforms");
    let recorded = recorded_list(record, "with");
    let app = |choice: &str| match choice {
        "native" => native,
        "swiftui" => !native,
        "editions" => !editions.is_empty(),
        _ => {
            platforms.contains(&choice)
                || recorded
                    .iter()
                    .any(|item| item.split('@').next() == Some(choice))
        }
    };
    let catalog = l10n::catalog(name, &languages, &app);
    let values = [("{{Name}}", name), ("{{catalog}}", catalog.as_str())];
    // The capability's own sections, and a need of its file the app's;
    // `<capability>@app`, the app's too.
    let on = |chosen: &str| {
        let chosen = chosen.strip_suffix("@app").unwrap_or(chosen);
        chosen == *capability || app(chosen)
    };
    let each = edition::each(
        project.and_then(release::bundle_id).unwrap_or_default(),
        &[*capability],
        &editions,
    );
    let mut added = Added::default();
    // The capability's files, then the document it fetched: each written
    // when the app lacks it. A file of the capability for a platform the app
    // lacks is not its.
    let mut wanted = template::written(&values, &on, &each, |template| {
        template.needs.contains(capability)
    });
    if let Some(document) = &document {
        wanted.push(api::file(name, document));
    }
    if *capability == "telemetry" {
        wanted.extend(telemetry::generated(&wanted, record));
    }
    for file in wanted {
        if !exists(&file.path) {
            added.files.push(file);
        } else if !had.contains(capability) {
            added.kept.push(file.path);
        }
    }
    if !had.contains(capability) {
        added.by_hand = capability::by_hand(capability, name, platforms.contains(&"ios"));
        let mut with = had;
        with.push(capability);
        let mut contents = rerecorded(record, "with", &with_toml(&with, &editions));
        if let Some(document) = &document {
            contents = api::rerecorded(&contents, document);
        }
        contents.push_str(capability::dependencies(capability));
        added.files.push(File {
            path: String::from("agent-xcode.toml"),
            contents,
            executable: false,
        });
    }
    Ok(added)
}

/// What `agent-xcode add edition <name>` writes into the app at `dir`, its
/// record and paths as [`add`]'s: the edition's own files, the
/// package's `Edition` when the app had no editions, and the record listing
/// it; what `new --editions` writes in the app's own files is left by hand.
pub fn add_edition(
    name: &str,
    dir: &str,
    record: Option<&str>,
    exists: &impl Fn(&str) -> bool,
) -> Result<Added, Vec<Fault>> {
    let mut faults = Vec::new();
    let app = record.and_then(recorded_name).filter(|app| is_name(app));
    let mut editions = record.map(edition::recorded).unwrap_or_default();
    if !edition::is_edition(name) {
        faults.push(edition::bad_name(name));
    } else if editions.iter().any(|edition| edition.name == name) {
        faults.push(fault(
            Refusal::BadEdition,
            format!("{dir}/agent-xcode.toml lists the edition `{name}` already"),
            "name an edition the app lacks; its editions are on the line `editions = [...]` of agent-xcode.toml",
        ));
    }
    let (Some(app), Some(record), true) = (app, record, faults.is_empty()) else {
        if app.is_none() {
            faults.push(fault(
                Refusal::NotAnApp,
                format!("{dir} holds no agent-xcode.toml naming an app"),
                "give --dir the repository of an app `agent-xcode new` made, where its agent-xcode.toml is",
            ));
        }
        return Err(faults);
    };
    let first = editions.is_empty();
    editions.push(edition::Edition {
        name: String::from(name),
        with: Vec::new(),
    });
    // Its own files name no bundle identifier: project.yml's is by hand.
    let each = edition::each("", &[], &editions);
    let cases = edition::cases(&editions);
    let values = [("{{Name}}", app), ("{{edition_cases}}", cases.as_str())];
    let on = |chosen: &str| chosen == "editions";
    let mut added = Added::default();
    let only = each.last().map(std::slice::from_ref).unwrap_or_default();
    // The package's `Edition` is written only for the first edition: an app
    // that has it adds a case by hand.
    let wanted = template::written(&values, &on, only, |template| {
        template.needs == ["editions"] && (first || template.path.contains("{{edition}}"))
    });
    for file in wanted {
        if exists(&file.path) {
            added.kept.push(file.path);
        } else {
            added.files.push(file);
        }
    }
    let target = |platform: &str| format!("{app}{}{platform}", edition::titled(name));
    let mut targets = vec![target("")];
    if recorded_list(record, "platforms").contains(&"macos") {
        targets.push(target("Mac"));
    }
    added.by_hand.push(Finding {
        finding: format!(
            "project.yml builds no app of the edition {name} yet: {} is in no target",
            edition::dir(name)
        ),
        fix: format!(
            "in project.yml, add for each platform the edition's app target, its render-test target and its scheme ({}), each app target with `{}` in its sources and the settings `PRODUCT_BUNDLE_IDENTIFIER`, `PRODUCT_MODULE_NAME`, `INFOPLIST_FILE: {}/Info.plist` and `INFOPLIST_KEY_CFBundleDisplayName`, as `agent-xcode new --editions` writes them",
            targets.join(", "),
            edition::dir(name),
            edition::dir(name)
        ),
    });
    if first {
        added.by_hand.push(Finding {
            finding: String::from("the app had no editions, so its model takes no edition and its targets are named for the app alone"),
            fix: format!("give `CounterModel` `edition: Edition`, passed `appEdition` wherever a screen, an entry or a render test makes it, and rename each app, render-test and scheme of project.yml to the edition's ({}), as `agent-xcode new --editions {name}` writes them", targets.join(", ")),
        });
    } else {
        added.by_hand.push(Finding {
            finding: format!("the package's `Edition` has no case `{name}` yet"),
            fix: format!(
                "add `case {name}` to `Edition` in Packages/{app}Kit/Sources/{app}Kit/Edition.swift"
            ),
        });
    }
    added.by_hand.push(Finding {
        finding: format!("gate.sh does not run the render tests of the edition {name} yet"),
        fix: String::from("run `agent-xcode upgrade`, which writes gate.sh whole for the editions agent-xcode.toml lists"),
    });
    added.files.push(File {
        path: String::from("agent-xcode.toml"),
        contents: rerecorded(record, "editions", &edition::editions_toml(&editions)),
        executable: false,
    });
    Ok(added)
}

/// The text of the file at `path` among `files`, none when it is not there.
pub(crate) fn text_of<'a>(files: &'a [File], path: &str) -> Option<&'a str> {
    files
        .iter()
        .find(|file| file.path == path)
        .map(|file| file.contents.as_str())
}

/// The name a record gives its app: its line `name = "<name>"`.
pub(crate) fn recorded_name(record: &str) -> Option<&str> {
    record
        .lines()
        .find_map(|line| line.strip_prefix("name = \""))
        .and_then(|rest| rest.strip_suffix('"'))
}

/// The capabilities a record lists on its line `with = [...]`, none when it
/// has none.
pub(crate) fn recorded_with(record: &str) -> Vec<&'static str> {
    let listed = recorded_list(record, "with");
    CAPABILITIES
        .into_iter()
        .filter(|capability| listed.contains(capability))
        .collect()
}

/// The strings a record lists on its line `<field> = [...]`, none when it
/// has none.
pub(crate) fn recorded_list<'a>(record: &'a str, field: &str) -> Vec<&'a str> {
    let opening = format!("{field} = [");
    record
        .lines()
        .find_map(|line| line.strip_prefix(opening.as_str()))
        .and_then(|rest| rest.strip_suffix(']'))
        .unwrap_or_default()
        .split(',')
        .map(|item| item.trim().trim_matches('"'))
        .filter(|item| !item.is_empty())
        .collect()
}

/// `with` as the record's list: `"store"`, comma-separated, then each
/// capability an edition of `editions` takes alone, `"appstore@cn"`.
fn with_toml(with: &[&str], editions: &[edition::Edition]) -> String {
    let alone = edition::alone_toml(editions);
    toml_list(with.iter().copied().chain(alone.iter().map(String::as_str)))
}

/// `names` as a record's list: `"store", "l10n"`.
pub(crate) fn toml_list<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let quoted: Vec<String> = names.map(|name| format!("\"{name}\"")).collect();
    quoted.join(", ")
}

/// `record` with its line `<field> = [...]` listing `listed`: where the
/// line was, else before the line `skeleton = `, else last.
fn rerecorded(record: &str, field: &str, listed: &str) -> String {
    let line = format!("{field} = [{listed}]\n");
    let opening = format!("{field} = ");
    let had = record.lines().any(|kept| kept.starts_with(&opening));
    let mut written = String::new();
    for kept in record.split_inclusive('\n') {
        if kept.starts_with(&opening) {
            written.push_str(&line);
        } else {
            if !had && kept.starts_with("skeleton = ") {
                written.push_str(&line);
            }
            written.push_str(kept);
        }
    }
    if !written.contains(&line) {
        written.push_str(&line);
    }
    written
}

/// A refusal's fault.
pub(crate) fn fault(code: Refusal, message: String, fix: &str) -> Fault {
    Fault {
        code,
        message,
        fix: String::from(fix),
    }
}

/// Whether an app can be called `name`: an ASCII letter, then letters and
/// digits, at most [`MAX_NAME`], and no module it imports.
pub(crate) fn is_name(name: &str) -> bool {
    name.len() <= MAX_NAME
        && name
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_alphabetic())
        && name.bytes().all(|byte| byte.is_ascii_alphanumeric())
        && !IMPORTED.contains(&name)
}

/// Which of iOS and macOS `list` names, comma-separated; a fault for each
/// name that is no platform (an empty list names one, ``).
fn platforms(list: &str, faults: &mut Vec<Fault>) -> (bool, bool) {
    let (mut ios, mut macos) = (false, false);
    for name in list.split(',').map(str::trim) {
        match name {
            "ios" => ios = true,
            "macos" => macos = true,
            _ => {
                faults.push(fault(
                    Refusal::UnknownPlatform,
                    format!("--platforms names `{name}`, which is no platform"),
                    "choose from `ios` (iPhone and iPad) and `macos`, comma-separated",
                ));
            }
        }
    }
    (ios, macos)
}

/// `given` as a version `<major>.<minor>`, if it is one at or above `os`'s
/// lowest; else a fault naming `flag` and the platform by `name`.
fn version(flag: &str, name: &str, given: &str, os: Os, faults: &mut Vec<Fault>) -> String {
    let (major, minor) = given.split_once('.').unwrap_or((given, "0"));
    let lowest = os.lowest();
    let target = match (number(major), number(minor)) {
        (Some(major), Some(minor)) => Deployment::new(os, major, minor),
        _ => None,
    };
    match target {
        Some(target) => target.written(),
        None => {
            faults.push(Fault {
                code: Refusal::BadVersion,
                message: format!("{flag} is `{given}`, which is no {name} version at or above {lowest}.0"),
                fix: format!("give {flag} a version such as `{lowest}.0`, at or above the runtime's lowest, {name} {lowest}"),
            });
            String::new()
        }
    }
}

/// `digits` as a number, if they are only digits.
fn number(digits: &str) -> Option<u32> {
    if digits.bytes().all(|byte| byte.is_ascii_digit()) {
        digits.parse().ok()
    } else {
        None
    }
}

/// Whether `prefix` is reverse DNS: two or more parts of letters, digits and
/// `-`, each starting with a letter, joined by `.`.
fn is_bundle_id_prefix(prefix: &str) -> bool {
    let mut parts: usize = 0;
    for part in prefix.split('.') {
        let mut bytes = part.bytes();
        let starts = bytes.next().is_some_and(|byte| byte.is_ascii_alphabetic());
        if !starts || !bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'-') {
            return false;
        }
        parts = parts.saturating_add(1);
    }
    parts >= 2
}

/// Every file of the skeleton the app chose, filled and headed.
fn files(choices: &Choices, runtime: &str) -> Vec<File> {
    let mut files = chosen(choices, runtime, |_| true);
    if let Some(document) = &choices.document {
        for file in &mut files {
            if file.path == "agent-xcode.toml" {
                file.contents = api::rerecorded(&file.contents, document);
            }
        }
        files.push(api::file(&choices.name, document));
    }
    if choices.with.contains(&"telemetry") {
        let record = files.iter().find(|file| file.path == "agent-xcode.toml");
        let record = record.map(|file| file.contents.clone()).unwrap_or_default();
        files.extend(telemetry::generated(&files, &record));
        if choices.with.contains(&"compliance")
            || choices
                .editions
                .iter()
                .any(|edition| edition.with.contains(&"compliance"))
        {
            files.extend(compliance::generated(&files, &record));
        }
    }
    files
}

/// Each template the app chose written as `keep` takes, filled and headed.
fn chosen(choices: &Choices, runtime: &str, keep: impl Fn(Mode) -> bool) -> Vec<File> {
    let each = edition::each(&bundle_id(choices), &choices.with, &choices.editions);
    // `<capability>@app` is the app's, as `edition::Each::on` says.
    let on = |name: &str| {
        let name = name.strip_suffix("@app").unwrap_or(name);
        match name {
            "ios" => choices.ios,
            "macos" => choices.macos,
            "native" => choices.native,
            "swiftui" => !choices.native,
            "in_repo" => choices.in_repo,
            "editions" => !choices.editions.is_empty(),
            _ => choices.with.contains(&name) || each.iter().any(|one| one.on(name, &|_| false)),
        }
    };
    let values = values(choices, runtime, &on);
    let values: Vec<(&str, &str)> = values
        .iter()
        .map(|(key, value)| (*key, value.as_str()))
        .collect();
    template::written(&values, &on, &each, |template| keep(template.mode))
}

/// The bundle identifier of the app's first edition: `<prefix>.<name in
/// lowercase>`.
fn bundle_id(choices: &Choices) -> String {
    format!(
        "{}.{}",
        choices.bundle_id_prefix,
        choices.name.to_ascii_lowercase()
    )
}

/// Each placeholder of the templates and its value for `choices`, `on`
/// saying whether a choice was made.
fn values(
    choices: &Choices,
    runtime: &str,
    on: &impl Fn(&str) -> bool,
) -> [(&'static str, String); 23] {
    let both = choices.ios && choices.macos;
    // Each third-party package a capability chosen fetches, declared.
    let mut dependencies = String::new();
    for capability in CAPABILITIES {
        if on(capability) {
            dependencies.push_str(capability::dependencies(capability));
        }
    }
    let platforms_words = match (choices.ios, choices.macos) {
        (true, true) => "iOS, iPadOS and macOS",
        (true, false) => "iOS and iPadOS",
        _ => "macOS",
    };
    let ios_version = format!("iOS {} and later", choices.min_ios);
    let macos_version = format!("macOS {} and later", choices.min_macos);
    let platforms_versions = match (choices.ios, choices.macos) {
        (true, true) => format!("{ios_version}, and {macos_version}"),
        (true, false) => ios_version,
        _ => macos_version,
    };
    let ui_words = match (choices.native, both, choices.ios) {
        (false, _, _) => "SwiftUI",
        (true, true, _) => "native (UIKit and AppKit)",
        (true, false, true) => "native (UIKit)",
        (true, false, false) => "native (AppKit)",
    };
    let platforms_toml = match (choices.ios, choices.macos) {
        (true, true) => "\"ios\", \"macos\"",
        (true, false) => "\"ios\"",
        _ => "\"macos\"",
    };
    let (model_args, kit_model_args, model_parameters) = match choices.editions.first() {
        Some(first) => (
            String::from("edition: appEdition"),
            format!("edition: .{}", first.name),
            String::from("edition: Edition, "),
        ),
        None => (String::new(), String::new(), String::new()),
    };
    [
        ("{{Name}}", choices.name.clone()),
        (
            "{{in_repo_path}}",
            choices
                .place
                .as_ref()
                .map(|place| format!("{}/", place.path))
                .unwrap_or_default(),
        ),
        (
            "{{adr}}",
            format!(
                "{:04}",
                choices
                    .place
                    .as_ref()
                    .map_or(1, |place| next_adr(&place.adrs))
            ),
        ),
        ("{{bundle_id_prefix}}", choices.bundle_id_prefix.clone()),
        (
            "{{editions_toml}}",
            edition::editions_toml(&choices.editions),
        ),
        ("{{edition_cases}}", edition::cases(&choices.editions)),
        ("{{model_args}}", model_args),
        ("{{kit_model_args}}", kit_model_args),
        ("{{model_parameters}}", model_parameters),
        ("{{min_ios}}", choices.min_ios.clone()),
        ("{{min_macos}}", choices.min_macos.clone()),
        ("{{runtime}}", String::from(runtime)),
        (
            "{{runtime_url}}",
            String::from(agent_xcode_core::RUNTIME_URL),
        ),
        ("{{skeleton}}", VERSION.to_string()),
        ("{{platforms_toml}}", String::from(platforms_toml)),
        (
            "{{ui}}",
            String::from(if choices.native { "native" } else { "swiftui" }),
        ),
        ("{{platforms_words}}", String::from(platforms_words)),
        ("{{platforms_versions}}", platforms_versions),
        ("{{ui_words}}", String::from(ui_words)),
        ("{{with_toml}}", with_toml(&choices.with, &choices.editions)),
        (
            "{{development_language}}",
            String::from(choices.languages.first().copied().unwrap_or("en")),
        ),
        (
            "{{catalog}}",
            l10n::catalog(&choices.name, &choices.languages, on),
        ),
        ("{{dependencies}}", dependencies),
    ]
}

#[cfg(test)]
mod tests;
