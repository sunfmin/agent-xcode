//! `agent-xcode release`: runs the app's gate drawing every language, then
//! stamps the version and a build number into the app's `project.yml`, generates the project, archives and exports each
//! platform for App Store Connect, signed in a keychain of the run's own, then
//! uploads each package through App Store Connect's API and waits until
//! TestFlight has processed it. With `--dry-run` it uploads nothing, and puts
//! back `project.yml` and each `Package.resolved` when it ends; with no
//! credentials too, it archives with signing off and stops there.

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant},
};

use agent_xcode_core::{Answer, Fault, Finding, Refusal, Release, Released, Uploaded};
use agent_xcode_skeleton::{
    connect::{self, State},
    release::{self, Archive, Key, Plan},
};

use crate::connect::{Client, KEY, md5, no_key, now, private, secret};

/// The credentials a release reads from its environment, as the optokens
/// profile `apple-dev-signing` holds them.
const CREDENTIALS: [&str; 6] = [
    KEY[0],
    KEY[1],
    KEY[2],
    "APPLE_DEV_TEAM",
    "APPLE_DEV_P12_B64",
    "APPLE_DEV_P12_PASSWORD",
];

/// The longest `release` waits for App Store Connect to process one build.
const PROCESSING: Duration = Duration::from_secs(45 * 60);

/// How often it asks while it waits.
const POLL: Duration = Duration::from_secs(20);

/// Answers `agent-xcode release`.
pub fn release(asked: &Release) -> Answer {
    let dir = PathBuf::from(asked.dir.clone().unwrap_or_else(|| String::from(".")));
    let record = fs::read_to_string(dir.join("agent-xcode.toml")).ok();
    let project = fs::read_to_string(dir.join("project.yml")).ok();
    let build = now().to_string();
    let plan = match release::plan(
        &asked.version,
        &build,
        &dir.display().to_string(),
        record.as_deref(),
        project.as_deref(),
    ) {
        Ok(plan) => plan,
        Err(faults) => return Answer::refused(faults),
    };
    let credentials = credentials();
    let missing: Vec<&str> = CREDENTIALS
        .iter()
        .zip(&credentials)
        .filter(|(_, value)| value.is_none())
        .map(|(name, _)| *name)
        .collect();
    let mut findings = Vec::new();
    let signed = match (missing.is_empty(), asked.dry_run) {
        (true, _) => true,
        (false, true) => {
            findings.push(Finding {
                finding: format!(
                    "archived with signing off and exported nothing: the environment lacks {}",
                    missing.join(", ")
                ),
                fix: String::from(
                    "run it with the credentials, `(eval \"$(optokens env apple-dev-signing)\"; agent-xcode release <version> --dry-run)`, to archive signed and export too",
                ),
            });
            false
        }
        (false, false) => {
            return Answer::refused(vec![Fault {
                code: Refusal::NoCredentials,
                message: format!("the environment lacks {}", missing.join(", ")),
                fix: String::from(
                    "run it as factorium's cut does, `(eval \"$(optokens env apple-dev-signing)\"; agent-xcode release <version>)`",
                ),
            }]);
        }
    };
    // A dry run writes nothing the app's tree tracks: what it stamps and
    // what its build resolves are put back when it ends, refused or not.
    let _kept = asked.dry_run.then(|| Kept {
        dir: &dir,
        files: kept(&dir)
            .into_iter()
            .filter_map(|path| fs::read(&path).ok().map(|bytes| (path, bytes)))
            .collect(),
    });
    let mut ran = Vec::new();
    if let Err(fault) = render_all(&dir, &mut ran) {
        return Answer::refused(vec![fault]);
    }
    if let Err(fault) = put(&dir.join("project.yml"), &plan.project) {
        return Answer::refused(vec![fault]);
    }
    if let Err(fault) = step(
        &dir,
        "xcodegen",
        &[String::from("generate")],
        "generate",
        &mut ran,
    ) {
        return Answer::refused(vec![fault]);
    }
    let outcome = if signed {
        let values: Vec<String> = credentials.into_iter().flatten().collect();
        Signing::open(&values)
            .and_then(|signing| each_platform(&dir, &plan, Some(&signing), asked.dry_run, &mut ran))
    } else {
        each_platform(&dir, &plan, None, true, &mut ran)
    };
    match outcome {
        Ok((exported, uploaded)) => Answer::Release(Box::new(Released {
            version: plan.version,
            build: plan.build,
            exported: exported
                .iter()
                .map(|path| dir.join(path).display().to_string())
                .collect(),
            uploaded,
            findings,
            ran,
        })),
        Err(fault) => Answer::refused(vec![fault]),
    }
}

/// Each of [`CREDENTIALS`] from the environment, none where unset or empty.
fn credentials() -> Vec<Option<String>> {
    CREDENTIALS
        .iter()
        .map(|name| env::var(name).ok().filter(|value| !value.is_empty()))
        .collect()
}

/// The variable the app's gate reads for the languages its render tests
/// draw (`agent-xcode help l10n`), and what draws every one.
const RENDER_LANGUAGES: (&str, &str) = ("RENDER_LANGUAGES", "all");

/// Runs the app's `gate.sh` drawing every language the app ships, before
/// anything is built: a layout broken in a language the gates' default
/// leaves out is found before it reaches a user. The `agent-xcode` it runs
/// first on the `PATH` is this one, so its `doctor` holds the app to the
/// rules this release knows.
fn render_all(dir: &Path, ran: &mut Vec<String>) -> Result<(), Fault> {
    let gate = env::current_dir()
        .map(|here| here.join(dir).join("gate.sh"))
        .unwrap_or_else(|_| dir.join("gate.sh"));
    let path = env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
        .into_iter()
        .chain(env::var_os("PATH").iter().flat_map(env::split_paths))
        .collect::<Vec<_>>();
    let path = env::join_paths(path)
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_default();
    let envs = [
        (
            String::from(RENDER_LANGUAGES.0),
            String::from(RENDER_LANGUAGES.1),
        ),
        (String::from("PATH"), path),
    ];
    let program = gate.display().to_string();
    crate::logged(dir, release::BUILD_DIR, &program, &[], &envs, RENDER_ALL)?;
    ran.push(String::from(RENDER_ALL));
    Ok(())
}

/// The log, under `.build/release`, of the gate run drawing every language.
const RENDER_ALL: &str = "render-all";

/// Archives each platform, signed through `signing` or, with none, with
/// signing off; with `signing`, exports each too and, but for a dry run,
/// uploads each package and waits until TestFlight has processed it.
fn each_platform(
    dir: &Path,
    plan: &Plan,
    signing: Option<&Signing>,
    dry_run: bool,
    ran: &mut Vec<String>,
) -> Result<(Vec<String>, Vec<Uploaded>), Fault> {
    let mut exported = Vec::new();
    for archive in &plan.archives {
        let args = release::archive_args(&plan.name, archive, signing.map(|s| &s.key));
        step(
            dir,
            "xcodebuild",
            &args,
            &format!("archive-{}", archive.scheme),
            ran,
        )?;
        if let Some(signing) = signing {
            exported.push(signing.export(dir, archive, ran)?);
        }
    }
    let Some(signing) = signing.filter(|_| !dry_run) else {
        return Ok((exported, Vec::new()));
    };
    // Each archive goes to the app its bundle identifier names: an
    // edition's own app record.
    let mut uploaded = Vec::new();
    for (archive, package) in plan.archives.iter().zip(&exported) {
        let app = connect::app_id(
            Refusal::UploadFailed,
            &signing
                .client
                .call("GET", &connect::app_lookup(&archive.bundle_id), None)?,
            &archive.bundle_id,
        )?;
        uploaded.push(signing.upload(&app, plan, archive, &dir.join(package))?);
    }
    Ok((exported, uploaded))
}

/// What a signed release signs with: the API key and the development
/// identity, written into a directory only this user reads, and the
/// keychain made for the run, in the user's search list while it lives.
struct Signing {
    client: Client,
    keys: PathBuf,
    key: Key,
    searched: Vec<String>,
}

impl Signing {
    /// Writes the key and the identity from `values` (in [`CREDENTIALS`]'
    /// order) and makes the run's keychain holding the identity.
    fn open(values: &[String]) -> Result<Signing, Fault> {
        let [id, issuer, p8, team, p12, password] = values else {
            return Err(no_key(String::from("not every credential was read")));
        };
        let keys = env::temp_dir().join(format!("agent-xcode-release-{}", std::process::id()));
        let _ = fs::remove_dir_all(&keys);
        fs::create_dir_all(&keys)
            .and_then(|()| private(&keys))
            .map_err(|error| no_key(format!("{} could not be made: {error}", keys.display())))?;
        let decoded = |name: &str, value: &str| {
            connect::base64_decoded(value).ok_or_else(|| no_key(format!("{name} is not base64")))
        };
        let client = Client::open(id, issuer, p8, Refusal::UploadFailed)?;
        let p12_path = keys.join("identity.p12");
        secret(&p12_path, &decoded("APPLE_DEV_P12_B64", p12)?)?;
        let keychain = keys.join("release.keychain-db");
        let searched = search_list();
        let signing = Signing {
            key: Key {
                path: client.key().display().to_string(),
                keychain: keychain.display().to_string(),
                id: id.clone(),
                issuer: issuer.clone(),
                team: team.clone(),
            },
            client,
            keys,
            searched,
        };
        let pass = format!("{:x}{:x}", now(), std::process::id());
        let chain = signing.key.keychain.clone();
        let p12 = p12_path.display().to_string();
        let mut list = signing.searched.clone();
        list.push(chain.clone());
        let commands: [Vec<&str>; 6] = [
            vec!["create-keychain", "-p", &pass, &chain],
            vec!["set-keychain-settings", &chain],
            vec!["unlock-keychain", "-p", &pass, &chain],
            vec![
                "import",
                &p12,
                "-k",
                &chain,
                "-f",
                "pkcs12",
                "-P",
                password,
                "-T",
                "/usr/bin/codesign",
            ],
            vec![
                "set-key-partition-list",
                "-S",
                "apple-tool:,apple:,codesign:",
                "-s",
                "-k",
                &pass,
                &chain,
            ],
            [
                vec!["list-keychains", "-d", "user", "-s"],
                list.iter().map(String::as_str).collect(),
            ]
            .concat(),
        ];
        for args in commands {
            let output = Command::new("security").args(&args).output();
            let failed = match output {
                Ok(output) if output.status.success() => None,
                Ok(output) => Some(String::from_utf8_lossy(&output.stderr).trim().to_owned()),
                Err(error) => Some(error.to_string()),
            };
            if let Some(said) = failed {
                return Err(no_key(format!(
                    "`security {}` failed: {said}",
                    args.first().copied().unwrap_or_default()
                )));
            }
        }
        Ok(signing)
    }

    /// Exports `archive` for App Store Connect: the package it wrote.
    fn export(
        &self,
        dir: &Path,
        archive: &Archive,
        ran: &mut Vec<String>,
    ) -> Result<String, Fault> {
        let options = self.keys.join("ExportOptions.plist");
        fs::write(&options, release::export_options(&self.key.team)).map_err(|error| {
            no_key(format!(
                "{} could not be written: {error}",
                options.display()
            ))
        })?;
        let _ = fs::remove_dir_all(dir.join(&archive.export));
        let args = release::export_args(archive, &options.display().to_string(), &self.key);
        step(
            dir,
            "xcodebuild",
            &args,
            &format!("export-{}", archive.scheme),
            ran,
        )?;
        exported_package(dir, archive)
    }

    /// Uploads `package`, `archive`'s export, as a build of `app`, and waits
    /// until TestFlight has processed it.
    fn upload(
        &self,
        app: &str,
        plan: &Plan,
        archive: &Archive,
        package: &Path,
    ) -> Result<Uploaded, Fault> {
        let platform = archive.platform.connect();
        let body = connect::upload_body(app, &plan.version, &plan.build, platform);
        let upload = connect::created(
            Refusal::UploadFailed,
            &self.client.call("POST", "/v1/buildUploads", Some(&body))?,
            "starting the build upload",
        )?;
        let size = fs::metadata(package)
            .map_err(|error| {
                upload_failed(format!("{} could not be read: {error}", package.display()))
            })?
            .len();
        let name = package
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let (_, uti) = archive.platform.package();
        let body = connect::file_body(&upload, &name, size, uti);
        let (file, parts) = connect::parts(&self.client.call(
            "POST",
            "/v1/buildUploadFiles",
            Some(&body),
        )?)?;
        for part in &parts {
            self.client.send(package, part)?;
        }
        let body = connect::commit_body(&file, &md5(package, Refusal::UploadFailed)?);
        let path = format!("/v1/buildUploadFiles/{file}");
        connect::created(
            Refusal::UploadFailed,
            &self.client.call("PATCH", &path, Some(&body))?,
            "committing the build's file",
        )?;
        let started = Instant::now();
        self.wait(
            started,
            &format!("/v1/buildUploads/{upload}"),
            connect::upload_state,
        )?;
        let lookup = connect::build_lookup(app, &plan.build, platform);
        let (build, processing) = self.wait(started, &lookup, connect::build_state)?;
        let Some(build) = build else {
            return Err(upload_failed(format!(
                "App Store Connect listed the build at {lookup} without its id"
            )));
        };
        Ok(Uploaded {
            platform: String::from(platform),
            build,
            processing,
        })
    }

    /// Asks `path` every [`POLL`] until `read` answers done or refused, or
    /// [`PROCESSING`] has passed since `started`.
    fn wait(
        &self,
        started: Instant,
        path: &str,
        read: fn(&str) -> State,
    ) -> Result<(Option<String>, String), Fault> {
        let mut last = String::new();
        while started.elapsed() < PROCESSING {
            match read(&self.client.call("GET", path, None)?) {
                State::Done { build, state } => return Ok((build, state)),
                State::Failed(fault) => return Err(fault),
                State::Waiting(state) => last = state,
            }
            thread::sleep(POLL);
        }
        Err(upload_failed(format!(
            "App Store Connect was still {last} at {path} after {} minutes",
            PROCESSING.as_secs() / 60
        )))
    }
}

impl Drop for Signing {
    /// The search list as it was, the keychain deleted, the keys removed.
    fn drop(&mut self) {
        let _ = Command::new("security")
            .args(["list-keychains", "-d", "user", "-s"])
            .args(&self.searched)
            .output();
        let _ = Command::new("security")
            .args(["delete-keychain", &self.key.keychain])
            .output();
        let _ = fs::remove_dir_all(&self.keys);
    }
}

/// The user's keychain search list, as `security list-keychains` says it.
fn search_list() -> Vec<String> {
    Command::new("security")
        .args(["list-keychains", "-d", "user"])
        .output()
        .map(|output| {
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .map(|line| line.trim().trim_matches('"').to_owned())
                .filter(|line| !line.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// The package `archive`'s export wrote: the one `.ipa` or `.pkg` in its
/// directory, whatever Xcode named it.
fn exported_package(dir: &Path, archive: &Archive) -> Result<String, Fault> {
    let (extension, _) = archive.platform.package();
    let found = fs::read_dir(dir.join(&archive.export))
        .ok()
        .and_then(|entries| {
            entries
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .find(|name| name.ends_with(&format!(".{extension}")))
        });
    match found {
        Some(name) => Ok(format!("{}/{name}", archive.export)),
        None => Err(Fault {
            code: Refusal::BuildFailed,
            message: format!("the export of {} wrote no .{extension}", archive.scheme),
            fix: format!("read {}/export-{}.log", release::BUILD_DIR, archive.scheme),
        }),
    }
}

/// Runs `program` with `args` in `dir`, its output in
/// `.build/release/<log>.log`, `log` added to `ran` when it passed: the
/// refusal naming its last error when it fails.
fn step(
    dir: &Path,
    program: &str,
    args: &[String],
    log: &str,
    ran: &mut Vec<String>,
) -> Result<(), Fault> {
    crate::logged(dir, release::BUILD_DIR, program, args, &[], log)?;
    ran.push(String::from(log));
    Ok(())
}

/// `contents` written to `path` beside it, then moved there.
fn put(path: &Path, contents: &str) -> Result<(), Fault> {
    let beside = path.with_extension("yml.release");
    fs::write(&beside, contents)
        .and_then(|()| fs::rename(&beside, path))
        .map_err(|error| Fault {
            code: Refusal::NotAnApp,
            message: format!("{} could not be written: {error}", path.display()),
            fix: String::from("give `release` an app repository it may write"),
        })
}

/// The files a dry run puts back as they were when it ends: `project.yml`,
/// which it stamps, and each `Package.resolved`, which its build resolves,
/// those it made removed.
struct Kept<'a> {
    dir: &'a Path,
    files: Vec<(PathBuf, Vec<u8>)>,
}

impl Drop for Kept<'_> {
    /// Each file as it was, each it did not hold removed.
    fn drop(&mut self) {
        for path in kept(self.dir) {
            if !self.files.iter().any(|(held, _)| *held == path) {
                let _ = fs::remove_file(path);
            }
        }
        for (path, bytes) in &self.files {
            let _ = fs::write(path, bytes);
        }
    }
}

/// `dir`'s `project.yml` and each `Package.resolved` under it, outside what
/// a build writes (`.build`, `.swiftpm`, the generated `.xcodeproj`).
fn kept(dir: &Path) -> Vec<PathBuf> {
    let mut found = vec![dir.join("project.yml")];
    let mut pending = vec![dir.to_path_buf()];
    while let Some(at) = pending.pop() {
        for entry in fs::read_dir(&at).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path();
            let skipped = name.starts_with('.') || name.ends_with(".xcodeproj");
            match entry.file_type() {
                Ok(kind) if kind.is_dir() && !skipped => pending.push(path),
                Ok(kind) if kind.is_file() && name == "Package.resolved" => found.push(path),
                _ => {}
            }
        }
    }
    found
}

/// The refusal that the upload failed.
fn upload_failed(message: String) -> Fault {
    Fault {
        code: Refusal::UploadFailed,
        message,
        fix: String::from("run `release` again: it stamps a new build number"),
    }
}
