//! What `agent-xcode release` says to App Store Connect's API and how it
//! reads the answers: the token it signs (ES256, the signature made by
//! `openssl`), the app looked up by bundle identifier, the build upload, its
//! file's parts and commit, and the states it waits through until TestFlight
//! has processed the build. Pure: the effect crate sends what this writes
//! and hands back what it was answered.

use agent_xcode_core::{Fault, Refusal, Uploaded};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD_NO_PAD, URL_SAFE_NO_PAD},
};
use serde_json::Value;

use crate::{fault, release::Platform};

/// The API's root.
pub const API: &str = "https://api.appstoreconnect.apple.com";

/// How long a token lives, in seconds: App Store Connect takes at most 20
/// minutes, and `release` signs a fresh one for each request.
const TOKEN_SECONDS: u64 = 1200;

/// What a token signs, `<header>.<claims>`, each base64url: for the key
/// `key_id` of the issuer `issuer`, issued at `now` (Unix seconds).
pub fn signing_input(key_id: &str, issuer: &str, now: u64) -> String {
    let header = object([
        ("alg", Value::from("ES256")),
        ("kid", Value::from(key_id)),
        ("typ", Value::from("JWT")),
    ]);
    let claims = object([
        ("iss", Value::from(issuer)),
        ("iat", Value::from(now)),
        ("exp", Value::from(now.saturating_add(TOKEN_SECONDS))),
        ("aud", Value::from("appstoreconnect-v1")),
    ]);
    format!(
        "{}.{}",
        base64url(header.to_string().as_bytes()),
        base64url(claims.to_string().as_bytes())
    )
}

/// The token: `input` and its signature, which `openssl dgst -sha256 -sign`
/// wrote as DER, as JWS's 64 bytes, base64url; none when `der` is no ECDSA
/// signature of P-256.
pub fn token(input: &str, der: &[u8]) -> Option<String> {
    let raw = raw_signature(der)?;
    Some(format!("{input}.{}", base64url(&raw)))
}

/// A DER ECDSA signature, `SEQUENCE { INTEGER r, INTEGER s }`, as `r || s`,
/// each 32 bytes, big-endian.
fn raw_signature(der: &[u8]) -> Option<Vec<u8>> {
    let (&tag, rest) = der.split_first()?;
    let (&length, body) = rest.split_first()?;
    if tag != 0x30 || usize::from(length) != body.len() {
        return None;
    }
    let (r, rest) = integer(body)?;
    let (s, rest) = integer(rest)?;
    if !rest.is_empty() {
        return None;
    }
    let mut raw = padded(r)?;
    raw.extend(padded(s)?);
    Some(raw)
}

/// The first DER INTEGER of `der`, its bytes, and what follows it.
fn integer(der: &[u8]) -> Option<(&[u8], &[u8])> {
    let (&tag, rest) = der.split_first()?;
    let (&length, rest) = rest.split_first()?;
    if tag != 0x02 {
        return None;
    }
    rest.split_at_checked(usize::from(length))
}

/// An unsigned integer's big-endian bytes, its sign byte dropped, as 32.
fn padded(bytes: &[u8]) -> Option<Vec<u8>> {
    let first = bytes
        .iter()
        .position(|&byte| byte != 0)
        .unwrap_or(bytes.len());
    let digits = bytes.get(first..)?;
    let zeros = 32usize.checked_sub(digits.len())?;
    let mut out = vec![0u8; zeros];
    out.extend_from_slice(digits);
    Some(out)
}

/// `bytes` as base64url, unpadded.
fn base64url(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

/// `text`, base64, decoded, whitespace and padding ignored (a credential
/// pasted with its line breaks); none when it is not base64.
pub fn base64_decoded(text: &str) -> Option<Vec<u8>> {
    let bare: String = text
        .chars()
        .filter(|character| !character.is_ascii_whitespace() && *character != '=')
        .collect();
    STANDARD_NO_PAD.decode(bare).ok()
}

/// The path that looks up the app whose bundle identifier is `bundle_id`.
pub fn app_lookup(bundle_id: &str) -> String {
    format!("/v1/apps?filter[bundleId]={bundle_id}&fields[apps]=bundleId,name")
}

/// The path that looks up build `build` of app `app` on `platform`
/// (`IOS`, `MAC_OS`): an upload names no build, and a release's platforms
/// share its number.
fn build_lookup(app: &str, build: &str, platform: &str) -> String {
    format!(
        "/v1/builds?filter[app]={app}&filter[version]={build}&filter[preReleaseVersion.platform]={platform}&fields[builds]=version,processingState"
    )
}

/// The id of the app `answer` lists with `bundle_id`, else the refusal that
/// App Store Connect holds no record of it; App Store Connect's refusal,
/// under `code`, when it answered an error.
pub fn app_id(code: Refusal, answer: &str, bundle_id: &str) -> Result<String, Fault> {
    let during = "looking up the app";
    let value = parsed(code, answer, during)?;
    if !value["errors"].is_null() {
        return Err(refused(code, during, &value));
    }
    let found = value["data"].as_array().and_then(|apps| {
        apps.iter()
            .find(|app| app["attributes"]["bundleId"] == bundle_id)
            .and_then(|app| app["id"].as_str())
    });
    match found {
        Some(id) => Ok(String::from(id)),
        None => Err(fault(
            Refusal::NoAppRecord,
            format!("App Store Connect holds no app with the bundle identifier {bundle_id}"),
            &format!(
                "a person makes it once: in App Store Connect, Apps, +, New App, the platforms the app has, Bundle ID {bundle_id} (which the first signed archive registered), any name and SKU; then run the command again"
            ),
        )),
    }
}

/// The body that starts the upload of build `build` of version `version`
/// for `platform` (App Store Connect's name) of the app `app`.
fn upload_body(app: &str, version: &str, build: &str, platform: &str) -> String {
    let attributes = object([
        ("cfBundleShortVersionString", Value::from(version)),
        ("cfBundleVersion", Value::from(build)),
        ("platform", Value::from(platform)),
    ]);
    let relationships = object([("app", linked("apps", app))]);
    data("buildUploads", None, attributes, Some(relationships))
}

/// The body that reserves the upload `upload`'s one file, the package
/// `name` of `size` bytes and type `uti`.
fn file_body(upload: &str, name: &str, size: u64, uti: &str) -> String {
    let attributes = object([
        ("assetType", Value::from("ASSET")),
        ("fileName", Value::from(name)),
        ("fileSize", Value::from(size)),
        ("uti", Value::from(uti)),
    ]);
    let relationships = object([("buildUpload", linked("buildUploads", upload))]);
    data("buildUploadFiles", None, attributes, Some(relationships))
}

/// The body that commits the file `file`, every part sent, its MD5 `md5`.
fn commit_body(file: &str, md5: &str) -> String {
    let checksum = object([
        ("hash", Value::from(md5)),
        ("algorithm", Value::from("MD5")),
    ]);
    let attributes = object([
        ("sourceFileChecksums", object([("file", checksum)])),
        ("uploaded", Value::from(true)),
    ]);
    data("buildUploadFiles", Some(file), attributes, None)
}

/// A JSON object of `pairs`.
pub(crate) fn object<const N: usize>(pairs: [(&str, Value); N]) -> Value {
    Value::Object(
        pairs
            .into_iter()
            .map(|(key, value)| (String::from(key), value))
            .collect(),
    )
}

/// A relationship's linkage to the `kind` resource `id`.
pub(crate) fn linked(kind: &str, id: &str) -> Value {
    object([(
        "data",
        object([("type", Value::from(kind)), ("id", Value::from(id))]),
    )])
}

/// A request's body: one resource of `kind`, its `id` when it has one.
pub(crate) fn data(
    kind: &str,
    id: Option<&str>,
    attributes: Value,
    relationships: Option<Value>,
) -> String {
    let mut resource = serde_json::Map::new();
    resource.insert(String::from("type"), Value::from(kind));
    if let Some(id) = id {
        resource.insert(String::from("id"), Value::from(id));
    }
    resource.insert(String::from("attributes"), attributes);
    if let Some(relationships) = relationships {
        resource.insert(String::from("relationships"), relationships);
    }
    object([("data", Value::Object(resource))]).to_string()
}

/// The id of what `answer`, to a request made while `during`, created.
pub fn created(code: Refusal, answer: &str, during: &str) -> Result<String, Fault> {
    let value = parsed(code, answer, during)?;
    match value["data"]["id"].as_str() {
        Some(id) => Ok(String::from(id)),
        None => Err(refused(code, during, &value)),
    }
}

/// One part of a file to send: the request, and which bytes of the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub method: String,
    pub url: String,
    pub offset: u64,
    pub length: u64,
    pub headers: Vec<(String, String)>,
}

/// The reserved file's id and the parts to send it in, from the answer to
/// its reservation.
pub fn parts(answer: &str) -> Result<(String, Vec<Part>), Fault> {
    let during = "reserving the build's file";
    let value = parsed(Refusal::UploadFailed, answer, during)?;
    let data = &value["data"];
    let (Some(id), Some(operations)) = (
        data["id"].as_str(),
        data["attributes"]["uploadOperations"].as_array(),
    ) else {
        return Err(refused(Refusal::UploadFailed, during, &value));
    };
    let parts = operations
        .iter()
        .map(|operation| Part {
            method: String::from(operation["method"].as_str().unwrap_or("PUT")),
            url: String::from(operation["url"].as_str().unwrap_or_default()),
            offset: operation["offset"].as_u64().unwrap_or(0),
            length: operation["length"].as_u64().unwrap_or(0),
            headers: operation["requestHeaders"]
                .as_array()
                .map(|headers| {
                    headers
                        .iter()
                        .filter_map(|header| {
                            Some((
                                String::from(header["name"].as_str()?),
                                String::from(header["value"].as_str()?),
                            ))
                        })
                        .collect()
                })
                .unwrap_or_default(),
        })
        .collect();
    Ok((String::from(id), parts))
}

/// Where an upload, or the build it became, is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// Still on its way: App Store Connect's state, to wait on.
    Waiting(String),
    /// Done: the build's id, once known, and its last state.
    Done {
        build: Option<String>,
        state: String,
    },
    /// Refused: what App Store Connect said.
    Failed(Fault),
}

/// A package to upload as a build: the build `number` of `version` of the
/// app `app` (its id), and the package's file name, size in bytes and MD5.
pub struct Package<'a> {
    pub app: &'a str,
    pub version: &'a str,
    pub number: &'a str,
    pub platform: Platform,
    pub name: &'a str,
    pub size: u64,
    pub md5: &'a str,
}

/// What [`upload`] asks of App Store Connect.
pub trait Connect {
    /// Calls `path` with `method` and `body`: what it answered.
    fn call(&self, method: &str, path: &str, body: &str) -> Result<String, Fault>;
    /// Sends `part` of the package.
    fn send(&self, part: &Part) -> Result<(), Fault>;
    /// Reads `path` until `read` says done, the build's id and its last
    /// state, or failed.
    fn wait(&self, path: &str, read: fn(&str) -> State) -> Result<(Option<String>, String), Fault>;
}

/// Uploads `package` through `connect`: starts the upload, reserves its
/// file, sends each part, commits it, then waits until the upload is
/// complete and TestFlight has processed the build it became.
pub fn upload(connect: &impl Connect, package: &Package) -> Result<Uploaded, Fault> {
    let platform = package.platform.connect();
    let body = upload_body(package.app, package.version, package.number, platform);
    let upload = created(
        Refusal::UploadFailed,
        &connect.call("POST", "/v1/buildUploads", &body)?,
        "starting the build upload",
    )?;
    let (_, uti) = package.platform.package();
    let body = file_body(&upload, package.name, package.size, uti);
    let (file, parts) = parts(&connect.call("POST", "/v1/buildUploadFiles", &body)?)?;
    for part in &parts {
        connect.send(part)?;
    }
    let path = format!("/v1/buildUploadFiles/{file}");
    let body = commit_body(&file, package.md5);
    created(
        Refusal::UploadFailed,
        &connect.call("PATCH", &path, &body)?,
        "committing the build's file",
    )?;
    connect.wait(&format!("/v1/buildUploads/{upload}"), upload_state)?;
    let lookup = build_lookup(package.app, package.number, platform);
    let (build, processing) = connect.wait(&lookup, build_state)?;
    match build {
        Some(build) => Ok(Uploaded {
            platform: String::from(platform),
            build,
            processing,
        }),
        None => Err(fault(
            Refusal::UploadFailed,
            format!("App Store Connect listed the build at {lookup} without its id"),
            FIX,
        )),
    }
}

/// Where the upload is, from the answer to reading it.
fn upload_state(answer: &str) -> State {
    let during = "processing the upload";
    let value = match parsed(Refusal::UploadFailed, answer, during) {
        Ok(value) => value,
        Err(fault) => return State::Failed(fault),
    };
    let state = &value["data"]["attributes"]["state"];
    let named = String::from(state["state"].as_str().unwrap_or_default());
    match named.as_str() {
        // A complete upload names no build: [`build_lookup`] finds it.
        "COMPLETE" => State::Done {
            build: None,
            state: named,
        },
        "FAILED" => State::Failed(failed(during, &named, &state["errors"])),
        "" => State::Failed(refused(Refusal::UploadFailed, during, &value)),
        _ => State::Waiting(named),
    }
}

/// Where the build is, from the answer to [`build_lookup`]: waiting while
/// it is not listed yet, done once TestFlight may hand it out (`VALID`).
fn build_state(answer: &str) -> State {
    let during = "processing the build for TestFlight";
    let value = match parsed(Refusal::UploadFailed, answer, during) {
        Ok(value) => value,
        Err(fault) => return State::Failed(fault),
    };
    if value["data"].as_array().is_some_and(Vec::is_empty) {
        return State::Waiting(String::from("not listed yet"));
    }
    let value = &value["data"][0];
    let named = String::from(
        value["attributes"]["processingState"]
            .as_str()
            .unwrap_or_default(),
    );
    match named.as_str() {
        "VALID" => State::Done {
            build: value["id"].as_str().map(String::from),
            state: named,
        },
        "PROCESSING" => State::Waiting(named),
        "" => State::Failed(refused(Refusal::UploadFailed, during, value)),
        _ => State::Failed(failed(during, &named, &Value::Null)),
    }
}

/// `answer` as JSON, else the refusal that App Store Connect answered
/// something else.
pub(crate) fn parsed(code: Refusal, answer: &str, during: &str) -> Result<Value, Fault> {
    serde_json::from_str(answer).map_err(|_| {
        let said: String = answer.chars().take(500).collect();
        fault(
            code,
            format!("App Store Connect answered no JSON while {during}: {said}"),
            fix_for(code),
        )
    })
}

/// What `release` says to do when App Store Connect refused.
const FIX: &str = "read what App Store Connect said; fix the app or its record, then run `release` again with a later version or the same one, which stamps a new build number";

/// What to do when App Store Connect refused a command that failed with
/// `code`: `release`'s [`FIX`], or `store`'s.
fn fix_for(code: Refusal) -> &'static str {
    match code {
        Refusal::UploadFailed => FIX,
        _ => {
            "read what App Store Connect said, fix the app's `store/` or its record there, then run the command again: it changes only what still differs"
        }
    }
}

/// The refusal App Store Connect's `errors` in `value` name.
pub(crate) fn refused(code: Refusal, during: &str, value: &Value) -> Fault {
    let said = described(&value["errors"], &["status", "code", "title", "detail"]);
    let said = if said.is_empty() {
        value.to_string().chars().take(500).collect()
    } else {
        said
    };
    fault(
        code,
        format!("App Store Connect refused while {during}: {said}"),
        fix_for(code),
    )
}

/// The refusal that the upload or the build ended in `state`.
fn failed(during: &str, state: &str, errors: &Value) -> Fault {
    let said = described(errors, &["code", "description"]);
    let said = if said.is_empty() {
        String::new()
    } else {
        format!(": {said}")
    };
    fault(
        Refusal::UploadFailed,
        format!("App Store Connect ended {state} while {during}{said}"),
        FIX,
    )
}

/// Each error of `errors` as its `fields` say it, `; `-separated.
pub(crate) fn described(errors: &Value, fields: &[&str]) -> String {
    let each: Vec<String> = errors
        .as_array()
        .map(|errors| {
            errors
                .iter()
                .map(|error| {
                    let said: Vec<String> = fields
                        .iter()
                        .filter_map(|field| match &error[*field] {
                            Value::String(text) => Some(text.clone()),
                            Value::Null => None,
                            other => Some(other.to_string()),
                        })
                        .collect();
                    said.join(" ")
                })
                .collect()
        })
        .unwrap_or_default();
    each.join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn base64_round_trips_and_base64url_is_unpadded() {
        assert_eq!(base64url(b"hi?>"), "aGk_Pg");
        assert_eq!(base64_decoded("aGk/Pg==\n").unwrap(), b"hi?>");
        assert_eq!(base64_decoded("a*b"), None);
    }

    #[test]
    fn a_der_signature_becomes_jws_r_and_s_of_32_bytes_each() {
        // r with a sign byte (33 bytes), s short (31 bytes).
        let r: Vec<u8> = std::iter::once(0)
            .chain(std::iter::repeat_n(0x80, 32))
            .collect();
        let s = vec![0x11u8; 31];
        let mut der = vec![0x30, (2 + r.len() + 2 + s.len()) as u8, 0x02, r.len() as u8];
        der.extend(&r);
        der.extend([0x02, s.len() as u8]);
        der.extend(&s);
        let raw = raw_signature(&der).unwrap();
        assert_eq!(raw.len(), 64);
        assert_eq!(&raw[..32], &[0x80; 32]);
        assert_eq!(raw[32], 0);
        assert_eq!(&raw[33..], &[0x11; 31]);
        assert_eq!(
            token("a.b", &der).unwrap(),
            format!("a.b.{}", base64url(&raw))
        );
        assert_eq!(raw_signature(&der[..der.len() - 1]), None);
    }

    #[test]
    fn the_token_signs_for_app_store_connect_for_twenty_minutes() {
        let input = signing_input("KEY", "ISSUER", 1000);
        let (header, claims) = input.split_once('.').unwrap();
        let decode = |part: &str| {
            let standard = part.replace('-', "+").replace('_', "/");
            serde_json::from_slice::<Value>(&base64_decoded(&standard).unwrap()).unwrap()
        };
        assert_eq!(
            decode(header),
            json!({"alg": "ES256", "kid": "KEY", "typ": "JWT"})
        );
        assert_eq!(
            decode(claims),
            json!({"iss": "ISSUER", "iat": 1000, "exp": 2200, "aud": "appstoreconnect-v1"})
        );
    }

    #[test]
    fn an_answer_that_is_no_json_says_to_fix_what_the_failed_command_reads() {
        let release = parsed(Refusal::UploadFailed, "<html>", "uploading").unwrap_err();
        assert_eq!(release.fix, FIX);
        let store = parsed(Refusal::StoreFailed, "<html>", "patching").unwrap_err();
        assert!(store.fix.contains("the app's `store/`"), "{store:?}");
    }

    #[test]
    fn an_app_is_found_by_its_bundle_id_or_refused_with_who_makes_it() {
        let answer = r#"{"data": [{"id": "1", "attributes": {"bundleId": "com.example.other"}}, {"id": "2", "attributes": {"bundleId": "com.example.tally"}}]}"#;
        assert_eq!(
            app_id(Refusal::UploadFailed, answer, "com.example.tally").unwrap(),
            "2"
        );
        let fault = app_id(
            Refusal::UploadFailed,
            r#"{"data": []}"#,
            "com.example.tally",
        )
        .unwrap_err();
        assert_eq!(fault.code, Refusal::NoAppRecord);
        assert!(
            fault.fix.contains("New App") && fault.fix.contains("com.example.tally"),
            "{fault:?}"
        );
    }

    #[test]
    fn the_parts_are_read_from_the_reservation() {
        let answer = r#"{"data": {"id": "F", "attributes": {"uploadOperations": [{"method": "PUT", "url": "https://u/1", "offset": 0, "length": 10, "requestHeaders": [{"name": "Content-Type", "value": "application/octet-stream"}]}]}}}"#;
        let (file, parts) = parts(answer).unwrap();
        assert_eq!(file, "F");
        assert_eq!(
            parts,
            [Part {
                method: String::from("PUT"),
                url: String::from("https://u/1"),
                offset: 0,
                length: 10,
                headers: vec![(
                    String::from("Content-Type"),
                    String::from("application/octet-stream")
                )],
            }]
        );
    }

    #[test]
    fn a_refused_request_is_an_upload_failed_quoting_app_store_connect() {
        let answer = r#"{"errors": [{"status": "409", "code": "ENTITY_ERROR.ATTRIBUTE.INVALID", "title": "An attribute value is invalid.", "detail": "cfBundleVersion 7 already exists"}]}"#;
        let fault =
            created(Refusal::UploadFailed, answer, "starting the build upload").unwrap_err();
        assert_eq!(fault.code, Refusal::UploadFailed);
        assert!(
            fault.message.contains("starting the build upload")
                && fault.message.contains("409 ENTITY_ERROR.ATTRIBUTE.INVALID")
                && fault.message.contains("already exists"),
            "{}",
            fault.message
        );
        let fault = parts("<html>bad gateway</html>").unwrap_err();
        assert!(
            fault.message.contains("no JSON") && fault.message.contains("bad gateway"),
            "{}",
            fault.message
        );
    }

    #[test]
    fn an_upload_waits_until_complete_and_a_failed_one_is_refused_with_its_errors() {
        let state = |s: &str| {
            format!(
                r#"{{"data": {{"id": "U", "attributes": {{"state": {{"state": "{s}", "errors": [{{"code": "90062", "description": "bad version"}}]}}}}, "relationships": {{"buildUploadFiles": {{"links": {{}}}}}}}}}}"#
            )
        };
        assert_eq!(
            upload_state(&state("PROCESSING")),
            State::Waiting(String::from("PROCESSING"))
        );
        assert_eq!(
            upload_state(&state("COMPLETE")),
            State::Done {
                build: None,
                state: String::from("COMPLETE")
            }
        );
        let State::Failed(fault) = upload_state(&state("FAILED")) else {
            panic!("not failed")
        };
        assert_eq!(fault.code, Refusal::UploadFailed);
        assert!(
            fault.message.contains("FAILED") && fault.message.contains("90062 bad version"),
            "{}",
            fault.message
        );
    }

    #[test]
    fn a_build_is_done_once_valid_for_testflight() {
        let build = |s: &str| {
            format!(r#"{{"data": [{{"id": "B", "attributes": {{"processingState": "{s}"}}}}]}}"#)
        };
        assert_eq!(
            build_state(r#"{"data": [], "meta": {"paging": {"total": 0}}}"#),
            State::Waiting(String::from("not listed yet"))
        );
        assert_eq!(
            build_state(&build("PROCESSING")),
            State::Waiting(String::from("PROCESSING"))
        );
        assert_eq!(
            build_state(&build("VALID")),
            State::Done {
                build: Some(String::from("B")),
                state: String::from("VALID")
            }
        );
        assert!(
            matches!(build_state(&build("INVALID")), State::Failed(fault) if fault.code == Refusal::UploadFailed)
        );
    }

    /// App Store Connect answering each request as `answers` pairs it,
    /// `<method> <path>`, and keeping what it was asked, in order.
    struct Scripted<'a> {
        answers: &'a [(&'a str, &'a str)],
        asked: std::cell::RefCell<Vec<(String, Value)>>,
    }

    impl Scripted<'_> {
        fn answer(&self, request: String, body: Value) -> &str {
            let answer = self.answers.iter().find(|(asked, _)| *asked == request);
            let (_, answer) = answer.unwrap_or_else(|| panic!("not expected: {request}"));
            self.asked.borrow_mut().push((request, body));
            answer
        }
    }

    impl Connect for Scripted<'_> {
        fn call(&self, method: &str, path: &str, body: &str) -> Result<String, Fault> {
            let body = serde_json::from_str::<Value>(body).unwrap();
            Ok(self.answer(format!("{method} {path}"), body).to_owned())
        }

        fn send(&self, part: &Part) -> Result<(), Fault> {
            let bytes = json!([part.offset, part.length]);
            self.answer(format!("{} {}", part.method, part.url), bytes);
            Ok(())
        }

        fn wait(
            &self,
            path: &str,
            read: fn(&str) -> State,
        ) -> Result<(Option<String>, String), Fault> {
            match read(self.answer(format!("GET {path}"), Value::Null)) {
                State::Done { build, state } => Ok((build, state)),
                State::Failed(fault) => Err(fault),
                State::Waiting(state) => panic!("{path} left waiting: {state}"),
            }
        }
    }

    /// The upload of a Mac package of 15 bytes, answered as `answers`: its
    /// outcome, and each request with its body, or the bytes it sent.
    fn uploaded(answers: &[(&str, &str)]) -> (Result<Uploaded, Fault>, Vec<(String, Value)>) {
        let connect = Scripted {
            answers,
            asked: std::cell::RefCell::default(),
        };
        let package = Package {
            app: "A",
            version: "1.2.3",
            number: "7",
            platform: Platform::Macos,
            name: "Tally.pkg",
            size: 15,
            md5: "abc",
        };
        let outcome = upload(&connect, &package);
        (outcome, connect.asked.into_inner())
    }

    const STARTED: (&str, &str) = ("POST /v1/buildUploads", r#"{"data": {"id": "U"}}"#);
    const RESERVED: (&str, &str) = (
        "POST /v1/buildUploadFiles",
        r#"{"data": {"id": "F", "attributes": {"uploadOperations": [{"method": "PUT", "url": "https://u/1", "offset": 0, "length": 10}, {"method": "PUT", "url": "https://u/2", "offset": 10, "length": 5}]}}}"#,
    );
    const SENT: [(&str, &str); 2] = [("PUT https://u/1", ""), ("PUT https://u/2", "")];
    const COMMIT: &str = "PATCH /v1/buildUploadFiles/F";
    const COMPLETE: (&str, &str) = (
        "GET /v1/buildUploads/U",
        r#"{"data": {"id": "U", "attributes": {"state": {"state": "COMPLETE"}}}}"#,
    );
    const LOOKUP: &str = "GET /v1/builds?filter[app]=A&filter[version]=7&filter[preReleaseVersion.platform]=MAC_OS&fields[builds]=version,processingState";

    #[test]
    fn an_upload_sends_every_part_before_it_commits_and_answers_the_build_it_became() {
        let (outcome, asked) = uploaded(&[
            STARTED,
            RESERVED,
            SENT[0],
            SENT[1],
            (COMMIT, r#"{"data": {"id": "F"}}"#),
            COMPLETE,
            (
                LOOKUP,
                r#"{"data": [{"id": "B", "attributes": {"processingState": "VALID"}}]}"#,
            ),
        ]);
        assert_eq!(
            outcome,
            Ok(Uploaded {
                platform: String::from("MAC_OS"),
                build: String::from("B"),
                processing: String::from("VALID"),
            })
        );
        let expected = [
            (
                STARTED.0,
                json!({"data": {
                    "type": "buildUploads",
                    "attributes": {"cfBundleShortVersionString": "1.2.3", "cfBundleVersion": "7", "platform": "MAC_OS"},
                    "relationships": {"app": {"data": {"type": "apps", "id": "A"}}}
                }}),
            ),
            (
                RESERVED.0,
                json!({"data": {
                    "type": "buildUploadFiles",
                    "attributes": {"assetType": "ASSET", "fileName": "Tally.pkg", "fileSize": 15, "uti": "com.apple.pkg"},
                    "relationships": {"buildUpload": {"data": {"type": "buildUploads", "id": "U"}}}
                }}),
            ),
            (SENT[0].0, json!([0, 10])),
            (SENT[1].0, json!([10, 5])),
            (
                COMMIT,
                json!({"data": {
                    "type": "buildUploadFiles",
                    "id": "F",
                    "attributes": {"sourceFileChecksums": {"file": {"hash": "abc", "algorithm": "MD5"}}, "uploaded": true}
                }}),
            ),
            (COMPLETE.0, Value::Null),
            (LOOKUP, Value::Null),
        ]
        .map(|(request, body)| (String::from(request), body));
        assert_eq!(asked, expected);
    }

    #[test]
    fn an_upload_stops_at_a_refused_commit_and_refuses_a_build_without_its_id() {
        let (outcome, asked) = uploaded(&[
            STARTED,
            RESERVED,
            SENT[0],
            SENT[1],
            (COMMIT, r#"{"errors": [{"status": "409"}]}"#),
        ]);
        let fault = outcome.unwrap_err();
        assert_eq!(fault.code, Refusal::UploadFailed);
        assert_eq!(
            fault.message,
            "App Store Connect refused while committing the build's file: 409"
        );
        assert_eq!(asked.last().unwrap().0, COMMIT);

        let (outcome, _) = uploaded(&[
            STARTED,
            RESERVED,
            SENT[0],
            SENT[1],
            (COMMIT, r#"{"data": {"id": "F"}}"#),
            COMPLETE,
            (
                LOOKUP,
                r#"{"data": [{"attributes": {"processingState": "VALID"}}]}"#,
            ),
        ]);
        let fault = outcome.unwrap_err();
        assert_eq!(fault.code, Refusal::UploadFailed);
        assert!(fault.message.ends_with(" without its id"), "{fault:?}");
    }
}
