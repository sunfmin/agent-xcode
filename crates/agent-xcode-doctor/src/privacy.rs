//! What an app declares of its privacy, held to what it does: the privacy
//! manifest to the required-reason APIs its code calls and to the data
//! inventory, the SDK inventory to the packages `Package.resolved` pins and
//! to the editions kept in the country, and the Info.plist's purpose strings
//! to the app's languages and to whether it tracks.

use agent_xcode_core::{Drift, Rule};
use agent_xcode_skeleton::{
    Collected, DATA_INVENTORY, SDK_INVENTORY, Sdk, collected, linked_sdks, takes_compliance,
};
use regex::Regex;
use serde_json::Value;

use crate::{RECORD, Repo, at, base, code, numbered, swift_comment, vendored};
use plist::Value as Plist;

/// The privacy manifest's name.
const MANIFEST: &str = "PrivacyInfo.xcprivacy";

/// Each required-reason category, and a pattern of the calls of its APIs a
/// line of Swift shows.
const CATEGORIES: [(&str, &str); 5] = [
    (
        "NSPrivacyAccessedAPICategoryUserDefaults",
        r"\bUserDefaults\b|@AppStorage\b|\bNSUserDefaults\b",
    ),
    (
        "NSPrivacyAccessedAPICategoryFileTimestamp",
        r"\b(creationDate|contentModificationDate|attributeModificationDate|contentAccessDate)Key\b|\bFileAttributeKey\.(creationDate|modificationDate)\b|\bNSFile(Creation|Modification)Date\b|\bfile(Creation|Modification)Date\(\)|\b(stat|fstat|lstat|fstatat|getattrlist|fgetattrlist|getattrlistat|getattrlistbulk)\(",
    ),
    (
        "NSPrivacyAccessedAPICategorySystemBootTime",
        r"\bsystemUptime\b|\bmach_absolute_time\(",
    ),
    (
        "NSPrivacyAccessedAPICategoryDiskSpace",
        r"\bvolume(Available|Total)Capacity(ForImportantUsage|ForOpportunisticUsage)?Key\b|\bsystem(Free)?Size\b|\b(statfs|statvfs|fstatfs|fstatvfs)\(",
    ),
    (
        "NSPrivacyAccessedAPICategoryActiveKeyboards",
        r"\bactiveInputModes\b",
    ),
];

/// The property list `text` holds in XML: none when it holds none.
fn parse(text: &str) -> Option<Plist> {
    Plist::from_reader_xml(text.as_bytes()).ok()
}

/// The value of `key` in the dictionary `value`.
fn get<'a>(value: &'a Plist, key: &str) -> Option<&'a Plist> {
    value.as_dictionary()?.get(key)
}

/// The items of the array of `key` in the dictionary `value`, none when it
/// has none.
fn items<'a>(value: &'a Plist, key: &str) -> &'a [Plist] {
    get(value, key)
        .and_then(Plist::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
}

/// The purpose string of the Info.plist that asks to track.
const TRACKING: &str = "NSUserTrackingUsageDescription";

/// The privacy manifests of the app: each `PrivacyInfo.xcprivacy` that is
/// not an embedded framework's, with its path and what it holds.
fn manifests<'a>(repo: &'a Repo) -> Vec<(&'a str, Plist)> {
    let mut found = Vec::new();
    for (path, text) in
        repo.read(|path| base(path) == MANIFEST && !vendored(path) && framework(path).is_none())
    {
        if let Some(plist) = parse(text) {
            found.push((path, plist));
        }
    }
    found
}

/// The embedded framework `path` is in: the path of its outermost
/// `.framework` or `.xcframework` directory.
fn framework(path: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        parts.push(part);
        if part.ends_with(".framework") || part.ends_with(".xcframework") {
            return Some(parts.join("/"));
        }
    }
    None
}

/// Whether `path` is a test's, under a directory named `…Tests`: no app
/// ships it.
fn test(path: &str) -> bool {
    path.split('/')
        .rev()
        .skip(1)
        .any(|part| part.ends_with("Tests"))
}

/// `required_reason`: the first call in the code the app ships of each
/// required-reason category no manifest declares with a reason, and each
/// embedded framework with no manifest of its own.
pub(crate) fn required_reason(repo: &Repo) -> Vec<Drift> {
    let manifests = manifests(repo);
    let mut declared: Vec<&str> = Vec::new();
    for (_, plist) in &manifests {
        declared.extend(accessed(plist));
    }
    let mut drifts = Vec::new();
    let mut shipped: Vec<(&str, &str)> = repo.swift();
    shipped.retain(|(path, _)| !test(path) && framework(path).is_none());
    for (category, calls) in CATEGORIES {
        let Ok(pattern) = Regex::new(calls) else {
            continue;
        };
        if declared.contains(&category) {
            continue;
        }
        let first = shipped.iter().find_map(|(path, text)| {
            numbered(text)
                .find(|(_, line)| !swift_comment(line) && pattern.is_match(code(line)))
                .map(|(number, line)| (*path, number, line))
        });
        if let Some((path, number, line)) = first {
            let declares = manifests.first().map_or_else(
                || format!("Apps/Shared/{MANIFEST}, in every app target"),
                |(path, _)| String::from(*path),
            );
            drifts.push(at(
                Rule::RequiredReason,
                path,
                Some(number),
                format!(
                    "`{}` calls an API of {category}, a required-reason API, and no {MANIFEST} declares it with a reason: App Store Connect refuses the upload",
                    line.trim()
                ),
                format!(
                    "to `NSPrivacyAccessedAPITypes` of {declares}, add a dictionary with `NSPrivacyAccessedAPIType` {category} and `NSPrivacyAccessedAPITypeReasons`, the code of each reason Apple's list gives that is true of the app (`agent-xcode help privacy`)"
                ),
            ));
        }
    }
    let mut frameworks: Vec<String> = Vec::new();
    for file in repo.files {
        if let Some(dir) = framework(&file.path)
            && !vendored(&file.path)
            && !frameworks.contains(&dir)
        {
            frameworks.push(dir);
        }
    }
    for dir in frameworks {
        let inside = format!("{dir}/");
        let carries = repo
            .files
            .iter()
            .any(|file| file.path.starts_with(&inside) && base(&file.path) == MANIFEST);
        if !carries {
            drifts.push(at(
                Rule::RequiredReason,
                &dir,
                None,
                format!("the embedded framework {dir} carries no {MANIFEST} of its own: App Store Connect refuses an app that embeds a commonly used SDK without one"),
                String::from("take a release of the SDK that carries its privacy manifest, or one the SDK's developer publishes for it, and embed that"),
            ));
        }
    }
    drifts
}

/// The required-reason categories `manifest` declares, each with a reason.
fn accessed(manifest: &Plist) -> Vec<&str> {
    let mut declared = Vec::new();
    for one in items(manifest, "NSPrivacyAccessedAPITypes") {
        let mut reasoned = false;
        for reason in items(one, "NSPrivacyAccessedAPITypeReasons") {
            reasoned |= reason
                .as_string()
                .is_some_and(|code| !code.trim().is_empty());
        }
        if let Some(category) = get(one, "NSPrivacyAccessedAPIType").and_then(Plist::as_string)
            && reasoned
        {
            declared.push(category);
        }
    }
    declared
}

/// What the manifests `manifests` say the app collects, as the data
/// inventory's [`Collected`] says it, sorted.
fn declared_collected(manifests: &[(&str, Plist)]) -> Vec<Collected> {
    let mut kinds = Vec::new();
    for (_, manifest) in manifests {
        for one in items(manifest, "NSPrivacyCollectedDataTypes") {
            let flag = |key: &str| get(one, key).and_then(Plist::as_boolean).unwrap_or(false);
            let mut purposes: Vec<String> = Vec::new();
            for purpose in items(one, "NSPrivacyCollectedDataTypePurposes") {
                if let Some(purpose) = purpose.as_string() {
                    purposes.push(String::from(purpose));
                }
            }
            purposes.sort();
            let kind = get(one, "NSPrivacyCollectedDataType").and_then(Plist::as_string);
            kinds.push(Collected {
                kind: String::from(kind.unwrap_or_default()),
                linked: flag("NSPrivacyCollectedDataTypeLinked"),
                tracking: flag("NSPrivacyCollectedDataTypeTracking"),
                purposes,
            });
        }
    }
    kinds.sort();
    kinds
}

/// A kind of data as a finding says it.
fn said(kind: &Collected) -> String {
    format!(
        "{} (linked {}, tracking {}, purposes {})",
        kind.kind,
        kind.linked,
        kind.tracking,
        if kind.purposes.is_empty() {
            String::from("none")
        } else {
            kind.purposes.join(", ")
        }
    )
}

/// `collected_data`: each kind of data the manifests declare otherwise
/// than the data inventory lists it, for an app that keeps one.
pub(crate) fn collected_data(repo: &Repo) -> Vec<Drift> {
    let Some(inventory) = repo.text(DATA_INVENTORY) else {
        return Vec::new();
    };
    let expected = collected(inventory);
    let manifests = manifests(repo);
    let fix = format!(
        "make {MANIFEST}'s `NSPrivacyCollectedDataTypes` a dictionary for each kind of data {DATA_INVENTORY} lists, its items of that kind together: `NSPrivacyCollectedDataType`, `NSPrivacyCollectedDataTypeLinked` and `NSPrivacyCollectedDataTypeTracking` true when any item is, and `NSPrivacyCollectedDataTypePurposes` each of their purposes (`agent-xcode help privacy`)"
    );
    let Some((path, text)) = manifests
        .first()
        .and_then(|(path, _)| repo.text(path).map(|text| (*path, text)))
    else {
        if expected.is_empty() {
            return Vec::new();
        }
        return vec![at(
            Rule::CollectedData,
            DATA_INVENTORY,
            None,
            format!(
                "{DATA_INVENTORY} lists what the app collects, and the app has no {MANIFEST} that declares it"
            ),
            format!("add Apps/Shared/{MANIFEST} to every app target; {fix}"),
        )];
    };
    let declared = declared_collected(&manifests);
    let mut drifts = Vec::new();
    for kind in &expected {
        if declared.contains(kind) {
            continue;
        }
        let as_declared = declared
            .iter()
            .find(|one| one.kind == kind.kind)
            .map_or_else(|| String::from("not at all"), said);
        drifts.push(at(
            Rule::CollectedData,
            path,
            line_with(text, &kind.kind),
            format!(
                "{DATA_INVENTORY} lists {}, and {MANIFEST} declares it {as_declared}",
                said(kind)
            ),
            fix.clone(),
        ));
    }
    for kind in &declared {
        if expected.iter().any(|one| one.kind == kind.kind) {
            continue;
        }
        drifts.push(at(
            Rule::CollectedData,
            path,
            line_with(text, &kind.kind),
            format!(
                "{MANIFEST} declares {}, which {DATA_INVENTORY} lists no item of",
                said(kind)
            ),
            format!(
                "list in {DATA_INVENTORY} what the app collects of it, or take it out of {MANIFEST}"
            ),
        ));
    }
    drifts
}

/// The number of the first line of `text` holding `part`.
fn line_with(text: &str, part: &str) -> Option<usize> {
    numbered(text)
        .find(|(_, line)| line.contains(part))
        .map(|(number, _)| number)
}

/// A package `Package.resolved` pins: its identity and its URL.
pub(crate) struct Pin {
    pub(crate) identity: String,
    url: String,
}

/// The pins of the `Package.resolved` `text`, of its format 1, 2 or 3.
pub(crate) fn pins(text: &str) -> Vec<Pin> {
    let Ok(resolved) = serde_json::from_str::<Value>(text) else {
        return Vec::new();
    };
    let listed = resolved
        .get("pins")
        .or_else(|| resolved.get("object").and_then(|object| object.get("pins")))
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let mut found = Vec::new();
    for pin in listed {
        let url = pin
            .get("location")
            .or_else(|| pin.get("repositoryURL"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        let identity = pin
            .get("identity")
            .and_then(Value::as_str)
            .map_or_else(|| identity_of(url), str::to_ascii_lowercase);
        found.push(Pin {
            identity,
            url: String::from(url),
        });
    }
    found
}

/// The identity SwiftPM gives the package at `url`: the last part of its
/// path, without `.git`, lowercased.
fn identity_of(url: &str) -> String {
    let last = url.trim_end_matches('/').rsplit('/').next().unwrap_or(url);
    last.trim_end_matches(".git").to_ascii_lowercase()
}

/// The SDKs of the app's inventory, for an app made `--with compliance`
/// whose inventory keeps its format.
fn sdks(repo: &Repo) -> Option<Vec<Sdk>> {
    let record = repo.text(RECORD).unwrap_or_default();
    if !takes_compliance(record) {
        return None;
    }
    repo.text(SDK_INVENTORY)
        .and_then(|text| linked_sdks(record, text))
}

/// `sdk_inventory`: each package a committed `Package.resolved` pins that is
/// no SDK of the inventory, Apple's and the runtime aside, and each SDK
/// whose `package` none pins.
pub(crate) fn sdk_inventory(repo: &Repo) -> Vec<Drift> {
    let Some(sdks) = sdks(repo) else {
        return Vec::new();
    };
    let resolved = repo.read(|path| base(path) == "Package.resolved" && !vendored(path));
    if resolved.is_empty() {
        return Vec::new();
    }
    let identities: Vec<String> = sdks
        .iter()
        .map(|sdk| {
            sdk.package
                .clone()
                .unwrap_or_else(|| sdk.name.to_ascii_lowercase())
        })
        .collect();
    let mut pinned: Vec<String> = Vec::new();
    let mut drifts = Vec::new();
    for (path, text) in resolved {
        for pin in pins(text) {
            pinned.push(pin.identity.clone());
            if crate::dependency::first_party(&pin.url) || identities.contains(&pin.identity) {
                continue;
            }
            drifts.push(at(
                Rule::SdkInventory,
                path,
                line_with(text, &format!("\"{}\"", pin.identity)),
                format!("{path} pins {} ({}), and {SDK_INVENTORY} lists no SDK it is the package of", pin.identity, pin.url),
                format!("add the SDK to {SDK_INVENTORY} with `package: {}`, whether the app links it or a package it links brings it, then run `agent-xcode telemetry` (`agent-xcode help compliance`)", pin.identity),
            ));
        }
    }
    let inventory = repo.text(SDK_INVENTORY).unwrap_or_default();
    for sdk in &sdks {
        let Some(package) = &sdk.package else {
            continue;
        };
        if pinned.contains(package) {
            continue;
        }
        drifts.push(at(
            Rule::SdkInventory,
            SDK_INVENTORY,
            line_with(inventory, &format!("package: {package}")),
            format!("{SDK_INVENTORY}'s {} comes in the package {package}, which no Package.resolved pins: the app no longer links it", sdk.name),
            format!("take {} out of {SDK_INVENTORY}, or correct its `package` to the identity Package.resolved pins it by; then run `agent-xcode telemetry`", sdk.name),
        ));
    }
    drifts
}

/// The strings of the TOML list `value`, none of anything else.
fn strings(value: Option<&toml::Value>) -> Vec<String> {
    let mut found = Vec::new();
    for one in value
        .and_then(toml::Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
    {
        if let Some(one) = one.as_str() {
            found.push(String::from(one));
        }
    }
    found
}

/// `overseas_sdk`: each SDK `agent-xcode.toml`'s `[residency]` lists as
/// `overseas` that an edition it keeps in the country links, and each name
/// of it that is nothing.
pub(crate) fn overseas_sdk(repo: &Repo, table: &toml::Table) -> Vec<Drift> {
    let Some(residency) = table.get("residency") else {
        return Vec::new();
    };
    let record = repo.text(RECORD).unwrap_or_default();
    let residency_line = line_with(record, "[residency]");
    let wrong = |finding: String, fix: &str| {
        at(
            Rule::OverseasSdk,
            RECORD,
            residency_line,
            finding,
            String::from(fix),
        )
    };
    let Some(text) = repo.text(SDK_INVENTORY) else {
        return vec![wrong(
            format!(
                "[residency] names what may not leave the country, and the app has no {SDK_INVENTORY} saying which SDKs each edition links"
            ),
            "take `compliance` (`agent-xcode add compliance`) and list each SDK in sdk-inventory.yaml (`agent-xcode help compliance`)",
        )];
    };
    // An inventory that breaks its format is compliance_declarations' finding.
    let Some(sdks) = linked_sdks(record, text) else {
        return Vec::new();
    };
    let app_editions = strings(table.get("editions"));
    let kept = strings(residency.get("editions"));
    let mut drifts = Vec::new();
    for edition in &kept {
        if !app_editions.contains(edition) {
            drifts.push(wrong(
                format!("[residency]'s editions name {edition}, which is no edition of the app"),
                "name in `editions` each edition of agent-xcode.toml whose users' data stays in the country; an app of one edition leaves `editions` out",
            ));
        }
    }
    let inventory = repo.text(SDK_INVENTORY).unwrap_or_default();
    for name in strings(residency.get("overseas")) {
        let Some(sdk) = sdks.iter().find(|sdk| sdk.name.eq_ignore_ascii_case(&name)) else {
            drifts.push(wrong(
                format!("[residency]'s overseas names {name}, which is no SDK of {SDK_INVENTORY}"),
                "name each SDK as sdk-inventory.yaml's `name` does",
            ));
            continue;
        };
        let mut linking: Vec<&str> = Vec::new();
        if app_editions.is_empty() {
            linking.push("the app");
        }
        for edition in &kept {
            if sdk.editions.is_empty() || sdk.editions.contains(edition) {
                linking.push(edition);
            }
        }
        if linking.is_empty() {
            continue;
        }
        drifts.push(at(
            Rule::OverseasSdk,
            SDK_INVENTORY,
            line_with(inventory, &format!("name: {}", sdk.name)),
            format!("{} sends data out of the country, as agent-xcode.toml's [residency] lists it, and {} keeps its users' data in the country and links it", sdk.name, linking.join(", ")),
            format!("link {} only in the editions that may send data abroad (its `editions` in sdk-inventory.yaml, and those editions' targets in project.yml), and give the edition kept in the country an SDK whose data stays there (`agent-xcode help compliance`)", sdk.name),
        ));
    }
    drifts
}

/// Each purpose string of the app's Info.plists and of `project.yml`'s
/// `INFOPLIST_KEY_` settings whose key is `wanted`: its key, file and line.
fn purpose_strings<'a>(
    repo: &'a Repo,
    wanted: impl Fn(&str) -> bool,
) -> Vec<(String, &'a str, Option<usize>)> {
    let mut found = Vec::new();
    for (path, text) in
        repo.read(|path| base(path) == "Info.plist" && !vendored(path) && framework(path).is_none())
    {
        let Some(dict) = parse(text).and_then(Plist::into_dictionary) else {
            continue;
        };
        for key in dict.keys() {
            if wanted(key) {
                found.push((
                    String::from(key),
                    path,
                    line_with(text, &format!("<key>{key}</key>")),
                ));
            }
        }
    }
    let Ok(setting) = Regex::new(r"^\s*INFOPLIST_KEY_(\w+)\s*:") else {
        return found;
    };
    for (path, text) in repo.read(|path| base(path) == "project.yml" && !vendored(path)) {
        for (number, line) in numbered(text) {
            if let Some(key) = setting.captures(line).and_then(|captures| captures.get(1))
                && wanted(key.as_str())
            {
                found.push((String::from(key.as_str()), path, Some(number)));
            }
        }
    }
    found
}

/// The String Catalog `text` as JSON: its source language and each
/// language a string of it is translated into.
fn catalog_languages(text: &str) -> Option<(String, Vec<String>)> {
    let catalog = serde_json::from_str::<Value>(text).ok()?;
    let source = String::from(catalog.get("sourceLanguage")?.as_str()?);
    let mut languages = Vec::new();
    let empty = serde_json::Map::new();
    let strings = catalog
        .get("strings")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    for string in strings.values() {
        let localized = string
            .get("localizations")
            .and_then(Value::as_object)
            .unwrap_or(&empty);
        for language in localized.keys() {
            if !languages.contains(language) {
                languages.push(language.clone());
            }
        }
    }
    Some((source, languages))
}

/// Whether the purpose string `key` is translated into `language` in one
/// of the String Catalogs `catalogs` or of the `InfoPlist.strings` files
/// `strings`.
fn translated(key: &str, language: &str, catalogs: &[Value], strings: &[(&str, &str)]) -> bool {
    for catalog in catalogs {
        if catalog.get("sourceLanguage").and_then(Value::as_str) == Some(language) {
            return true;
        }
        let localized = catalog
            .get("strings")
            .and_then(|strings| strings.get(key))
            .and_then(|string| string.get("localizations"));
        if localized
            .and_then(|localized| localized.get(language))
            .is_some()
        {
            return true;
        }
    }
    let lproj = format!("{language}.lproj");
    let quoted = format!("\"{key}\"");
    let bare = format!("{key} ");
    for (path, text) in strings {
        if path.split('/').any(|part| part == lproj)
            && text
                .lines()
                .map(str::trim_start)
                .any(|line| line.starts_with(&quoted) || line.starts_with(&bare))
        {
            return true;
        }
    }
    false
}

/// `usage_description`: each permission's purpose string with no
/// translation in a language of the app's String Catalog.
pub(crate) fn usage_description(repo: &Repo) -> Vec<Drift> {
    let purposes = purpose_strings(repo, |key| {
        key.starts_with("NS") && key.ends_with("UsageDescription")
    });
    if purposes.is_empty() {
        return Vec::new();
    }
    let mut source = None;
    let mut languages: Vec<String> = Vec::new();
    for (_, text) in repo.read(|path| base(path) == "Localizable.xcstrings" && !vendored(path)) {
        if let Some((language, more)) = catalog_languages(text) {
            source.get_or_insert(language);
            for one in more {
                if !languages.contains(&one) {
                    languages.push(one);
                }
            }
        }
    }
    let mut info_catalogs: Vec<Value> = Vec::new();
    for (_, text) in repo.read(|path| base(path) == "InfoPlist.xcstrings" && !vendored(path)) {
        if let Ok(catalog) = serde_json::from_str::<Value>(text) {
            info_catalogs.push(catalog);
        }
    }
    let strings = repo.read(|path| base(path) == "InfoPlist.strings" && !vendored(path));
    let mut drifts = Vec::new();
    for (key, path, line) in purposes {
        let mut missing: Vec<&str> = Vec::new();
        for language in &languages {
            if Some(language) != source.as_ref()
                && !translated(&key, language, &info_catalogs, &strings)
            {
                missing.push(language);
            }
        }
        if missing.is_empty() {
            continue;
        }
        drifts.push(at(
            Rule::UsageDescription,
            path,
            line,
            format!("{key}, the purpose iOS shows when it asks the user's permission, has no translation in {}, which the app's String Catalog has", missing.join(", ")),
            format!("translate {key} into each in Apps/Shared/InfoPlist.xcstrings, a String Catalog in every app target whose keys are the Info.plist's (`agent-xcode help privacy`)"),
        ));
    }
    drifts
}

/// `tracking_description`: each place the Info.plist asks to track, in an
/// app that tracks no one.
pub(crate) fn tracking_description(repo: &Repo) -> Vec<Drift> {
    let inventory_tracks = repo
        .text(DATA_INVENTORY)
        .is_some_and(|text| collected(text).iter().any(|kind| kind.tracking));
    let manifest_tracks = manifests(repo).iter().any(|(_, manifest)| {
        get(manifest, "NSPrivacyTracking").and_then(Plist::as_boolean) == Some(true)
    });
    if inventory_tracks || manifest_tracks {
        return Vec::new();
    }
    purpose_strings(repo, |key| key == TRACKING)
        .into_iter()
        .map(|(_, path, line)| {
            at(
                Rule::TrackingDescription,
                path,
                line,
                format!("{TRACKING} asks the user to allow tracking, and no item of {DATA_INVENTORY} and no {MANIFEST} says the app tracks: App Review rejects a prompt for tracking the app does not do"),
                format!("take {TRACKING} out; an app that does track says so in {DATA_INVENTORY}'s `tracking` and {MANIFEST}'s `NSPrivacyTracking` (`agent-xcode help privacy`)"),
            )
        })
        .collect()
}
