//! What `agent-xcode store` decides: the listing an app's `store/` holds,
//! each edition in each language; how it differs from what App Store
//! Connect holds, and the requests that make App Store Connect hold it; the
//! screenshots each platform shows, the sizes App Store Connect takes and
//! whether a PNG is one; App Review's details (`review`), the storefronts an
//! edition is offered in (`storefronts`), and whether each material App
//! Review needs is held (`ready`); and the requests that read a version's
//! state, submit it for review and release it. Pure: the effect crate reads
//! the files, sends what this writes and hands back what it was answered.

use agent_xcode_core::{Change, Fault, Refusal};
use serde_json::Value;

use crate::{
    connect::{data, linked, object, parsed, refused},
    fault,
    release::{Platform, bundle_id},
};

pub mod ready;
pub mod review;
pub mod storefronts;

/// The app's listing, inside its repository: a directory per edition, each
/// holding a `<locale>.toml` per language.
pub const DIR: &str = "store";

/// An edition's own settings, beside its languages: its `bundle_id` and its
/// storefronts.
pub const EDITION_FILE: &str = "edition.toml";

/// The scenes the screenshots show, in the order the store shows them:
/// `store/screenshots.toml`.
pub const SCENES_FILE: &str = "screenshots.toml";

/// Where `store shots` writes the screenshots `store push` uploads:
/// `<locale>/<display>/<nn>-<scene>.png` under it, inside `.build/`, which
/// every app's `.gitignore` leaves out.
pub const SHOTS_DIR: &str = ".build/store/shots";

/// Where the app's screenshot test writes what it took, before `store
/// shots` checks it: `<display>/<locale>/<scene>.png` under it.
pub const RAW_DIR: &str = ".build/store/raw";

/// What `store` reads of the app: its name (its project's), its platforms
/// as App Store Connect names them, the bundle identifier of its
/// `project.yml`, an edition's unless its `edition.toml` gives another, and
/// the scheme of its screenshot test: `<Name>Screenshots`, or, for an app
/// with editions, the first edition's taking `appstore`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
    pub name: String,
    pub platforms: Vec<&'static str>,
    pub bundle_id: Option<String>,
    pub screenshots: String,
}

/// The app at `dir`, from its `agent-xcode.toml` (`record`) and its
/// `project.yml` (`project`), none when missing.
pub fn app(dir: &str, record: Option<&str>, project: Option<&str>) -> Result<App, Fault> {
    let name = record.and_then(crate::recorded_name);
    let listed = record.map(|record| crate::recorded_list(record, "platforms"));
    let Some((name, listed)) = name.zip(listed) else {
        return Err(fault(
            Refusal::NotAnApp,
            format!("{dir} holds no agent-xcode.toml naming an app"),
            "run `store` in an app `agent-xcode new` made, or give `--dir` its repository",
        ));
    };
    let mut platforms = Vec::new();
    if listed.contains(&"ios") {
        platforms.push(Platform::Ios.connect());
    }
    if listed.contains(&"macos") {
        platforms.push(Platform::Macos.connect());
    }
    let whole = crate::recorded_with(record.unwrap_or_default()).contains(&"appstore");
    let shooting = crate::edition::recorded(record.unwrap_or_default())
        .into_iter()
        .find(|edition| whole || edition.with.contains(&"appstore"))
        .map(|edition| crate::edition::titled(&edition.name))
        .unwrap_or_default();
    Ok(App {
        name: String::from(name),
        platforms,
        bundle_id: project.and_then(bundle_id).map(String::from),
        screenshots: format!("{name}{shooting}Screenshots"),
    })
}

/// A field of a listing: as a `<locale>.toml` and a change name it, as App
/// Store Connect's API names the attribute, where App Store Connect keeps
/// it, and the most characters it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field {
    pub key: &'static str,
    attribute: &'static str,
    pub level: Level,
    limit: usize,
}

impl Field {
    pub const NAME: Field = Field::new("name", "name", Level::Info, 30);
    pub const SUBTITLE: Field = Field::new("subtitle", "subtitle", Level::Info, 30);
    pub const PRIVACY_POLICY_URL: Field =
        Field::new("privacy_policy_url", "privacyPolicyUrl", Level::Info, 255);
    pub const DESCRIPTION: Field = Field::new("description", "description", Level::Version, 4000);
    pub const KEYWORDS: Field = Field::new("keywords", "keywords", Level::Version, 100);
    pub const SUPPORT_URL: Field = Field::new("support_url", "supportUrl", Level::Version, 255);

    const fn new(key: &'static str, attribute: &'static str, level: Level, limit: usize) -> Field {
        Field {
            key,
            attribute,
            level,
            limit,
        }
    }
}

/// Every field, in the order a change names them.
pub const FIELDS: [Field; 6] = [
    Field::NAME,
    Field::SUBTITLE,
    Field::PRIVACY_POLICY_URL,
    Field::DESCRIPTION,
    Field::KEYWORDS,
    Field::SUPPORT_URL,
];

/// Where App Store Connect keeps a field's localizations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// The app's info: `appInfoLocalizations`.
    Info,
    /// A platform's version: `appStoreVersionLocalizations`.
    Version,
}

impl Level {
    /// The localizations' resource type.
    fn kind(self) -> &'static str {
        match self {
            Level::Info => "appInfoLocalizations",
            Level::Version => "appStoreVersionLocalizations",
        }
    }

    /// The relationship naming the localization's parent, and its type.
    fn parent(self) -> (&'static str, &'static str) {
        match self {
            Level::Info => ("appInfo", "appInfos"),
            Level::Version => ("appStoreVersion", "appStoreVersions"),
        }
    }

    /// The path listing the localizations of `parent`.
    pub fn listed(self, parent: &str) -> String {
        format!("/v1/{}/{parent}/{}", self.parent().1, self.kind())
    }
}

/// One language of an edition: its locale, as App Store Connect names it
/// (`en-US`, `zh-Hans`), and each field its file gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listing {
    pub locale: String,
    pub values: Vec<(Field, String)>,
}

/// An edition: its directory's name, its bundle identifier when its
/// `edition.toml` gives one (else the app's), its storefronts when that
/// says them (else App Store Connect's, never read), its languages, sorted,
/// and App Review's details when its `review.toml` gives them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edition {
    pub name: String,
    pub bundle_id: Option<String>,
    pub storefronts: Option<storefronts::Storefronts>,
    pub listings: Vec<Listing>,
    pub review: Option<review::Review>,
}

impl Edition {
    /// The bundle identifier of this edition of `app`: its own, else the
    /// app's; refused when neither is named.
    pub fn bundle_id_in<'a>(&'a self, app: &'a App) -> Result<&'a str, Fault> {
        self.bundle_id
            .as_deref()
            .or(app.bundle_id.as_deref())
            .ok_or_else(|| {
                bad(format!(
                    "{DIR}/{}/{EDITION_FILE} names no bundle_id, and project.yml names no PRODUCT_BUNDLE_IDENTIFIER",
                    self.name
                ))
            })
    }
}

/// The edition `name`, from `files`, each file of its directory by name and
/// contents: every fault at once when it is malformed.
pub fn edition(name: &str, files: &[(String, String)]) -> Result<Edition, Vec<Fault>> {
    let mut faults = Vec::new();
    let mut bundle_id = None;
    let mut storefronts = None;
    let mut listings = Vec::new();
    let mut review = None;
    for (file, text) in files {
        let path = format!("{DIR}/{name}/{file}");
        let Some(stem) = file.strip_suffix(".toml") else {
            continue;
        };
        let table = match text.parse::<toml::Table>() {
            Ok(table) => table,
            Err(error) => {
                faults.push(bad(format!(
                    "{path} is no TOML: {}",
                    error.message().trim()
                )));
                continue;
            }
        };
        if file == review::FILE {
            match review::review(&path, &table) {
                Ok(read) => review = Some(read),
                Err(more) => faults.extend(more),
            }
            continue;
        }
        if file == EDITION_FILE {
            for (key, value) in &table {
                match (key.as_str(), value.as_str()) {
                    ("bundle_id", Some(id)) => bundle_id = Some(String::from(id)),
                    (storefronts::ONLY | storefronts::EXCEPT, _) => {}
                    _ => faults.push(bad(format!(
                        "{path} holds `{key}`: it takes only `bundle_id`, a string, and one of `{}` and `{}`, a list of territory ids",
                        storefronts::ONLY,
                        storefronts::EXCEPT
                    ))),
                }
            }
            match storefronts::Storefronts::read(&path, &table) {
                Ok(read) => storefronts = read,
                Err(fault) => faults.push(fault),
            }
            continue;
        }
        if stem.is_empty() || !stem.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
            faults.push(bad(format!(
                "{path} is named for no locale: name it as App Store Connect names the language, such as en-US.toml or zh-Hans.toml"
            )));
            continue;
        }
        let mut values = Vec::new();
        for (key, value) in &table {
            let field = FIELDS.iter().find(|field| field.key == key);
            match (field, value.as_str()) {
                (Some(field), Some(text)) if text.chars().count() > field.limit => {
                    faults.push(bad(format!(
                        "{path}'s `{key}` has {} characters: App Store Connect takes at most {}",
                        text.chars().count(),
                        field.limit
                    )));
                }
                (Some(field), Some(text)) => values.push((*field, String::from(text))),
                _ => faults.push(bad(format!(
                    "{path} holds `{key}`: a listing's fields are strings named {}",
                    keys()
                ))),
            }
        }
        values.sort_by_key(|(field, _)| FIELDS.iter().position(|f| f == field));
        listings.push(Listing {
            locale: String::from(stem),
            values,
        });
    }
    if listings.is_empty() && faults.is_empty() {
        faults.push(bad(format!(
            "{DIR}/{name} holds no <locale>.toml: give it one per language, its fields {}",
            keys()
        )));
    }
    listings.sort_by(|a, b| a.locale.cmp(&b.locale));
    if faults.is_empty() {
        Ok(Edition {
            name: String::from(name),
            bundle_id,
            storefronts,
            listings,
            review,
        })
    } else {
        Err(faults)
    }
}

/// The listing's keys, as a fault names them.
fn keys() -> String {
    let named: Vec<String> = FIELDS
        .iter()
        .map(|field| format!("`{}`", field.key))
        .collect();
    named.join(", ")
}

/// The scenes `screenshots.toml` names, in order: each a name of letters,
/// digits and `-`, at least one.
pub fn scenes(text: &str) -> Result<Vec<String>, Fault> {
    let path = format!("{DIR}/{SCENES_FILE}");
    let malformed = || {
        bad(format!(
            "{path} names no scenes: give it `scenes = [\"…\"]`, each a name of letters, digits and `-`, in the order the store shows them"
        ))
    };
    let table = text.parse::<toml::Table>().map_err(|_| malformed())?;
    let listed = table
        .get("scenes")
        .and_then(toml::Value::as_array)
        .ok_or_else(malformed)?;
    let mut scenes = Vec::new();
    for scene in listed {
        match scene.as_str() {
            Some(name)
                if !name.is_empty()
                    && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') =>
            {
                scenes.push(String::from(name));
            }
            _ => return Err(malformed()),
        }
    }
    if scenes.is_empty() {
        return Err(malformed());
    }
    Ok(scenes)
}

/// The refusal that the app's `store/` is malformed.
fn bad(message: String) -> Fault {
    fault(
        Refusal::BadStore,
        message,
        "fix the file it names (`agent-xcode store --help` says what `store/` holds), then run the command again",
    )
}

/// A localization App Store Connect holds: its id, its locale, and each
/// field of its level, none where unset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    pub id: String,
    pub locale: String,
    pub values: Vec<(Field, Option<String>)>,
}

/// The localizations of `level` `answer` lists.
pub fn held(level: Level, answer: &str) -> Result<Vec<Held>, Fault> {
    let during = format!("reading the {}", level.kind());
    let listed = list(answer, &during)?;
    let mut localizations = Vec::new();
    for each in &listed {
        let mut values = Vec::new();
        for field in FIELDS {
            if field.level == level {
                values.push((field, text(each, field.attribute)));
            }
        }
        localizations.push(Held {
            id: id(each),
            locale: text(each, "locale").unwrap_or_default(),
            values,
        });
    }
    Ok(localizations)
}

/// What one localization needs written: its locale, its id when App Store
/// Connect holds it (else it is created), and each field that differs,
/// what was held there and what the listing says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Write {
    pub locale: String,
    pub id: Option<String>,
    pub fields: Vec<(Field, Option<String>, String)>,
}

/// What each of `listings` needs written at `level`, given what App Store
/// Connect holds: only those with a field that differs. A field the listing
/// does not give is App Store Connect's, never changed.
pub fn writes(level: Level, listings: &[Listing], held: &[Held]) -> Vec<Write> {
    let mut writes = Vec::new();
    for listing in listings {
        let there = held.iter().find(|h| h.locale == listing.locale);
        let fields: Vec<(Field, Option<String>, String)> = listing
            .values
            .iter()
            .filter_map(|(field, now)| {
                if field.level != level {
                    return None;
                }
                let was = there.and_then(|h| {
                    h.values
                        .iter()
                        .find(|(f, _)| f == field)
                        .and_then(|(_, v)| v.clone())
                });
                (was.as_deref() != Some(now.as_str())).then(|| (*field, was, now.clone()))
            })
            .collect();
        if !fields.is_empty() {
            writes.push(Write {
                locale: listing.locale.clone(),
                id: there.map(|h| h.id.clone()),
                fields,
            });
        }
    }
    writes
}

/// Each change `writes` make to `edition` on `platform` (none for the app's
/// info).
pub fn changes(edition: &str, platform: Option<&str>, writes: &[Write]) -> Vec<Change> {
    writes
        .iter()
        .flat_map(|write| {
            write.fields.iter().map(|(field, was, now)| Change {
                edition: String::from(edition),
                platform: platform.map(String::from),
                locale: Some(write.locale.clone()),
                field: String::from(field.key),
                was: was.clone(),
                now: now.clone(),
            })
        })
        .collect()
}

/// The request that makes `write` so, under `parent` at `level`: its
/// method, path and body.
pub fn request(level: Level, parent: &str, write: &Write) -> (&'static str, String, String) {
    let mut attributes = serde_json::Map::new();
    for (field, _, now) in &write.fields {
        attributes.insert(String::from(field.attribute), Value::from(now.as_str()));
    }
    match &write.id {
        Some(id) => (
            "PATCH",
            format!("/v1/{}/{id}", level.kind()),
            data(level.kind(), Some(id), Value::Object(attributes), None),
        ),
        None => {
            attributes.insert(String::from("locale"), Value::from(write.locale.as_str()));
            let (link, kind) = level.parent();
            (
                "POST",
                format!("/v1/{}", level.kind()),
                data(
                    level.kind(),
                    None,
                    Value::Object(attributes),
                    Some(object([(link, linked(kind, parent))])),
                ),
            )
        }
    }
}

/// Nothing, or App Store Connect's refusal, from the answer to a change:
/// an empty answer (a deletion's) is no refusal.
pub fn accepted(answer: &str, during: &str) -> Result<(), Fault> {
    if answer.trim().is_empty() {
        return Ok(());
    }
    let value = parsed(Refusal::StoreFailed, answer, during)?;
    if value["errors"].is_null() {
        Ok(())
    } else {
        Err(refused(Refusal::StoreFailed, during, &value))
    }
}

/// The path listing the app's infos.
pub fn infos(app: &str) -> String {
    format!("/v1/apps/{app}/appInfos")
}

/// The states in which App Store Connect takes a change of a version's or
/// an info's listing.
pub const EDITABLE: [&str; 6] = [
    "PREPARE_FOR_SUBMISSION",
    "READY_FOR_REVIEW",
    "DEVELOPER_REJECTED",
    "REJECTED",
    "METADATA_REJECTED",
    "INVALID_BINARY",
];

/// The id of the info `answer` lists that App Store Connect takes changes
/// of, none when every one is live or in review.
pub fn editable_info(answer: &str) -> Result<Option<String>, Fault> {
    info(answer, false)
}

/// The id of the info `answer` lists that App Review reads: the one App
/// Store Connect takes changes of, else the first.
pub fn reviewed_info(answer: &str) -> Result<Option<String>, Fault> {
    info(answer, true)
}

/// The id of the info `answer` lists that App Store Connect takes changes
/// of, else, when `or_first`, the first.
fn info(answer: &str, or_first: bool) -> Result<Option<String>, Fault> {
    let listed = list(answer, "reading the app's infos")?;
    let editable = listed.iter().find(|info| {
        let state = text(info, "state").or_else(|| text(info, "appStoreState"));
        state.is_some_and(|state| EDITABLE.contains(&state.as_str()))
    });
    let first = listed.first().filter(|_| or_first);
    Ok(editable.or(first).map(id))
}

/// A version App Store Connect holds: its id, its version string and its
/// state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldVersion {
    pub id: String,
    pub version: String,
    pub state: String,
}

/// The path listing the app's versions on `platform` (`IOS`, `MAC_OS`).
pub fn versions(app: &str, platform: &str) -> String {
    format!("/v1/apps/{app}/appStoreVersions?filter[platform]={platform}&limit=200")
}

/// The versions `answer` lists, the newest first: by version string,
/// compared number by number.
pub fn held_versions(answer: &str) -> Result<Vec<HeldVersion>, Fault> {
    let listed = list(answer, "reading the app's versions")?;
    let mut versions: Vec<HeldVersion> = listed
        .iter()
        .map(|each| HeldVersion {
            id: id(each),
            version: text(each, "versionString").unwrap_or_default(),
            state: text(each, "appVersionState")
                .or_else(|| text(each, "appStoreState"))
                .unwrap_or_default(),
        })
        .collect();
    versions.sort_by_key(|v| std::cmp::Reverse(numbers(&v.version)));
    Ok(versions)
}

/// `version`'s numbers, for ordering.
fn numbers(version: &str) -> Vec<u64> {
    version
        .split('.')
        .map(|part| part.parse().unwrap_or(0))
        .collect()
}

/// The version of `versions` App Store Connect takes changes of.
pub fn editable(versions: &[HeldVersion]) -> Option<&HeldVersion> {
    versions
        .iter()
        .find(|version| EDITABLE.contains(&version.state.as_str()))
}

/// The version of `versions` that passed review and waits for its
/// developer to release it.
pub fn releasable(versions: &[HeldVersion]) -> Option<&HeldVersion> {
    versions
        .iter()
        .find(|version| version.state == "PENDING_DEVELOPER_RELEASE")
}

/// A display App Store Connect files screenshots under: the largest of
/// each platform, which it scales down for the smaller ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Display {
    /// The 6.9" iPhone.
    Iphone,
    /// The 13" iPad.
    Ipad,
    /// The Mac.
    Desktop,
}

impl Display {
    /// As App Store Connect's API names it.
    pub fn connect(self) -> &'static str {
        match self {
            Display::Iphone => "APP_IPHONE_67",
            Display::Ipad => "APP_IPAD_PRO_3GEN_129",
            Display::Desktop => "APP_DESKTOP",
        }
    }

    /// The sizes in pixels, width by height, App Store Connect takes.
    pub fn sizes(self) -> &'static [(u32, u32)] {
        match self {
            Display::Iphone => &[(1320, 2868), (2868, 1320), (1290, 2796), (2796, 1290)],
            Display::Ipad => &[(2064, 2752), (2752, 2064), (2048, 2732), (2732, 2048)],
            Display::Desktop => &[(2880, 1800), (2560, 1600), (1440, 900), (1280, 800)],
        }
    }

    /// The simulator's device type a screenshot of it is taken on: the
    /// first `xcrun simctl list devicetypes` lists whose name has this.
    pub fn device(self) -> Option<&'static str> {
        match self {
            Display::Iphone => Some("Pro Max"),
            Display::Ipad => Some("iPad Pro 13-inch"),
            Display::Desktop => None,
        }
    }
}

/// The displays a platform's screenshots are filed under, as App Store
/// Connect names the platform.
pub fn displays(platform: &str) -> &'static [Display] {
    match platform {
        "IOS" => &[Display::Iphone, Display::Ipad],
        "MAC_OS" => &[Display::Desktop],
        _ => &[],
    }
}

/// What a PNG's header says: its size, and whether its pixels carry alpha.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Png {
    pub width: u32,
    pub height: u32,
    pub alpha: bool,
}

/// The header of `bytes`, none when they are no PNG.
pub fn png(bytes: &[u8]) -> Option<Png> {
    const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    if bytes.get(..8)? != SIGNATURE || bytes.get(12..16)? != b"IHDR" {
        return None;
    }
    let word = |at: usize| -> Option<u32> {
        let four: [u8; 4] = bytes.get(at..at.checked_add(4)?)?.try_into().ok()?;
        Some(u32::from_be_bytes(four))
    };
    let color = *bytes.get(25)?;
    let transparent = bytes.windows(4).any(|chunk| chunk == b"tRNS");
    Some(Png {
        width: word(16)?,
        height: word(20)?,
        alpha: color == 4 || color == 6 || transparent,
    })
}

/// Where `store shots` writes the `index`th (from 0) scene, `scene`, of
/// `locale` on `display`.
pub fn shot(locale: &str, display: Display, index: usize, scene: &str) -> String {
    format!(
        "{SHOTS_DIR}/{locale}/{}/{:02}-{scene}.png",
        display.connect(),
        index.saturating_add(1)
    )
}

/// Where the app's screenshot test writes `scene` of `locale` on
/// `display`.
pub fn raw(locale: &str, display: Display, scene: &str) -> String {
    format!("{RAW_DIR}/{}/{locale}/{scene}.png", display.connect())
}

/// `xcodebuild`'s arguments that run `app`'s screenshot test on the
/// simulator `udid`; `-skipPackagePluginValidation`, as `release` passes
/// it, so a package's plugin (`--with api`'s generator) runs unattended.
pub fn test_args(app: &App, udid: &str) -> Vec<String> {
    [
        "test",
        "-quiet",
        "-project",
        &format!("{}.xcodeproj", app.name),
        "-scheme",
        &app.screenshots,
        "-destination",
        &format!("id={udid}"),
        "-derivedDataPath",
        ".build/store/DerivedData",
        "-clonedSourcePackagesDirPath",
        ".build/store/packages",
        "-skipPackagePluginValidation",
    ]
    .into_iter()
    .map(String::from)
    .collect()
}

/// The path listing a version localization's screenshot sets.
pub fn sets(localization: &str) -> String {
    format!("/v1/appStoreVersionLocalizations/{localization}/appScreenshotSets")
}

/// The sets `answer` lists: each one's id and display.
pub fn held_sets(answer: &str) -> Result<Vec<(String, String)>, Fault> {
    let listed = list(answer, "reading the screenshot sets")?;
    Ok(listed
        .iter()
        .map(|set| {
            (
                id(set),
                text(set, "screenshotDisplayType").unwrap_or_default(),
            )
        })
        .collect())
}

/// The path listing a set's screenshots.
pub fn screenshots(set: &str) -> String {
    format!("/v1/appScreenshotSets/{set}/appScreenshots")
}

/// The screenshots `answer` lists, in order: each one's id and the MD5 it
/// was committed with.
pub fn held_screenshots(answer: &str) -> Result<Vec<(String, Option<String>)>, Fault> {
    let listed = list(answer, "reading the screenshots")?;
    Ok(listed
        .iter()
        .map(|shot| (id(shot), text(shot, "sourceFileChecksum")))
        .collect())
}

/// Whether the screenshots held are the files whose MD5s are `local`, in
/// their order.
pub fn same(held: &[(String, Option<String>)], local: &[String]) -> bool {
    held.len() == local.len()
        && held
            .iter()
            .zip(local)
            .all(|((_, sum), md5)| sum.as_deref() == Some(md5.as_str()))
}

/// The body that makes a set for `display` under the version localization
/// `localization`.
pub fn set_body(localization: &str, display: Display) -> String {
    let attributes = object([("screenshotDisplayType", Value::from(display.connect()))]);
    let relationships = object([(
        "appStoreVersionLocalization",
        linked("appStoreVersionLocalizations", localization),
    )]);
    data("appScreenshotSets", None, attributes, Some(relationships))
}

/// The body that reserves a screenshot, the file `name` of `size` bytes,
/// in `set`.
pub fn screenshot_body(set: &str, name: &str, size: u64) -> String {
    let attributes = object([
        ("fileName", Value::from(name)),
        ("fileSize", Value::from(size)),
    ]);
    let relationships = object([("appScreenshotSet", linked("appScreenshotSets", set))]);
    data("appScreenshots", None, attributes, Some(relationships))
}

/// The body that commits the screenshot `id`, every part sent, its MD5
/// `md5`.
pub fn committed_body(id: &str, md5: &str) -> String {
    let attributes = object([
        ("sourceFileChecksum", Value::from(md5)),
        ("uploaded", Value::from(true)),
    ]);
    data("appScreenshots", Some(id), attributes, None)
}

/// Nothing, or the refusal that App Store Connect failed the screenshot it
/// committed, from the answer to its commit.
pub fn delivered(answer: &str, name: &str) -> Result<(), Fault> {
    let during = format!("committing the screenshot {name}");
    let value = parsed(Refusal::StoreFailed, answer, &during)?;
    if !value["errors"].is_null() {
        return Err(refused(Refusal::StoreFailed, &during, &value));
    }
    let delivery = &value["data"]["attributes"]["assetDeliveryState"];
    if delivery["state"] == "FAILED" {
        let said = crate::connect::described(&delivery["errors"], &["code", "description"]);
        return Err(fault(
            Refusal::StoreFailed,
            format!("App Store Connect failed the screenshot {name}: {said}"),
            "run `store push` again: it replaces the set's screenshots while they differ from the files",
        ));
    }
    Ok(())
}

/// The body that starts a review submission of `app` on `platform`.
pub fn submission_body(app: &str, platform: &str) -> String {
    let attributes = object([("platform", Value::from(platform))]);
    let relationships = object([("app", linked("apps", app))]);
    data("reviewSubmissions", None, attributes, Some(relationships))
}

/// The body that adds the version `version` to the submission
/// `submission`.
pub fn item_body(submission: &str, version: &str) -> String {
    let relationships = object([
        ("reviewSubmission", linked("reviewSubmissions", submission)),
        ("appStoreVersion", linked("appStoreVersions", version)),
    ]);
    data(
        "reviewSubmissionItems",
        None,
        object([]),
        Some(relationships),
    )
}

/// The body that submits `submission` for review.
pub fn submitted_body(submission: &str) -> String {
    let attributes = object([("submitted", Value::from(true))]);
    data("reviewSubmissions", Some(submission), attributes, None)
}

/// The body that releases the version `version`, which passed review.
pub fn release_body(version: &str) -> String {
    let relationships = object([("appStoreVersion", linked("appStoreVersions", version))]);
    data(
        "appStoreVersionReleaseRequests",
        None,
        object([]),
        Some(relationships),
    )
}

/// The resources `answer` lists, else App Store Connect's refusal.
fn list(answer: &str, during: &str) -> Result<Vec<Value>, Fault> {
    let value = parsed(Refusal::StoreFailed, answer, during)?;
    match value["data"].as_array() {
        Some(listed) => Ok(listed.clone()),
        None => Err(refused(Refusal::StoreFailed, during, &value)),
    }
}

/// The one resource `answer` holds, none when App Store Connect holds
/// none (it answers 404, or no data), else its refusal.
fn single(answer: &str, during: &str) -> Result<Option<Value>, Fault> {
    let value = parsed(Refusal::StoreFailed, answer, during)?;
    let errors = &value["errors"];
    if errors.is_null() {
        return Ok(Some(value["data"].clone()).filter(Value::is_object));
    }
    let not_found = errors.as_array().is_some_and(|errors| {
        !errors.is_empty() && errors.iter().all(|error| error["status"] == "404")
    });
    if not_found {
        Ok(None)
    } else {
        Err(refused(Refusal::StoreFailed, during, &value))
    }
}

/// A resource's id.
fn id(resource: &Value) -> String {
    String::from(resource["id"].as_str().unwrap_or_default())
}

/// A resource's attribute `name`, none where unset or not a string.
fn text(resource: &Value, name: &str) -> Option<String> {
    resource["attributes"][name].as_str().map(String::from)
}

#[cfg(test)]
mod tests;
