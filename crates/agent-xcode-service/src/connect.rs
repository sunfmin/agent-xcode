//! App Store Connect's API, as `release` and `store` call it: the API key
//! written where only this user reads it, a fresh token signed by `openssl`
//! for each request sent by `curl`, and each part of a file sent as a
//! reservation's `uploadOperations` say. What is sent and how an answer is
//! read is the skeleton's `connect` and `store`.

use std::{
    env, fs,
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicU32, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use agent_xcode_core::{Fault, Refusal};
use agent_xcode_skeleton::connect::{self, Part};

/// The longest one request to App Store Connect may take, in seconds.
const REQUEST_SECONDS: &str = "120";

/// The App Store Connect API's credentials, as the optokens profile
/// `apple-dev-signing` holds them.
pub const KEY: [&str; 3] = ["ASC_KEY_ID", "ASC_ISSUER_ID", "ASC_PRIVATE_KEY_B64"];

/// Tells apart the directories of clients one process opens.
static OPENED: AtomicU32 = AtomicU32::new(0);

/// A client of App Store Connect's API: the key, in a directory of its own
/// that it removes when dropped; what its requests fail with is `code`.
pub struct Client {
    dir: PathBuf,
    id: String,
    issuer: String,
    p8: String,
    code: Refusal,
}

impl Client {
    /// The client of the key `id` of `issuer`, its `.p8` base64 in `p8`:
    /// a request that fails is refused with `code`.
    pub fn open(id: &str, issuer: &str, p8: &str, code: Refusal) -> Result<Client, Fault> {
        let dir = env::temp_dir().join(format!(
            "agent-xcode-connect-{}-{}",
            std::process::id(),
            OPENED.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir)
            .and_then(|()| private(&dir))
            .map_err(|error| no_key(format!("{} could not be made: {error}", dir.display())))?;
        let bytes = connect::base64_decoded(p8)
            .ok_or_else(|| no_key(String::from("ASC_PRIVATE_KEY_B64 is not base64")))?;
        let client = Client {
            dir,
            id: String::from(id),
            issuer: String::from(issuer),
            p8: String::from_utf8_lossy(&bytes).into_owned(),
            code,
        };
        secret(&client.key(), &bytes)?;
        Ok(client)
    }

    /// The client of the key the environment holds, refused naming each
    /// credential it lacks.
    pub fn from_env(code: Refusal, run: &str) -> Result<Client, Fault> {
        let values: Vec<Option<String>> = KEY
            .iter()
            .map(|name| env::var(name).ok().filter(|value| !value.is_empty()))
            .collect();
        let missing: Vec<&str> = KEY
            .iter()
            .zip(&values)
            .filter(|(_, value)| value.is_none())
            .map(|(name, _)| *name)
            .collect();
        match values.as_slice() {
            [Some(id), Some(issuer), Some(p8)] => Client::open(id, issuer, p8, code),
            _ => Err(Fault {
                code: Refusal::NoCredentials,
                message: format!("the environment lacks {}", missing.join(", ")),
                fix: format!(
                    "run it with the key, `(eval \"$(optokens env apple-dev-signing)\"; {run})`"
                ),
            }),
        }
    }

    /// The `.p8`'s path, which only this user reads.
    pub fn key(&self) -> PathBuf {
        self.dir.join("AuthKey.p8")
    }

    /// Calls App Store Connect's `path` with `method` and `body`, a fresh
    /// token signed by `openssl`: what it answered, error or not.
    pub fn call(&self, method: &str, path: &str, body: Option<&str>) -> Result<String, Fault> {
        let input = connect::signing_input(&self.id, &self.issuer, now());
        let mut openssl = Command::new("openssl")
            .args(["dgst", "-sha256", "-sign"])
            .arg(self.key())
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
            .map_err(|error| self.failed(format!("curl could not run: {error}")))?;
        if !output.status.success() {
            return Err(self.failed(format!(
                "{method} {path} failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    /// Sends `part` of `file` as App Store Connect's upload operation says.
    pub fn send(&self, file: &Path, part: &Part) -> Result<(), Fault> {
        let mut bytes = vec![0u8; usize::try_from(part.length).unwrap_or_default()];
        fs::File::open(file)
            .and_then(|mut opened| {
                opened.seek(SeekFrom::Start(part.offset))?;
                opened.read_exact(&mut bytes)
            })
            .map_err(|error| {
                self.failed(format!("{} could not be read: {error}", file.display()))
            })?;
        let piece = self.dir.join("part");
        fs::write(&piece, &bytes).map_err(|error| {
            self.failed(format!("{} could not be written: {error}", piece.display()))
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
            .map_err(|error| self.failed(format!("curl could not run: {error}")))?;
        if output.status.success() {
            return Ok(());
        }
        Err(self.failed(format!(
            "sending bytes {} to {} of {} failed: {}",
            part.offset,
            part.offset.saturating_add(part.length),
            file.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        )))
    }

    /// The refusal that a request failed.
    fn failed(&self, message: String) -> Fault {
        Fault {
            code: self.code,
            message,
            fix: String::from(
                "see that App Store Connect answers from here, then run the command again",
            ),
        }
    }
}

impl Drop for Client {
    /// The key removed.
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// Unix seconds now.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or_default()
}

/// `dir` made such that only this user may enter it. Only Unix has the bits;
/// elsewhere, where no `xcodebuild` runs and a release is refused, it is left
/// as made.
pub fn private(dir: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    return fs::set_permissions(dir, std::os::unix::fs::PermissionsExt::from_mode(0o700));
    #[cfg(not(unix))]
    return {
        let _ = dir;
        Ok(())
    };
}

/// `bytes` written to `path`, which only this user may read.
pub fn secret(path: &Path, bytes: &[u8]) -> Result<(), Fault> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
        .open(path)
        .and_then(|mut file| file.write_all(bytes))
        .map_err(|error| no_key(format!("{} could not be written: {error}", path.display())))
}

/// The MD5 of `path`, hex, as `openssl dgst -md5 -r` answers it; refused
/// with `code`.
pub fn md5(path: &Path, code: Refusal) -> Result<String, Fault> {
    let failed = |message: String| Fault {
        code,
        message,
        fix: String::from("see that `openssl dgst -md5` runs here, then run the command again"),
    };
    let output = Command::new("openssl")
        .args(["dgst", "-md5", "-r"])
        .arg(path)
        .output()
        .map_err(|error| failed(format!("openssl could not run: {error}")))?;
    String::from_utf8_lossy(&output.stdout)
        .split_whitespace()
        .next()
        .filter(|hash| output.status.success() && hash.len() == 32)
        .map(String::from)
        .ok_or_else(|| failed(format!("openssl gave no MD5 of {}", path.display())))
}

/// The refusal that the credentials could not be used.
pub fn no_key(message: String) -> Fault {
    Fault {
        code: Refusal::NoCredentials,
        message,
        fix: String::from(
            "check the optokens profile apple-dev-signing: ASC_PRIVATE_KEY_B64 a base64 `.p8`, APPLE_DEV_P12_B64 a base64 `.p12` with APPLE_DEV_P12_PASSWORD",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A part that cannot be laid beside the key, whose directory is gone,
    /// is refused with the client's code, naming where, before `curl` runs.
    #[test]
    fn a_part_that_cannot_be_written_is_refused_naming_where() {
        let client = Client::open("KEY", "ISSUER", "bm8ga2V5", Refusal::StoreFailed).unwrap();
        let dir = client.dir.clone();
        let file = env::temp_dir().join(format!("agent-xcode-service-part-{}", std::process::id()));
        fs::write(&file, "bytes").unwrap();
        fs::remove_dir_all(&dir).unwrap();
        let part = Part {
            method: String::from("PUT"),
            url: String::from("https://u.invalid/1"),
            offset: 0,
            length: 5,
            headers: Vec::new(),
        };
        let sent = client.send(&file, &part);
        fs::remove_file(&file).unwrap();
        let refused = sent.unwrap_err();
        assert_eq!(refused.code, Refusal::StoreFailed);
        let unwritten = format!("{} could not be written: ", dir.join("part").display());
        assert!(refused.message.starts_with(&unwritten), "{refused:?}");
    }
}
