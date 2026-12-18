//! `agent-xcode release`: runs the app's gate drawing every language, then
//! stamps the version and a build number into the app's `project.yml`, generates the project, archives and exports each
//! platform for App Store Connect, signed in a keychain of the run's own, then
//! uploads each package through App Store Connect's API and waits until
//! TestFlight has processed it. With `--dry-run` it uploads nothing, and puts
//! back `project.yml` and each `Package.resolved` when it ends; with no
//! credentials too, it archives with signing off and stops there.

use std::{
    cell::OnceCell,
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant},
};

use agent_xcode_core::{Answer, Fault, Finding, Refusal, Release, Released, Uploaded};
use agent_xcode_skeleton::{
    connect::{self, Part, State},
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
    if let Err(fault) = render_all(&dir) {
        return Answer::refused(vec![fault]);
    }
    if let Err(fault) = put(&dir.join("project.yml"), &plan.project) {
        return Answer::refused(vec![fault]);
    }
    if let Err(fault) = step(&dir, "xcodegen", &[String::from("generate")], "generate") {
        return Answer::refused(vec![fault]);
    }
    let outcome = if signed {
        let values: Vec<String> = credentials.into_iter().flatten().collect();
        Signing::open(&values)
            .and_then(|signing| each_platform(&dir, &plan, Some(&signing), asked.dry_run))
    } else {
        each_platform(&dir, &plan, None, true)
    };
    match outcome {
        Ok((exported, uploaded)) => Answer::Release(Box::new(Released {
            // Every step ran, by the time it answers: each one's log.
            ran: [RENDER_ALL, "generate"]
                .map(String::from)
                .into_iter()
                .chain(plan.archives.iter().flat_map(|archive| {
                    let exports = signed.then(|| log("export", archive));
                    [log("archive", archive)].into_iter().chain(exports)
                }))
                .collect(),
            version: plan.version,
            build: plan.build,
            exported: exported
                .iter()
                .map(|path| dir.join(path).display().to_string())
                .collect(),
            uploaded,
            findings,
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

/// The log, under `.build/release`, of the gate run drawing every language.
const RENDER_ALL: &str = "render-all";

/// Runs the app's `gate.sh` with `RENDER_LANGUAGES=all`, before anything is
/// built: a layout broken in a language each gate's default leaves out is
/// found before it reaches a user. This `agent-xcode` is first on its
/// `PATH`, so its `doctor` holds the app to the rules this release knows.
fn render_all(dir: &Path) -> Result<(), Fault> {
    let gate = dir
        .canonicalize()
        .unwrap_or_else(|_| dir.to_path_buf())
        .join("gate.sh");
    let mut paths: Vec<PathBuf> = env::current_exe()
        .into_iter()
        .filter_map(|exe| exe.parent().map(Path::to_path_buf))
        .collect();
    paths.extend(env::split_paths(&env::var_os("PATH").unwrap_or_default()));
    let path = env::join_paths(paths)
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let envs = [("RENDER_LANGUAGES", "all"), ("PATH", path.as_str())]
        .map(|(name, value)| (String::from(name), String::from(value)));
    crate::logged(
        dir,
        release::BUILD_DIR,
        &gate.display().to_string(),
        &[],
        &envs,
        RENDER_ALL,
    )
}

/// The log, under `.build/release`, of `step` (`archive`, `export`) of
/// `archive`.
fn log(step: &str, archive: &Archive) -> String {
    format!("{step}-{}", archive.scheme)
}

/// Archives each platform, signed through `signing` or, with none, with
/// signing off; with `signing`, exports each too and, but for a dry run,
/// uploads each package and waits until TestFlight has processed it.
fn each_platform(
    dir: &Path,
    plan: &Plan,
    signing: Option<&Signing>,
    dry_run: bool,
) -> Result<(Vec<String>, Vec<Uploaded>), Fault> {
    let mut exported = Vec::new();
    for archive in &plan.archives {
        let args = release::archive_args(&plan.name, archive, signing.map(|s| &s.key));
        step(dir, "xcodebuild", &args, &log("archive", archive))?;
        if let Some(signing) = signing {
            exported.push(signing.export(dir, archive)?);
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
    fn export(&self, dir: &Path, archive: &Archive) -> Result<String, Fault> {
        let options = self.keys.join("ExportOptions.plist");
        fs::write(&options, release::export_options(&self.key.team)).map_err(|error| {
            no_key(format!(
                "{} could not be written: {error}",
                options.display()
            ))
        })?;
        let _ = fs::remove_dir_all(dir.join(&archive.export));
        let args = release::export_args(archive, &options.display().to_string(), &self.key);
        step(dir, "xcodebuild", &args, &log("export", archive))?;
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
        let size = fs::metadata(package)
            .map_err(|error| {
                upload_failed(format!("{} could not be read: {error}", package.display()))
            })?
            .len();
        let name = package.file_name().unwrap_or_default().to_string_lossy();
        connect::upload(
            &Upload {
                client: &self.client,
                package,
                waiting: OnceCell::new(),
            },
            &connect::Package {
                app,
                version: &plan.version,
                number: &plan.build,
                platform: archive.platform,
                name: &name,
                size,
                md5: &md5(package, Refusal::UploadFailed)?,
            },
        )
    }
}

/// One package's upload through `client`, and since when it waits for App
/// Store Connect to process it.
struct Upload<'a> {
    client: &'a Client,
    package: &'a Path,
    waiting: OnceCell<Instant>,
}

impl connect::Connect for Upload<'_> {
    fn call(&self, method: &str, path: &str, body: &str) -> Result<String, Fault> {
        self.client.call(method, path, Some(body))
    }

    fn send(&self, part: &Part) -> Result<(), Fault> {
        self.client.send(self.package, part)
    }

    /// Asks `path` every [`POLL`] until `read` answers done or refused, or
    /// [`PROCESSING`] has passed since the first wait began.
    fn wait(&self, path: &str, read: fn(&str) -> State) -> Result<(Option<String>, String), Fault> {
        let started = self.waiting.get_or_init(Instant::now);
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
/// `.build/release/<log>.log`: the refusal naming its last error when it
/// fails.
fn step(dir: &Path, program: &str, args: &[String], log: &str) -> Result<(), Fault> {
    crate::logged(dir, release::BUILD_DIR, program, args, &[], log)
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

#[cfg(test)]
mod tests {
    use super::*;
    use agent_xcode_skeleton::connect::Connect;

    /// A key that signs nothing, and a package that is not there, stop each
    /// request before `curl` runs: nothing here reaches App Store Connect.
    #[test]
    fn an_upload_hands_on_what_its_client_refuses() {
        // "no key", base64.
        let client = Client::open("KEY", "ISSUER", "bm8ga2V5", Refusal::UploadFailed).unwrap();
        let package = client.key().with_file_name("Tally.pkg");
        let upload = Upload {
            client: &client,
            package: &package,
            waiting: OnceCell::new(),
        };
        let unsigned = "openssl signed nothing with ASC_PRIVATE_KEY_B64";

        let called = upload.call("POST", "/v1/buildUploads", "{}").unwrap_err();
        assert_eq!(called.code, Refusal::NoCredentials);
        assert!(called.message.starts_with(unsigned), "{called:?}");

        let waited = upload
            .wait("/v1/buildUploads/U", |answer| {
                panic!("nothing was asked, yet it answered {answer}")
            })
            .unwrap_err();
        assert_eq!(waited.code, Refusal::NoCredentials);
        assert!(waited.message.starts_with(unsigned), "{waited:?}");

        let part = Part {
            method: String::from("PUT"),
            url: String::from("https://u.invalid/1"),
            offset: 0,
            length: 1,
            headers: Vec::new(),
        };
        let sent = upload.send(&part).unwrap_err();
        assert_eq!(sent.code, Refusal::UploadFailed);
        let unread = format!("{} could not be read: ", package.display());
        assert!(sent.message.starts_with(&unread), "{sent:?}");
    }

    /// The package an export wrote is the one file of its platform's
    /// extension beside Xcode's other output, whatever it is named; an
    /// export of none is a failed build naming its log.
    #[test]
    fn the_exported_package_is_the_one_file_of_its_platforms_extension() {
        let dir = std::env::temp_dir().join(format!(
            "agent-xcode-service-exported-{}",
            std::process::id()
        ));
        let archive = Archive {
            platform: release::Platform::Ios,
            scheme: String::from("Tally"),
            bundle_id: String::from("com.example.tally"),
            archive: String::from("Tally.xcarchive"),
            export: String::from("export-Tally"),
        };
        let export = dir.join(&archive.export);
        fs::create_dir_all(&export).unwrap();
        for name in ["DistributionSummary.plist", "Tally.pkg", "Tally 2.ipa"] {
            fs::write(export.join(name), "").unwrap();
        }
        assert_eq!(
            exported_package(&dir, &archive).unwrap(),
            "export-Tally/Tally 2.ipa"
        );

        fs::remove_file(export.join("Tally 2.ipa")).unwrap();
        let none = exported_package(&dir, &archive).unwrap_err();
        assert_eq!(none.code, Refusal::BuildFailed);
        assert_eq!(none.message, "the export of Tally wrote no .ipa");
        fs::remove_dir_all(&dir).unwrap();
    }

    /// The stamped `project.yml` is written whole beside it, then moved over
    /// it; one that cannot be written is refused as no app it may write,
    /// naming the file.
    #[test]
    fn a_project_is_put_over_the_old_and_one_it_cannot_write_is_not_an_app() {
        let dir =
            std::env::temp_dir().join(format!("agent-xcode-service-put-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let project = dir.join("project.yml");
        fs::write(&project, "old").unwrap();
        put(&project, "stamped").unwrap();
        assert_eq!(fs::read_to_string(&project).unwrap(), "stamped");
        assert!(!dir.join("project.yml.release").exists());

        let unwritable = dir.join("gone").join("project.yml");
        let refused = put(&unwritable, "stamped").unwrap_err();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(refused.code, Refusal::NotAnApp, "{refused:?}");
        let named = format!("{} could not be written: ", unwritable.display());
        assert!(refused.message.starts_with(&named), "{refused:?}");
        assert_eq!(refused.fix, "give `release` an app repository it may write");
    }

    /// A wait begun [`PROCESSING`] ago asks nothing more: the build is
    /// refused as an upload that failed, saying where it waited, and its fix
    /// is to release again under a new build number.
    #[test]
    fn a_wait_past_processing_is_an_upload_failed_that_asks_for_a_new_build() {
        let client = Client::open("KEY", "ISSUER", "bm8ga2V5", Refusal::UploadFailed).unwrap();
        let package = client.key().with_file_name("Tally.pkg");
        let upload = Upload {
            client: &client,
            package: &package,
            waiting: OnceCell::from(Instant::now().checked_sub(PROCESSING).unwrap()),
        };

        let waited = upload
            .wait("/v1/buildUploads/U", |answer| {
                panic!("nothing was asked, yet it answered {answer}")
            })
            .unwrap_err();
        assert_eq!(waited.code, Refusal::UploadFailed);
        assert_eq!(
            waited.message,
            "App Store Connect was still  at /v1/buildUploads/U after 45 minutes"
        );
        assert_eq!(
            waited.fix,
            "run `release` again: it stamps a new build number"
        );
    }
}
