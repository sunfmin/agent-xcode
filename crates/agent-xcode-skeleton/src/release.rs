//! What `agent-xcode release` does to an app `new` made: the version and
//! build it stamps into `project.yml`, the scheme it archives for each
//! platform of each edition, the `xcodebuild` runs that archive and export it, and the
//! export options. Pure: the effect crate runs what [`plan`] answers.

use agent_xcode_core::{Fault, Refusal};

use crate::{edition, fault, recorded_list, recorded_name};

/// Where a release builds, inside the app's repository: under `.build/`,
/// which every app's `.gitignore` leaves out.
pub const BUILD_DIR: &str = ".build/release";

/// The settings of `project.yml` a release stamps: the version people see,
/// and the build number App Store Connect tells uploads of it apart by.
const MARKETING: &str = "MARKETING_VERSION";
const BUILD: &str = "CURRENT_PROJECT_VERSION";

/// The setting naming an app target's bundle identifier.
const BUNDLE_ID: &str = "PRODUCT_BUNDLE_IDENTIFIER";

/// A platform a release archives, as `new --platforms` names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Ios,
    Macos,
}

impl Platform {
    /// As App Store Connect's API names it.
    pub fn connect(self) -> &'static str {
        match self {
            Platform::Ios => "IOS",
            Platform::Macos => "MAC_OS",
        }
    }

    /// What `xcodebuild -exportArchive` writes for the App Store: its
    /// extension, and its uniform type identifier.
    pub fn package(self) -> (&'static str, &'static str) {
        match self {
            Platform::Ios => ("ipa", "com.apple.ipa"),
            Platform::Macos => ("pkg", "com.apple.pkg"),
        }
    }

    /// The scheme of an app called `name`, of its edition titled `edition`
    /// (`Cn`; empty for an app of one edition, unnamed), as `project.yml`
    /// names it, and its app target's.
    fn scheme(self, name: &str, edition: &str) -> String {
        match self {
            Platform::Ios => format!("{name}{edition}"),
            Platform::Macos => format!("{name}{edition}Mac"),
        }
    }

    /// `xcodebuild -destination`'s value for an archive.
    fn destination(self) -> &'static str {
        match self {
            Platform::Ios => "generic/platform=iOS",
            Platform::Macos => "generic/platform=macOS",
        }
    }
}

/// One platform's archive, of one edition: its scheme, its app target's
/// bundle identifier (App Store Connect's key for the app it uploads to),
/// and where its archive and its export go, paths in the repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Archive {
    pub platform: Platform,
    pub scheme: String,
    pub bundle_id: String,
    pub archive: String,
    pub export: String,
}

/// What a release of an app does, decided from its record and `project.yml`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// The app's name: its project is `<name>.xcodeproj`.
    pub name: String,
    /// The version, as `MARKETING_VERSION` takes it: `1.2.3`.
    pub version: String,
    /// The build number, as `CURRENT_PROJECT_VERSION` takes it.
    pub build: String,
    /// `project.yml` with the version and the build stamped.
    pub project: String,
    pub archives: Vec<Archive>,
}

/// What the archive and the export sign through: the API key, with which
/// `-allowProvisioningUpdates` fetches what automatic signing needs, and the
/// keychain of the run holding the team's development identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    /// The `.p8`'s path.
    pub path: String,
    /// The run's own keychain's path.
    pub keychain: String,
    pub id: String,
    pub issuer: String,
    pub team: String,
}

/// What `release <given>` of the app at `dir` does, `record` its
/// `agent-xcode.toml` and `project` its `project.yml` (none when missing),
/// `build` the build number: every fault at once when it does nothing.
pub fn plan(
    given: &str,
    build: &str,
    dir: &str,
    record: Option<&str>,
    project: Option<&str>,
) -> Result<Plan, Vec<Fault>> {
    let mut faults = Vec::new();
    let version = match version(given) {
        Some(version) => version,
        None => {
            faults.push(fault(
                Refusal::BadRelease,
                format!("`{given}` is no version App Store Connect takes"),
                "give the version as one to three integers joined by `.`, such as `v1.2.3` or `1.2.3`, as factorium's cut gives $FACTORIUM_VERSION",
            ));
            String::new()
        }
    };
    let not_an_app = |why: String| {
        fault(
            Refusal::NotAnApp,
            format!("{dir} {why}"),
            "run `release` in an app `agent-xcode new` made, or give `--dir` its repository",
        )
    };
    let name = record.and_then(recorded_name);
    let platforms = record.map(|record| recorded_list(record, "platforms"));
    let Some((name, platforms)) = name.zip(platforms) else {
        faults.push(not_an_app(String::from(
            "holds no agent-xcode.toml naming an app",
        )));
        return Err(faults);
    };
    let Some(project) = project else {
        faults.push(not_an_app(String::from("holds no project.yml")));
        return Err(faults);
    };
    let stamped = stamp(project, &version, build);
    if stamped.is_none() {
        faults.push(not_an_app(format!(
            "has a project.yml without `{MARKETING}:` and `{BUILD}:` under `settings: base:`"
        )));
    }
    let editions = record.map(edition::recorded).unwrap_or_default();
    let titles: Vec<String> = if editions.is_empty() {
        vec![String::new()]
    } else {
        editions
            .iter()
            .map(|one| edition::titled(&one.name))
            .collect()
    };
    let mut chosen = Vec::new();
    if platforms.contains(&"ios") {
        chosen.push(Platform::Ios);
    }
    if platforms.contains(&"macos") {
        chosen.push(Platform::Macos);
    }
    let mut archives = Vec::new();
    for platform in &chosen {
        for title in &titles {
            let scheme = platform.scheme(name, title);
            match target_bundle_id(project, &scheme) {
                Some(bundle_id) => archives.push(archive(*platform, scheme, bundle_id)),
                None => faults.push(not_an_app(format!(
                    "has a project.yml whose app target {scheme} names no `{BUNDLE_ID}`"
                ))),
            }
        }
    }
    if chosen.is_empty() {
        faults.push(not_an_app(String::from(
            "has an agent-xcode.toml whose `platforms` names neither `ios` nor `macos`",
        )));
    }
    match (stamped, faults.is_empty()) {
        (Some(project), true) => Ok(Plan {
            name: String::from(name),
            version,
            build: String::from(build),
            project,
            archives,
        }),
        _ => Err(faults),
    }
}

/// `given`, a cut's version, as `MARKETING_VERSION` takes it: one to three
/// integers joined by `.`, the `v` before them dropped.
pub fn version(given: &str) -> Option<String> {
    let bare = given.strip_prefix('v').unwrap_or(given);
    let parts: Vec<&str> = bare.split('.').collect();
    let integers = parts
        .iter()
        .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()));
    (integers && parts.len() <= 3).then(|| String::from(bare))
}

/// `project` with its `MARKETING_VERSION` set to `version` and its
/// `CURRENT_PROJECT_VERSION` to `build`, each line kept as it is indented;
/// none when it lacks either.
pub fn stamp(project: &str, version: &str, build: &str) -> Option<String> {
    let mut stamped = String::with_capacity(project.len());
    let (mut marketing, mut numbered) = (false, false);
    for line in project.split_inclusive('\n') {
        let trimmed = line.trim_start();
        let indent = line.get(..line.len().saturating_sub(trimmed.len()));
        let setting = |key: &str, value: &str| {
            let rest = trimmed.strip_prefix(key)?.strip_prefix(':')?;
            let end = if rest.ends_with('\n') { "\n" } else { "" };
            Some(format!("{}{key}: \"{value}\"{end}", indent.unwrap_or("")))
        };
        if let Some(written) = setting(MARKETING, version) {
            marketing = true;
            stamped.push_str(&written);
        } else if let Some(written) = setting(BUILD, build) {
            numbered = true;
            stamped.push_str(&written);
        } else {
            stamped.push_str(line);
        }
    }
    (marketing && numbered).then_some(stamped)
}

/// The bundle identifier of `project`'s app targets: its first
/// `PRODUCT_BUNDLE_IDENTIFIER`, which `new` writes for the iOS app (or, in
/// a macOS-only app, the Mac's), before its tests'.
pub(crate) fn bundle_id(project: &str) -> Option<&str> {
    project
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix(BUNDLE_ID))
        .filter_map(|rest| rest.strip_prefix(':'))
        .map(|value| value.trim().trim_matches('"'))
        .find(|value| !value.is_empty())
}

/// The bundle identifier of `project`'s app target `target`: the first
/// `PRODUCT_BUNDLE_IDENTIFIER` after its line `  <target>:`, else, for a
/// project that names the target nowhere, its first.
fn target_bundle_id<'a>(project: &'a str, target: &str) -> Option<&'a str> {
    let opening = format!("  {target}:");
    match project.split_once(&format!("\n{opening}\n")) {
        Some((_, rest)) => bundle_id(rest),
        None => bundle_id(project),
    }
}

/// The archive of `platform` by `scheme`, its app's bundle identifier
/// `bundle_id`.
fn archive(platform: Platform, scheme: String, bundle_id: &str) -> Archive {
    let export = format!("{BUILD_DIR}/{scheme}");
    Archive {
        platform,
        archive: format!("{BUILD_DIR}/{scheme}.xcarchive"),
        export,
        scheme,
        bundle_id: String::from(bundle_id),
    }
}

/// `xcodebuild`'s arguments that archive `archive` of the app `name`: signed
/// automatically through `key`, or, with none, with signing off, as far as
/// an archive goes without an account.
pub fn archive_args(name: &str, archive: &Archive, key: Option<&Key>) -> Vec<String> {
    let mut args: Vec<String> = [
        "archive",
        "-project",
        &format!("{name}.xcodeproj"),
        "-scheme",
        &archive.scheme,
        "-destination",
        archive.platform.destination(),
        "-archivePath",
        &archive.archive,
        "-derivedDataPath",
        &format!("{BUILD_DIR}/DerivedData"),
        "-clonedSourcePackagesDirPath",
        &format!("{BUILD_DIR}/SourcePackages"),
        "-skipPackagePluginValidation",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    match key {
        Some(key) => {
            args.extend(authenticated(key));
            args.push(format!("DEVELOPMENT_TEAM={}", key.team));
            args.push(String::from("CODE_SIGN_STYLE=Automatic"));
            args.push(format!("OTHER_CODE_SIGN_FLAGS=--keychain {}", key.keychain));
        }
        None => args.push(String::from("CODE_SIGNING_ALLOWED=NO")),
    }
    args
}

/// `xcodebuild`'s arguments that export `archive` for App Store Connect,
/// with the options at `options`, signed through `key`.
pub fn export_args(archive: &Archive, options: &str, key: &Key) -> Vec<String> {
    let mut args: Vec<String> = [
        "-exportArchive",
        "-archivePath",
        &archive.archive,
        "-exportPath",
        &archive.export,
        "-exportOptionsPlist",
        options,
    ]
    .into_iter()
    .map(String::from)
    .collect();
    args.extend(authenticated(key));
    args
}

/// The arguments that let `xcodebuild` sign through the API key.
fn authenticated(key: &Key) -> Vec<String> {
    [
        "-allowProvisioningUpdates",
        "-authenticationKeyPath",
        &key.path,
        "-authenticationKeyID",
        &key.id,
        "-authenticationKeyIssuerID",
        &key.issuer,
    ]
    .into_iter()
    .map(String::from)
    .collect()
}

/// The export options: App Store Connect's distribution, signed
/// automatically for `team`, written to a file, uploaded by `release`
/// itself, the build number as stamped.
pub fn export_options(team: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">
<plist version=\"1.0\">
<dict>
\t<key>method</key>
\t<string>app-store-connect</string>
\t<key>destination</key>
\t<string>export</string>
\t<key>signingStyle</key>
\t<string>automatic</string>
\t<key>teamID</key>
\t<string>{team}</string>
\t<key>manageAppVersionAndBuildNumber</key>
\t<false/>
\t<key>uploadSymbols</key>
\t<true/>
</dict>
</plist>
"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const RECORD: &str = "name = \"Tally\"\nplatforms = [\"ios\", \"macos\"]\nui = \"swiftui\"\n";

    const PROJECT: &str = "settings:\n  base:\n    MARKETING_VERSION: \"0.1.0\"\n    CURRENT_PROJECT_VERSION: \"1\"\ntargets:\n  Tally:\n    settings:\n      base:\n        PRODUCT_BUNDLE_IDENTIFIER: com.example.tally\n  TallyRenderTests:\n    settings:\n      base:\n        PRODUCT_BUNDLE_IDENTIFIER: com.example.tally.render-tests\n";

    fn key() -> Key {
        Key {
            path: String::from("/k/AuthKey.p8"),
            keychain: String::from("/k/release.keychain-db"),
            id: String::from("KEY"),
            issuer: String::from("ISSUER"),
            team: String::from("TEAM"),
        }
    }

    #[test]
    fn a_cut_version_loses_its_v_and_a_bad_one_is_none() {
        assert_eq!(version("v1.2.3").as_deref(), Some("1.2.3"));
        assert_eq!(version("2").as_deref(), Some("2"));
        for bad in ["v1.2.3.4", "1..2", "1.2-beta", "", "v", "x1"] {
            assert_eq!(version(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_version_and_build_are_stamped_and_nothing_else_changes() {
        let stamped = stamp(PROJECT, "1.2.3", "1765000000").unwrap();
        assert_eq!(
            stamped,
            PROJECT
                .replace(
                    "MARKETING_VERSION: \"0.1.0\"",
                    "MARKETING_VERSION: \"1.2.3\""
                )
                .replace(
                    "CURRENT_PROJECT_VERSION: \"1\"",
                    "CURRENT_PROJECT_VERSION: \"1765000000\""
                )
        );
        assert_eq!(
            stamp(&stamped, "1.2.4", "2").unwrap(),
            stamp(PROJECT, "1.2.4", "2").unwrap()
        );
        assert_eq!(
            stamp(
                "settings:\n  base:\n    MARKETING_VERSION: \"0.1.0\"\n",
                "1",
                "2"
            ),
            None
        );
    }

    #[test]
    fn a_plan_archives_each_platform_by_its_scheme() {
        let plan = plan("v1.2.3", "7", "/app", Some(RECORD), Some(PROJECT)).unwrap();
        assert!(
            plan.archives
                .iter()
                .all(|a| a.bundle_id == "com.example.tally")
        );
        assert_eq!(plan.version, "1.2.3");
        let schemes: Vec<(&str, &str, &str)> = plan
            .archives
            .iter()
            .map(|a| (a.scheme.as_str(), a.archive.as_str(), a.export.as_str()))
            .collect();
        assert_eq!(
            schemes,
            [
                (
                    "Tally",
                    ".build/release/Tally.xcarchive",
                    ".build/release/Tally"
                ),
                (
                    "TallyMac",
                    ".build/release/TallyMac.xcarchive",
                    ".build/release/TallyMac"
                ),
            ]
        );
    }

    #[test]
    fn a_plan_names_every_fault_at_once() {
        let faults = plan("1.x", "7", "/app", Some(RECORD), Some("name: Tally\n")).unwrap_err();
        let codes: Vec<Refusal> = faults.iter().map(|f| f.code).collect();
        assert_eq!(
            codes,
            [
                Refusal::BadRelease,
                Refusal::NotAnApp,
                Refusal::NotAnApp,
                Refusal::NotAnApp
            ],
            "no MARKETING_VERSION, then no bundle identifier in the iOS and the macOS target"
        );
        let faults = plan("1.0", "7", "/app", None, Some(PROJECT)).unwrap_err();
        assert_eq!(faults.len(), 1);
        assert!(faults[0].message.contains("agent-xcode.toml"), "{faults:?}");
    }

    /// A record whose `platforms` names neither is refused, never a plan that
    /// archives nothing.
    #[test]
    fn a_plan_for_no_platform_is_refused_naming_the_two() {
        let record = "name = \"Tally\"\nplatforms = [\"tvos\"]\n";
        let faults = plan("1.0", "7", "/app", Some(record), Some(PROJECT)).unwrap_err();
        assert_eq!(faults.len(), 1, "{faults:?}");
        assert_eq!(faults[0].code, Refusal::NotAnApp);
        assert_eq!(
            faults[0].message,
            "/app has an agent-xcode.toml whose `platforms` names neither `ios` nor `macos`"
        );
    }

    #[test]
    fn a_signed_archive_signs_automatically_through_the_key_in_the_runs_keychain() {
        let plan = plan("1.0", "7", "/app", Some(RECORD), Some(PROJECT)).unwrap();
        let args = archive_args("Tally", &plan.archives[0], Some(&key())).join(" ");
        assert_eq!(
            args,
            "archive -project Tally.xcodeproj -scheme Tally -destination generic/platform=iOS -archivePath .build/release/Tally.xcarchive -derivedDataPath .build/release/DerivedData -clonedSourcePackagesDirPath .build/release/SourcePackages -skipPackagePluginValidation -allowProvisioningUpdates -authenticationKeyPath /k/AuthKey.p8 -authenticationKeyID KEY -authenticationKeyIssuerID ISSUER DEVELOPMENT_TEAM=TEAM CODE_SIGN_STYLE=Automatic OTHER_CODE_SIGN_FLAGS=--keychain /k/release.keychain-db"
        );
        let unsigned = archive_args("Tally", &plan.archives[1], None);
        assert_eq!(
            unsigned.last().map(String::as_str),
            Some("CODE_SIGNING_ALLOWED=NO")
        );
        assert!(unsigned.contains(&String::from("generic/platform=macOS")));
        assert!(
            !unsigned
                .iter()
                .any(|arg| arg.starts_with("-authentication"))
        );
    }

    #[test]
    fn the_export_is_for_app_store_connect_and_uploads_nothing_itself() {
        let plan = plan("1.0", "7", "/app", Some(RECORD), Some(PROJECT)).unwrap();
        let args = export_args(&plan.archives[0], "/k/ExportOptions.plist", &key()).join(" ");
        assert_eq!(
            args,
            "-exportArchive -archivePath .build/release/Tally.xcarchive -exportPath .build/release/Tally -exportOptionsPlist /k/ExportOptions.plist -allowProvisioningUpdates -authenticationKeyPath /k/AuthKey.p8 -authenticationKeyID KEY -authenticationKeyIssuerID ISSUER"
        );
        let options = export_options("TEAM");
        for held in [
            "<string>app-store-connect</string>",
            "<key>destination</key>\n\t<string>export</string>",
            "<string>automatic</string>",
            "<string>TEAM</string>",
        ] {
            assert!(options.contains(held), "{held}");
        }
    }
}
