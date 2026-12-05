//! What `agent-xcode` decides: each command as data (a `Request`), what it
//! answers (an `Answer`) and why it refuses (a `Refusal`). Pure: no I/O;
//! Flux checks every function, none trusted or ignored.

// Flux's refinements of the standard library: without them a slice has no
// length Flux knows of. Both are empty outside Flux.
extern crate flux_alloc;
extern crate flux_core;

use serde::{Deserialize, Serialize};

pub mod pool;

/// The binary's name, as its messages write it.
pub const BINARY: &str = "agent-xcode";

agent_help::binary!(BINARY);

/// A command, as data: what the binary parsed, and the body of its HTTP call.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum Request {
    /// `agent-xcode new`.
    New(New),
    /// `agent-xcode add`.
    Add(Add),
    /// `agent-xcode upgrade`.
    Upgrade(Upgrade),
    /// `agent-xcode doctor`.
    Doctor(Doctor),
    /// `agent-xcode inventory`.
    Inventory(Inventory),
    /// `agent-xcode api`.
    Api(Api),
    /// `agent-xcode release`.
    Release(Release),
    /// `agent-xcode simulator`.
    Simulator(Simulator),
    /// `agent-xcode store`.
    Store(Store),
}

/// What `agent-xcode store` was asked for: one action on the app's listing
/// in App Store Connect.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Store {
    pub action: StoreAction,
    /// The app's repository; `.` when not given.
    pub dir: Option<String>,
    /// The edition, a directory of the app's `store/`; every one when not
    /// given.
    pub edition: Option<String>,
}

/// An action of `agent-xcode store`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum StoreAction {
    /// `store push`: the listing and the screenshots App Store Connect
    /// holds made what the app's `store/` says; with `dry_run`, only how
    /// they differ.
    Push { dry_run: bool },
    /// `store shots`: the screenshots taken, each language on each size.
    Shots,
    /// `store status`: each edition's newest version on each platform, and
    /// where it is in review.
    Status,
    /// `store submit`: the editable version submitted for review; `owner`
    /// the flag that says the owner runs it.
    Submit { owner: bool },
    /// `store publish`: the version that passed review released on the App
    /// Store; `owner` as `submit`'s.
    Publish { owner: bool },
}

/// What `agent-xcode release` was asked for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    /// The version to release, `v1.2.3` or `1.2.3`, as factorium's cut
    /// gives it.
    pub version: String,
    /// The app's repository; `.` when not given.
    pub dir: Option<String>,
    /// Archive and export, upload nothing.
    pub dry_run: bool,
}

/// What `agent-xcode simulator` was asked for: one action on the pool of
/// booted simulators gates lease.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Simulator {
    /// `simulator lease`: a booted device of `runtime` and `device_type`,
    /// the newest iOS runtime and the first iPhone when not given, leased to
    /// `holder`, the process that called it when not given.
    Lease {
        runtime: Option<String>,
        device_type: Option<String>,
        holder: Option<u32>,
    },
    /// `simulator release`: `udid` reset, then idle for `idle` seconds.
    Release { udid: String, idle: u64 },
    /// `simulator status`: every device of the pool.
    Status,
    /// `simulator reap`: after `after` seconds, each device idle past its
    /// time shut down and deleted.
    Reap { after: u64 },
}

/// What `agent-xcode api` was asked for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Api {
    /// The app's repository; `.` when not given.
    pub dir: Option<String>,
    /// Where to fetch the backend's OpenAPI document, a path or an
    /// `http(s)` URL; the one `agent-xcode.toml` records when empty.
    pub openapi: String,
}

/// What `agent-xcode inventory` was asked for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inventory {
    /// The app's repository; `.` when not given.
    pub dir: Option<String>,
}

/// What `agent-xcode doctor` was asked for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Doctor {
    /// The app's repository; `.` when not given.
    pub dir: Option<String>,
}

/// What `agent-xcode new` was asked for, as given: checked whole by the
/// skeleton, so every fault is named at once.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct New {
    /// The app's name.
    pub name: String,
    /// Where to write it; `./<name>` when not given.
    pub dir: Option<String>,
    /// The platforms, comma-separated.
    pub platforms: String,
    /// The UI: `swiftui` or `native`.
    pub ui: String,
    /// The lowest iOS it runs on.
    pub min_ios: String,
    /// The lowest macOS it runs on.
    pub min_macos: String,
    /// What its bundle identifier starts with.
    pub bundle_id_prefix: String,
    /// The capabilities, comma-separated, each the whole app's or, as
    /// `<capability>@<edition>`, one edition's; none when empty.
    pub with: String,
    /// The editions, comma-separated: one app target per platform each,
    /// sharing the package; none when empty, the app then being one
    /// edition, unnamed.
    pub editions: String,
    /// The languages `l10n` seeds its catalog with, comma-separated, the
    /// development language first; `en` when empty.
    pub languages: String,
    /// With `api`, where to fetch the backend's OpenAPI document, a path or
    /// an `http(s)` URL; none when empty.
    pub openapi: String,
    /// `dir` is a subdirectory of an existing git repository, which keeps
    /// what a repository has one of.
    pub in_repo: bool,
    /// Write nothing; answer what would be written.
    pub dry_run: bool,
}

/// What `agent-xcode add` was asked for, as given.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Add {
    /// The capability to add, or `edition`.
    pub capability: String,
    /// For `edition`, the edition's name; empty for a capability.
    pub name: String,
    /// The languages `l10n` seeds its catalog with, as `New`'s.
    pub languages: String,
    /// The backend's OpenAPI document `api` generates its client from, as
    /// `New`'s.
    pub openapi: String,
    /// The app's repository; `.` when not given.
    pub dir: Option<String>,
    /// Write nothing; answer what would be written.
    pub dry_run: bool,
}

/// What `agent-xcode upgrade` was asked for, as given.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Upgrade {
    /// The app's repository, or its subdirectory for an app made
    /// `--in-repo`; `.` when not given.
    pub dir: Option<String>,
    /// Write nothing; answer what would be written.
    pub dry_run: bool,
}

/// What a command answers: the one JSON object it prints.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Answer {
    /// `new`'s answer, and `add`'s and `upgrade`'s: every file it wrote (or would write),
    /// and what the app still lacks, each with its fix.
    New {
        written: Vec<String>,
        findings: Vec<Finding>,
    },
    /// `doctor`'s answer: each drift from the rules, with its rule and fix.
    Doctor { findings: Vec<Drift> },
    /// `inventory`'s answer: each screen the render tests drew.
    Inventory { screens: Vec<Screen> },
    /// `release`'s answer: the version and build it stamped, what it
    /// exported, each build it uploaded, and what it left undone.
    Release {
        version: String,
        build: String,
        exported: Vec<String>,
        uploaded: Vec<Uploaded>,
        findings: Vec<Finding>,
    },
    /// `simulator lease`'s answer: the device leased.
    Leased { udid: String },
    /// `simulator release`'s answer: the device released, and each app its
    /// lease installed, uninstalled.
    Released {
        released: String,
        uninstalled: Vec<String>,
    },
    /// `simulator status`'s answer: every device of the pool.
    Pool { devices: Vec<pool::Device> },
    /// `simulator reap`'s answer: each device shut down and deleted.
    Reaped { reaped: Vec<String> },
    /// `store push`'s answer: each field that differed, whether it was
    /// pushed, and what was left undone.
    Pushed {
        changes: Vec<Change>,
        pushed: bool,
        findings: Vec<Finding>,
    },
    /// `store shots`' answer: each screenshot taken, and what was left
    /// undone.
    Shots {
        shots: Vec<Shot>,
        findings: Vec<Finding>,
    },
    /// `store status`' answer: each edition's newest version on each
    /// platform.
    Versions { versions: Vec<Version> },
    /// `store submit`'s answer: each version submitted for review.
    Submitted { submitted: Vec<Version> },
    /// `store publish`'s answer: each version released on the App Store.
    Published { published: Vec<Version> },
    /// A refused command: what went wrong, every fault at once.
    Refused { error: String, faults: Vec<Fault> },
}

/// One field of a listing that differs from what App Store Connect holds:
/// its edition, its platform (none for what every platform shares: the
/// name, the subtitle and the privacy policy), its language as App Store
/// Connect names it, the field, what App Store Connect held (none when
/// unset) and what the app's `store/` says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub edition: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub platform: Option<String>,
    pub locale: String,
    pub field: String,
    pub was: Option<String>,
    pub now: String,
}

/// A screenshot `store shots` took: its language, the display App Store
/// Connect files it under, its scene, and its PNG, a path in the
/// repository.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shot {
    pub locale: String,
    pub display: String,
    pub scene: String,
    pub png: String,
}

/// A version of an edition on a platform, as App Store Connect names
/// them, and its state there (`appStoreState`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Version {
    pub edition: String,
    pub platform: String,
    pub version: String,
    pub state: String,
}

/// A build `release` uploaded, once App Store Connect processed it for
/// TestFlight: its platform, as App Store Connect names it, its id there
/// and its processing state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Uploaded {
    pub platform: String,
    pub build: String,
    pub processing: String,
}

/// What `new` found the new app still lacks, and the line that fixes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    pub finding: String,
    pub fix: String,
}

/// Where an app's repository drifts from a rule: the rule, the file (its
/// path in the repository) and the line there when one line is it, what was
/// found, and how to fix it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Drift {
    pub rule: Rule,
    pub file: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    pub finding: String,
    pub fix: String,
}

/// One screen a render test drew, as `inventory` answers it: the name
/// `render` was given, the test's file and the PNG's (each a path in the
/// repository when it is in it), and the accessibility identifiers on
/// screen, each once, in the order the harness walked them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Screen {
    pub name: String,
    pub file: String,
    pub png: String,
    pub identifiers: Vec<String>,
}

/// A rule `agent-xcode doctor` reads an app's repository for.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, agent_help::Help,
)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    /// The repository holds no Xcode project, neither a `project.yml` nor a `.xcodeproj`, so the rules that read one have nothing to read.
    Project,
    /// A `project.pbxproj` is committed beside the `project.yml` it is generated from ([shape](help:shape)).
    Pbxproj,
    /// The project depends on no local Swift package to hold the app's logic, or names one whose `Package.swift` is not there ([shape](help:shape)).
    LogicPackage,
    /// A source of a local package the project depends on imports SwiftUI, UIKit or AppKit ([shape](help:shape)).
    UiImport,
    /// A SwiftData `@Model` that no `VersionedSchema` lists in its `models`, `@Model` types with no `SchemaMigrationPlan` in the repository, or a `ModelContainer(` (or `.modelContainer(for:`) made with no `migrationPlan:` ([shape](help:shape)).
    SwiftdataVersion,
    /// A module that opens an SQLite database (`sqlite3_open`) and nowhere reads or writes its `user_version` ([shape](help:shape)).
    SqliteVersion,
    /// `@unchecked Sendable`, `nonisolated(unsafe)`, `@preconcurrency`, `MainActor.assumeIsolated` or `Task.detached` with no comment on its line or just above it saying why it is right ([concurrency](help:concurrency)).
    UnsafeConcurrency,
    /// `DispatchQueue` (`.main` among them), `DispatchSemaphore` or `DispatchGroup` in the code; old interop code that keeps one behind a function is a `[[departure]]` ([concurrency](help:concurrency)).
    Gcd,
    /// A line, not a comment, that [current-swiftui](help:current-swiftui)'s scan finds: an API with a current replacement.
    CurrentSwiftui,
    /// A break of [current-swiftui](help:current-swiftui)'s SwiftUI rules a line shows: an `@State var` that is not `private`, a `ForEach` over `.indices` or `\.offset`, an `@Entry` whose default is made by a type's initializer (`Date()`, `UUID()`, `Model()`).
    SwiftuiState,
    /// `gate.sh`, and the scripts it names, run no `xcodebuild test`, so no gate runs the render tests; or there is no `gate.sh` ([render](help:render)).
    RenderGate,
    /// A test target of the project is in no scheme's test action, so no `xcodebuild test -scheme` runs it ([shape](help:shape)).
    SchemeTests,
    /// A test of a local package the project depends on imports XCTest, not Swift Testing ([current-swiftui](help:current-swiftui)).
    Xctest,
    /// A break of [current-swiftui](help:current-swiftui)'s Swift Testing rules: a `@Test` function named `test…`, an `#expect(!…)`, a `func setUp(` in a file that imports Testing.
    SwiftTesting,
    /// A UI test that finds an element by position or by a bar one device size lacks: `.tabBars`, `element(boundBy:`, a tap at `coordinate(withNormalizedOffset:` ([build-and-test](help:build-and-test)).
    UiTestQuery,
    /// The Swift language mode or the strict-concurrency level is lowered: `SWIFT_VERSION` below 6 or `SWIFT_STRICT_CONCURRENCY` other than `complete` in the project, a `Package.swift` whose tools version is below 6 or whose language modes name `.v5`, or a flag that does the same ([concurrency](help:concurrency)).
    LanguageMode,
    /// A local package's `Package.swift` names a platform's version other than the project's `deploymentTarget` for it ([platforms](help:platforms)).
    DeploymentTarget,
    /// An `#available` or `#unavailable` names one of iOS and macOS but not the other, in an app with targets for both ([platforms](help:platforms)).
    AvailablePlatforms,
    /// A `.storyboard` or `.xib` is in the repository, a launch screen's among them ([uikit-appkit](help:uikit-appkit)).
    Storyboard,
    /// A model (`.mlmodel`, `.mlpackage`, `.mlmodelc`) is committed, or a single file over 5 MB ([prohibitions](help:prohibitions)).
    CommittedData,
    /// An `xcodebuild` run of the gate lacks `-derivedDataPath` or `-clonedSourcePackagesDirPath`, or names its simulator by `name=` and not `id=`; a line of the gate uses the `booted` simulator; or the gate leases one (`agent-xcode simulator lease`) and no `trap` releases it ([build-and-test](help:build-and-test)).
    GateIsolation,
    /// The gate signs with an identity (`CODE_SIGN_IDENTITY` other than `-`), a team, a profile or a certificate ([build-and-test](help:build-and-test)).
    GateSigning,
    /// `gate.sh`, or a script it runs, is not executable (`100755`) ([hand-in](help:hand-in)).
    GateExecutable,
    /// `factorium.toml`'s `[gate] resources` names a resource this host's factorium declares none of, so factorium refuses the gate before it runs a test; never on a host without factorium.
    GateResource,
    /// The app depends on swift-snapshot-testing and its gate does not set `SNAPSHOT_TESTING_RECORD=never` ([render](help:render)).
    SnapshotRecord,
    /// A package from outside the repository that is neither Apple's nor agent-xcode's runtime has no `[[dependency]]` in `agent-xcode.toml` with its `name`, `why` and `license` ([beliefs](help:beliefs)).
    ThirdParty,
    /// A `[[departure]]` of `agent-xcode.toml` names no rule of this table, or its `adr` is no file of the repository: it declares nothing.
    Departure,
}

/// One reason a command was refused: its code, what happened, its fix.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fault {
    pub code: Refusal,
    pub message: String,
    pub fix: String,
}

/// Why `agent-xcode` refused a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, agent_help::Help)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    /// The arguments do not parse: the message names what is wrong, and the command's `--help` says what it takes.
    Usage,
    /// The name is not one an app can have: an ASCII letter, then letters and digits, at most {const:MAX_NAME} characters, and not the name of a module the app imports, since it names the app's targets, its package and its Swift types.
    BadName,
    /// `--platforms` names a platform there is not, or none: the platforms are `ios` and `macos`.
    UnknownPlatform,
    /// `--ui` names a UI there is not: the UIs are `swiftui` and `native`.
    UnknownUi,
    /// `--min-ios` or `--min-macos` is not a version such as `18.0`, or is below the lowest the runtime builds for, iOS 18 and macOS 15.
    BadVersion,
    /// `--bundle-id-prefix` is not a reverse-DNS prefix such as `com.example`: two or more parts of letters, digits and `-`, each starting with a letter, joined by `.`.
    BadBundleIdPrefix,
    /// The target directory exists and holds something: `new` writes only into a directory that is missing or empty, so it never overwrites anything.
    NotEmpty,
    /// The target is a file, not a directory.
    NotADirectory,
    /// `new --in-repo`, and the target directory is in no git repository: `--in-repo` writes the app into a subdirectory of an existing one.
    NotInRepo,
    /// `--with` or `add` names a capability there is not: the capabilities are {const:CAPABILITIES}.
    UnknownCapability,
    /// `--languages` names a language agent-xcode has no words for (it seeds {const:LANGUAGES}), names one twice, or is given without `l10n` in `--with`.
    BadLanguages,
    /// `--editions` or `add edition` names an edition that is no lowercase name (an ASCII letter, then lowercase letters and digits, at most 16, no Swift keyword), names one twice or one the app has already; or `--with <capability>@<edition>` names an edition `--editions` lacks, or a capability of the package ({const:WHOLE_APP}), which is the whole app's.
    BadEdition,
    /// `--openapi` is missing with `api` in `--with` (or for `add api`), is given without it, or names a file or URL that could not be read or holds no OpenAPI 3 document: a JSON object whose `openapi` starts `3.` and which has `paths`, as an agent-cli tool's `help openapi` answers.
    BadOpenapi,
    /// `api`'s directory holds an app whose `agent-xcode.toml` lists no `api` in `with`: it has no client to generate again.
    NoApi,
    /// `add`'s, `upgrade`'s or `release`'s directory holds no app `agent-xcode new` made: it has no `agent-xcode.toml`, or one that names no app, or, for `release`, no `project.yml` with `MARKETING_VERSION`, `CURRENT_PROJECT_VERSION` and the app's `PRODUCT_BUNDLE_IDENTIFIER`.
    NotAnApp,
    /// `upgrade`'s directory holds no `agent-xcode.toml` recording a `skeleton`: it rewrites only what `agent-xcode new` wrote, and `agent-xcode doctor` answers how an app made by hand drifts from the rules.
    NoSkeleton,
    /// `agent-xcode.toml` records a skeleton newer than this agent-xcode's, {const:SKELETON}: upgrade agent-xcode first.
    NewerSkeleton,
    /// `doctor --dir` or `inventory --dir` names no directory.
    NoRepository,
    /// `release`'s version is not one App Store Connect takes: one to three integers joined by `.`, such as `1.2.3`, with or without a leading `v`.
    BadRelease,
    /// `release` without `--dry-run`, or `store` but for `shots`, lacks a credential it reads from the environment, each named: `ASC_KEY_ID`, `ASC_ISSUER_ID`, `ASC_PRIVATE_KEY_B64` (the App Store Connect API key's `.p8`, base64) and, for `release`, `APPLE_DEV_TEAM`; or the key is no `.p8` it could sign with.
    NoCredentials,
    /// App Store Connect holds no app record with the app's bundle identifier: an app record is made only in App Store Connect, by a person, never through its API.
    NoAppRecord,
    /// `xcodegen generate`, `xcodebuild archive`, `xcodebuild -exportArchive` or `store shots`' `xcodebuild test` failed: the message names the step and its last error, the fix where its whole log is.
    BuildFailed,
    /// App Store Connect refused the upload, or failed to process the build, or did not finish within the time `release` waits: the message holds what it answered.
    UploadFailed,
    /// `simulator lease` found no iOS runtime or iPhone device type in this Xcode, or none of the `--runtime` or `--device-type` given.
    NoSimulator,
    /// `simctl` failed on a device of the pool: its create, its boot, its check that it answers or its reset, twice for a lease; the message says what it said, and a device that failed is deleted.
    SimulatorFailed,
    /// `simulator release` names a device the pool holds no lease of: it was never leased, was released already, or was reaped.
    NotLeased,
    /// `store`'s directory holds no `store/` with a listing, or one malformed: an edition with no `<locale>.toml`, a file that is no TOML, a key that is none of a listing's fields, a field over App Store Connect's limit, a `screenshots.toml` with no scenes, or an `--edition` that is no directory of it. Each fault names the file.
    BadStore,
    /// App Store Connect refused a read or a change of the listing or its screenshots, or a screenshot it processed failed: the message holds what it answered.
    StoreFailed,
    /// A screenshot `store shots` took, or `store push` would upload, is missing, is no PNG, or is not a size App Store Connect takes for its display: the message names the file and its size.
    BadScreenshot,
    /// `store submit` or `store publish` was run without `--owner`, or under a factorium worker (`FACTORIUM_WORKER` is set): only the owner submits for review and releases.
    NotTheOwner,
    /// `inventory --dir` holds no render test's output, no `<name>.json` beside a `<name>.png`: its render tests have not run on the iOS simulator, or ran on a runtime that writes no `<name>.json`.
    NotRendered,
}

/// Where agent-xcode's runtime package is fetched from: what an app's
/// `project.yml` pins, and the one package from outside an app that is not
/// third-party to it.
pub const RUNTIME_URL: &str = "https://github.com/sunfmin/agent-xcode";

/// The longest name an app may have.
pub const MAX_NAME: usize = 40;

impl Refusal {
    /// The exit code a command refused for this reason exits with.
    pub fn exit_code(self) -> ExitCode {
        match self {
            Refusal::Usage => ExitCode::new(2),
            _ => ExitCode::new(1),
        }
    }
}

/// An exit code: 0 for an answer, 1 to 125 for a refusal, so it never
/// reads as a signal or a shell's own code.
#[flux_rs::refined_by(code: int)]
#[flux_rs::invariant(code <= 125)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExitCode {
    #[field(u8[code])]
    code: u8,
}

impl ExitCode {
    /// What every answer that is not a refusal exits with.
    pub const ANSWERED: ExitCode = ExitCode { code: 0 };

    /// The only way to make an exit code: Flux refuses one past 125.
    #[flux_rs::sig(fn(code: u8{code <= 125}) -> ExitCode[code])]
    pub const fn new(code: u8) -> ExitCode {
        ExitCode { code }
    }

    /// The code, for the process to exit with.
    pub fn get(self) -> u8 {
        self.code
    }
}

impl Answer {
    /// The answer when the arguments did not parse: `message` says why.
    pub fn usage(message: String) -> Answer {
        let fault = Fault {
            code: Refusal::Usage,
            message,
            fix: format!("run `{BINARY} --help`, then the command with what it takes"),
        };
        Answer::refused(vec![fault])
    }

    /// A refusal naming every fault at once.
    pub fn refused(faults: Vec<Fault>) -> Answer {
        let error = match (faults.len(), faults.first()) {
            (1, Some(fault)) => fault.message.clone(),
            _ => String::from("the command was refused: see each fault"),
        };
        Answer::Refused { error, faults }
    }

    /// The exit code: derived here, so a local run and a remote call exit
    /// the same.
    pub fn exit_code(&self) -> ExitCode {
        match self {
            Answer::Refused { faults, .. } => match faults.first() {
                Some(fault) => fault.code.exit_code(),
                None => ExitCode::new(1),
            },
            _ => ExitCode::ANSWERED,
        }
    }
}

/// A platform an app targets, as `new --platforms` names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Os {
    Ios,
    Macos,
}

impl Os {
    /// The lowest major version agent-xcode's Swift runtime builds for here,
    /// and so a new app's (ADR 0001): iOS 18, macOS 15.
    #[flux_rs::sig(fn(Os) -> u32{v: 15 <= v})]
    pub fn lowest(self) -> u32 {
        match self {
            Os::Ios => 18,
            Os::Macos => 15,
        }
    }
}

/// A deployment target, `<major>.<minor>`: never below its platform's
/// lowest, since the only way to make one checks it.
#[flux_rs::refined_by(major: int, lowest: int)]
#[flux_rs::invariant(15 <= lowest && lowest <= major)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Deployment {
    #[field(u32[major])]
    major: u32,
    #[field(u32[lowest])]
    lowest: u32,
    #[field(u32)]
    minor: u32,
}

impl Deployment {
    /// `major.minor` on `os`, or none when it is below `os`'s lowest.
    pub fn new(os: Os, major: u32, minor: u32) -> Option<Deployment> {
        let lowest = os.lowest();
        if major >= lowest {
            Some(Deployment {
                major,
                lowest,
                minor,
            })
        } else {
            None
        }
    }

    /// As project.yml and Package.swift write it: `18.0`.
    pub fn written(self) -> String {
        format!("{}.{}", self.major, self.minor)
    }
}
