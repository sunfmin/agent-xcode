//! `agent-xcode release`: stamps the version and a build number into the
//! app's `project.yml`, generates the project, archives and exports each
//! platform for App Store Connect, signed in a keychain of the run's own, then
//! uploads each package through App Store Connect's API and waits until
//! TestFlight has processed it. With `--dry-run` and no credentials it
//! archives with signing off and stops there.

use std::{
    env, fs,
    io::{Read, Seek, SeekFrom, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use agent_xcode_core::{Answer, Fault, Finding, Refusal, Release, Uploaded};
use agent_xcode_skeleton::{
    connect::{self, Part, State},
    release::{self, Archive, Key, Plan},
};

/// The credentials a release reads from its environment, as the optokens
/// profile `apple-dev-signing` holds them.
const CREDENTIALS: [&str; 6] = [
    "ASC_KEY_ID",
    "ASC_ISSUER_ID",
    "ASC_PRIVATE_KEY_B64",
    "APPLE_DEV_TEAM",
    "APPLE_DEV_P12_B64",
    "APPLE_DEV_P12_PASSWORD",
];

/// The longest `release` waits for App Store Connect to process one build.
const PROCESSING: Duration = Duration::from_secs(45 * 60);

/// How often it asks while it waits.
const POLL: Duration = Duration::from_secs(20);

/// The longest one request to App Store Connect may take, in seconds.
const REQUEST_SECONDS: &str = "120";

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
    if let Err(fault) = put(&dir.join("project.yml"), &plan.project) {
        return Answer::refused(vec![fault]);
    }
    if let Err(fault) = step(&dir, "xcodegen", &[String::from("generate")], "generate") {
        return Answer::refused(vec![fault]);
    }
    let outcome = if signed {
        let values: Vec<String> = credentials.into_iter().flatten().collect();
        Signing::open(&values).and_then(|signing| signing.release(&dir, &plan, asked.dry_run))
    } else {
        unsigned(&dir, &plan)
    };
    match outcome {
        Ok((exported, uploaded)) => Answer::Release {
            version: plan.version,
            build,
            exported: exported
                .iter()
                .map(|path| dir.join(path).display().to_string())
                .collect(),
            uploaded,
            findings,
        },
        Err(fault) => Answer::refused(vec![fault]),
    }
}

/// Unix seconds now: the build number, rising with every release.
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or_default()
}

/// Each of [`CREDENTIALS`] from the environment, none where unset or empty.
fn credentials() -> Vec<Option<String>> {
    CREDENTIALS
        .iter()
        .map(|name| env::var(name).ok().filter(|value| !value.is_empty()))
        .collect()
}

/// Each platform archived with signing off: no export, no upload.
fn unsigned(dir: &Path, plan: &Plan) -> Result<(Vec<String>, Vec<Uploaded>), Fault> {
    for archive in &plan.archives {
        let args = release::archive_args(&plan.name, archive, None);
        step(
            dir,
            "xcodebuild",
            &args,
            &format!("archive-{}", archive.scheme),
        )?;
    }
    Ok((Vec::new(), Vec::new()))
}

/// What a signed release signs with: the API key and the development
/// identity, written into a directory only this user reads, and the
/// keychain made for the run, in the user's search list while it lives.
struct Signing {
    keys: PathBuf,
    key: Key,
    p8: String,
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
            .and_then(|()| fs::set_permissions(&keys, fs::Permissions::from_mode(0o700)))
            .map_err(|error| no_key(format!("{} could not be made: {error}", keys.display())))?;
        let decoded = |name: &str, value: &str| {
            connect::base64_decoded(value).ok_or_else(|| no_key(format!("{name} is not base64")))
        };
        let p8_bytes = decoded("ASC_PRIVATE_KEY_B64", p8)?;
        let p8_path = keys.join("AuthKey.p8");
        secret(&p8_path, &p8_bytes)?;
        let p12_path = keys.join("identity.p12");
        secret(&p12_path, &decoded("APPLE_DEV_P12_B64", p12)?)?;
        let keychain = keys.join("release.keychain-db");
        let searched = search_list();
        let signing = Signing {
            key: Key {
                path: p8_path.display().to_string(),
                keychain: keychain.display().to_string(),
                id: id.clone(),
                issuer: issuer.clone(),
                team: team.clone(),
            },
            p8: String::from_utf8_lossy(&p8_bytes).into_owned(),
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

    /// Archives and exports each platform, then, but for a dry run, uploads
    /// each package and waits until TestFlight has processed it.
    fn release(
        &self,
        dir: &Path,
        plan: &Plan,
        dry_run: bool,
    ) -> Result<(Vec<String>, Vec<Uploaded>), Fault> {
        let options = self.keys.join("ExportOptions.plist");
        fs::write(&options, release::export_options(&self.key.team)).map_err(|error| {
            no_key(format!(
                "{} could not be written: {error}",
                options.display()
            ))
        })?;
        let mut exported = Vec::new();
        for archive in &plan.archives {
            let args = release::archive_args(&plan.name, archive, Some(&self.key));
            step(
                dir,
                "xcodebuild",
                &args,
                &format!("archive-{}", archive.scheme),
            )?;
            let _ = fs::remove_dir_all(dir.join(&archive.export));
            let args = release::export_args(archive, &options.display().to_string(), &self.key);
            step(
                dir,
                "xcodebuild",
                &args,
                &format!("export-{}", archive.scheme),
            )?;
            exported.push(exported_package(dir, archive)?);
        }
        if dry_run {
            return Ok((exported, Vec::new()));
        }
        let app = connect::app_id(
            &self.call("GET", &connect::app_lookup(&plan.bundle_id), None)?,
            &plan.bundle_id,
        )?;
        let mut uploaded = Vec::new();
        for (archive, package) in plan.archives.iter().zip(&exported) {
            uploaded.push(self.upload(&app, plan, archive, &dir.join(package))?);
        }
        Ok((exported, uploaded))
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
        let build = stamped_build(&plan.project);
        let platform = archive.platform.connect();
        let body = connect::upload_body(app, &plan.version, &build, platform);
        let upload = connect::created(
            &self.call("POST", "/v1/buildUploads", Some(&body))?,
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
        let (file, parts) =
            connect::parts(&self.call("POST", "/v1/buildUploadFiles", Some(&body))?)?;
        for part in &parts {
            self.send(package, part)?;
        }
        let body = connect::commit_body(&file, &md5(package)?);
        let path = format!("/v1/buildUploadFiles/{file}");
        connect::created(
            &self.call("PATCH", &path, Some(&body))?,
            "committing the build's file",
        )?;
        let started = Instant::now();
        let build = self.wait(
            started,
            &format!("/v1/buildUploads/{upload}"),
            connect::upload_state,
        )?;
        let Some(build) = build.0 else {
            return Err(upload_failed(String::from(
                "App Store Connect completed the upload but named no build",
            )));
        };
        let (_, processing) = self.wait(
            started,
            &format!("/v1/builds/{build}"),
            connect::build_state,
        )?;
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
            match read(&self.call("GET", path, None)?) {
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

    /// Sends `part` of `package` as App Store Connect's upload operation
    /// says.
    fn send(&self, package: &Path, part: &Part) -> Result<(), Fault> {
        let mut bytes = vec![0u8; usize::try_from(part.length).unwrap_or_default()];
        fs::File::open(package)
            .and_then(|mut file| {
                file.seek(SeekFrom::Start(part.offset))?;
                file.read_exact(&mut bytes)
            })
            .map_err(|error| {
                upload_failed(format!("{} could not be read: {error}", package.display()))
            })?;
        let piece = self.keys.join("part");
        fs::write(&piece, &bytes).map_err(|error| {
            upload_failed(format!("{} could not be written: {error}", piece.display()))
        })?;
        let mut curl = Command::new("curl");
        curl.args(["--fail", "--silent", "--show-error", "--max-time", "1800"])
            .args(["--request", &part.method, "--data-binary"])
            .arg(format!("@{}", piece.display()));
        for (name, value) in &part.headers {
            curl.arg("--header").arg(format!("{name}: {value}"));
        }
        let output = curl
            .arg(&part.url)
            .output()
            .map_err(|error| upload_failed(format!("curl could not run: {error}")))?;
        if output.status.success() {
            return Ok(());
        }
        Err(upload_failed(format!(
            "sending bytes {} to {} of the build failed: {}",
            part.offset,
            part.offset.saturating_add(part.length),
            String::from_utf8_lossy(&output.stderr).trim()
        )))
    }

    /// Calls App Store Connect's `path` with `method` and `body`, a fresh
    /// token signed by `openssl`: what it answered, error or not.
    fn call(&self, method: &str, path: &str, body: Option<&str>) -> Result<String, Fault> {
        let input = connect::signing_input(&self.key.id, &self.key.issuer, now());
        let mut openssl = Command::new("openssl")
            .args(["dgst", "-sha256", "-sign", &self.key.path])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| no_key(format!("openssl could not run: {error}")))?;
        if let Some(mut stdin) = openssl.stdin.take() {
            let _ = stdin.write_all(input.as_bytes());
        }
        let signed = openssl
            .wait_with_output()
            .map_err(|error| no_key(format!("openssl failed: {error}")))?;
        let token = connect::token(&input, &signed.stdout).ok_or_else(|| {
            no_key(format!(
                "openssl signed nothing with ASC_PRIVATE_KEY_B64: {}{}",
                String::from_utf8_lossy(&signed.stderr).trim(),
                if self.p8.contains("PRIVATE KEY") {
                    ""
                } else {
                    " (it holds no PEM private key)"
                }
            ))
        })?;
        let mut curl = Command::new("curl");
        curl.args([
            "--globoff",
            "--silent",
            "--show-error",
            "--max-time",
            REQUEST_SECONDS,
        ])
        .args(["--request", method])
        .arg("--header")
        .arg(format!("Authorization: Bearer {token}"));
        if let Some(body) = body {
            curl.args(["--header", "Content-Type: application/json", "--data", body]);
        }
        let output = curl
            .arg(format!("{}{path}", connect::API))
            .output()
            .map_err(|error| upload_failed(format!("curl could not run: {error}")))?;
        if !output.status.success() {
            return Err(upload_failed(format!(
                "{method} {path} failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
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

/// The build number `project` was stamped with.
fn stamped_build(project: &str) -> String {
    project
        .lines()
        .find_map(|line| line.trim_start().strip_prefix("CURRENT_PROJECT_VERSION:"))
        .map(|value| value.trim().trim_matches('"').to_owned())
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
    let logs = dir.join(release::BUILD_DIR);
    let path = logs.join(format!("{log}.log"));
    let failed = |message: String| Fault {
        code: Refusal::BuildFailed,
        message,
        fix: format!(
            "read {} for the whole run, fix what it names, and run `release` again",
            path.display()
        ),
    };
    fs::create_dir_all(&logs)
        .map_err(|error| failed(format!("{} could not be made: {error}", logs.display())))?;
    let output = Command::new(program)
        .args(args)
        .current_dir(dir)
        .output()
        .map_err(|error| failed(format!("`{program}` could not run: {error}")))?;
    let said = [output.stdout.as_slice(), output.stderr.as_slice()].concat();
    let _ = fs::write(&path, &said);
    if output.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&said);
    let first = said
        .lines()
        .find(|line| line.contains("error:"))
        .or_else(|| said.lines().rev().find(|line| !line.trim().is_empty()))
        .unwrap_or("it said nothing");
    Err(failed(format!(
        "`{program} {}` failed: {}",
        args.first().map(String::as_str).unwrap_or_default(),
        first.trim()
    )))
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

/// `bytes` written to `path`, which only this user may read.
fn secret(path: &Path, bytes: &[u8]) -> Result<(), Fault> {
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .and_then(|mut file| file.write_all(bytes))
        .map_err(|error| no_key(format!("{} could not be written: {error}", path.display())))
}

/// The MD5 of `path`, hex, as `openssl dgst -md5 -r` answers it.
fn md5(path: &Path) -> Result<String, Fault> {
    let output = Command::new("openssl")
        .args(["dgst", "-md5", "-r"])
        .arg(path)
        .output()
        .map_err(|error| upload_failed(format!("openssl could not run: {error}")))?;
    String::from_utf8_lossy(&output.stdout)
        .split_whitespace()
        .next()
        .filter(|hash| output.status.success() && hash.len() == 32)
        .map(String::from)
        .ok_or_else(|| upload_failed(format!("openssl gave no MD5 of {}", path.display())))
}

/// The refusal that the credentials could not be used.
fn no_key(message: String) -> Fault {
    Fault {
        code: Refusal::NoCredentials,
        message,
        fix: String::from(
            "check the optokens profile apple-dev-signing: ASC_PRIVATE_KEY_B64 a base64 `.p8`, APPLE_DEV_P12_B64 a base64 `.p12` with APPLE_DEV_P12_PASSWORD",
        ),
    }
}

/// The refusal that the upload failed.
fn upload_failed(message: String) -> Fault {
    Fault {
        code: Refusal::UploadFailed,
        message,
        fix: String::from("run `release` again: it stamps a new build number"),
    }
}
