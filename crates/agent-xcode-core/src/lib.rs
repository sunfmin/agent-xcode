//! What `agent-xcode` decides: each command as data (a `Request`), what it
//! answers (an `Answer`) and why it refuses (a `Refusal`). Pure: no I/O;
//! Flux checks every function, none trusted or ignored. Only each type's
//! JSON Schema, for `help openapi`, is derived where Flux does not look:
//! `schemars` unwraps a JSON literal Flux cannot prove, and `verify.sh
//! --gate` refuses any other code behind `not(flux)`.

// Flux's refinements of the standard library: without them a slice has no
// length Flux knows of. Both are empty outside Flux.
extern crate flux_alloc;
extern crate flux_core;

use serde::{Deserialize, Serialize};

/// The binary's name, as its messages write it.
pub const BINARY: &str = "agent-xcode";

agent_help::binary!(BINARY);

/// A command, as data: what the binary parsed, and the body of its HTTP call.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(not(flux), derive(schemars::JsonSchema))]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum Request {
    /// `agent-xcode new`.
    New(New),
    /// `agent-xcode add`.
    Add(Add),
    /// `agent-xcode doctor`.
    Doctor,
}

/// What `agent-xcode new` was asked for, as given: checked whole by the
/// skeleton, so every fault is named at once.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(not(flux), derive(schemars::JsonSchema))]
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
    /// The capabilities, comma-separated; none when empty.
    pub with: String,
    /// The languages `l10n` seeds its catalog with, comma-separated, the
    /// development language first; `en` when empty.
    pub languages: String,
    /// Write nothing; answer what would be written.
    pub dry_run: bool,
}

/// What `agent-xcode add` was asked for, as given.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(not(flux), derive(schemars::JsonSchema))]
pub struct Add {
    /// The capability to add.
    pub capability: String,
    /// The languages `l10n` seeds its catalog with, as `New`'s.
    pub languages: String,
    /// The app's repository; `.` when not given.
    pub dir: Option<String>,
    /// Write nothing; answer what would be written.
    pub dry_run: bool,
}

/// What a command answers: the one JSON object it prints.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(not(flux), derive(schemars::JsonSchema))]
#[serde(untagged)]
pub enum Answer {
    /// `new`'s answer, and `add`'s: every file it wrote (or would write),
    /// and what the app still lacks, each with its fix.
    New {
        written: Vec<String>,
        findings: Vec<Finding>,
    },
    /// `doctor`'s answer: each finding with its fix.
    Doctor { findings: Vec<Finding> },
    /// A refused command: what went wrong, every fault at once.
    Refused { error: String, faults: Vec<Fault> },
}

/// What `doctor` found, and the line that fixes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(not(flux), derive(schemars::JsonSchema))]
pub struct Finding {
    pub finding: String,
    pub fix: String,
}

/// One reason a command was refused: its code, what happened, its fix.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(not(flux), derive(schemars::JsonSchema))]
pub struct Fault {
    pub code: Refusal,
    pub message: String,
    pub fix: String,
}

/// Why `agent-xcode` refused a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, agent_help::Help)]
#[cfg_attr(not(flux), derive(schemars::JsonSchema))]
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
    /// `--with` or `add` names a capability there is not: the capabilities are {const:CAPABILITIES}.
    UnknownCapability,
    /// `--languages` names a language agent-xcode has no words for (it seeds {const:LANGUAGES}), names one twice, or is given without `l10n` in `--with`.
    BadLanguages,
    /// `add`'s directory holds no app `agent-xcode new` made: it has no `agent-xcode.toml`, or one that names no app.
    NotAnApp,
}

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
