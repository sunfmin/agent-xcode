//! `agent-xcode store`: reads the app's `store/`, and through App Store
//! Connect's API pushes its listing, its screenshots, App Review's details
//! and the storefronts each edition is offered in, reads each version's state and whether each material App
//! Review needs is held, and (only for the owner) submits a version for
//! review and releases it; `store shots` takes the screenshots with the app's own
//! screenshot test. What differs and what is sent is the skeleton's
//! `store`; this reads the files and makes the calls.

use std::{
    env, fs,
    path::{Path, PathBuf},
};

use agent_xcode_core::{
    Answer, Change, Fault, Finding, Refusal, Shot, Store, StoreAction, Version,
};
use agent_xcode_skeleton::{
    connect,
    store::{
        self, App, Display, Edition, HeldVersion, Level,
        ready::{self, Judged, Place},
        review::{self, Detail},
        storefronts::{self, Difference, Storefronts},
    },
};

use crate::{
    connect::{Client, md5},
    repository, simctl, simhangar,
};

/// Answers `agent-xcode store`.
pub fn store(asked: &Store) -> Answer {
    let outcome = repository(asked.dir.as_deref())
        .map_err(Err)
        .and_then(|dir| run(&dir, asked).map_err(Ok));
    match outcome {
        Ok(answer) | Err(Err(answer)) => answer,
        Err(Ok(faults)) => Answer::refused(faults),
    }
}

/// Answers `asked` of the app at `dir`, or every fault that refused it.
fn run(dir: &Path, asked: &Store) -> Result<Answer, Vec<Fault>> {
    let read = |name: &str| fs::read_to_string(dir.join(name)).ok();
    let app = store::app(
        &dir.display().to_string(),
        read("agent-xcode.toml").as_deref(),
        read("project.yml").as_deref(),
    )
    .map_err(|fault| vec![fault])?;
    let editions = editions(dir, asked.edition.as_deref())?;
    let one = |result: Result<Answer, Fault>| result.map_err(|fault| vec![fault]);
    match asked.action {
        StoreAction::Push { dry_run } => {
            let shots = local_shots(dir, &app, &editions)?;
            one(push(&app, &editions, &shots, dry_run))
        }
        StoreAction::Shots => shots(dir, &app, &editions),
        StoreAction::Status => one(status(&app, &editions)),
        StoreAction::Submit { owner } => {
            one(owned(owner, "submit").and_then(|()| submit(&app, &editions)))
        }
        StoreAction::Publish { owner } => {
            one(owned(owner, "publish").and_then(|()| publish(&app, &editions)))
        }
    }
}

/// Each edition of `dir`'s `store/`, or only `only`: every fault at once.
fn editions(dir: &Path, only: Option<&str>) -> Result<Vec<Edition>, Vec<Fault>> {
    let root = dir.join(store::DIR);
    let mut names: Vec<String> = fs::read_dir(&root)
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| entry.path().is_dir())
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    if let Some(only) = only {
        if !names.iter().any(|name| name == only) {
            return Err(vec![bad_store(format!(
                "{} has no edition `{only}`: its editions are {}",
                root.display(),
                if names.is_empty() {
                    String::from("none")
                } else {
                    names.join(", ")
                }
            ))]);
        }
        names.retain(|name| name == only);
    }
    if names.is_empty() {
        return Err(vec![bad_store(format!(
            "{} holds no edition: give it a directory per edition, such as store/main/, holding a <locale>.toml per language",
            root.display()
        ))]);
    }
    let mut editions = Vec::new();
    let mut faults = Vec::new();
    for name in names {
        let mut files: Vec<(String, String)> = fs::read_dir(root.join(&name))
            .map(|entries| {
                entries
                    .flatten()
                    .filter_map(|entry| {
                        let file = entry.file_name().to_string_lossy().into_owned();
                        let text = fs::read_to_string(entry.path()).ok()?;
                        file.ends_with(".toml").then_some((file, text))
                    })
                    .collect()
            })
            .unwrap_or_default();
        files.sort();
        match store::edition(&name, &files) {
            Ok(edition) => editions.push(edition),
            Err(more) => faults.extend(more),
        }
    }
    if faults.is_empty() {
        Ok(editions)
    } else {
        Err(faults)
    }
}

/// The refusal that `store/` is malformed.
fn bad_store(message: String) -> Fault {
    Fault {
        code: Refusal::BadStore,
        message,
        fix: String::from(
            "give the app a `store/` as `agent-xcode store --help` says, then run the command again",
        ),
    }
}

/// A screenshot `store push` would upload: where it is, its name and its
/// MD5.
struct Local {
    path: PathBuf,
    name: String,
    md5: String,
}

/// The screenshots of a locale on a display `store push` would upload, in
/// order.
struct Taken {
    locale: String,
    display: Display,
    files: Vec<Local>,
}

/// The screenshots `store shots` left for each locale of `editions` on
/// each display of `app`'s platforms, by locale and display, in order: each
/// checked to be a PNG of a size its display takes, without alpha.
fn local_shots(dir: &Path, app: &App, editions: &[Edition]) -> Result<Vec<Taken>, Vec<Fault>> {
    let mut found = Vec::new();
    let mut faults = Vec::new();
    for locale in locales(editions) {
        for display in app
            .platforms
            .iter()
            .flat_map(|platform| store::displays(platform))
        {
            let folder = dir
                .join(store::SHOTS_DIR)
                .join(&locale)
                .join(display.connect());
            let Ok(entries) = fs::read_dir(&folder) else {
                continue;
            };
            let mut paths: Vec<PathBuf> = entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| path.extension().is_some_and(|e| e == "png"))
                .collect();
            paths.sort();
            let mut shots = Vec::new();
            for path in paths {
                if let Err(fault) = checked(&path, *display) {
                    faults.push(fault);
                    continue;
                }
                match md5(&path, Refusal::BadScreenshot) {
                    Ok(md5) => shots.push(Local {
                        name: path
                            .file_name()
                            .map(|name| name.to_string_lossy().into_owned())
                            .unwrap_or_default(),
                        path,
                        md5,
                    }),
                    Err(fault) => faults.push(fault),
                }
            }
            found.push(Taken {
                locale: locale.clone(),
                display: *display,
                files: shots,
            });
        }
    }
    if faults.is_empty() {
        Ok(found)
    } else {
        Err(faults)
    }
}

/// Every locale of `editions`, sorted, each once.
fn locales(editions: &[Edition]) -> Vec<String> {
    let mut locales: Vec<String> = editions
        .iter()
        .flat_map(|edition| edition.listings.iter().map(|l| l.locale.clone()))
        .collect();
    locales.sort();
    locales.dedup();
    locales
}

/// Nothing, or the refusal that `path` is no PNG `display` takes.
fn checked(path: &Path, display: Display) -> Result<(), Fault> {
    let bad = |what: String| Fault {
        code: Refusal::BadScreenshot,
        message: format!("{} {what}", path.display()),
        fix: String::from(
            "run `agent-xcode store shots` again, which takes each on the device of its display and removes its alpha",
        ),
    };
    let bytes = fs::read(path).map_err(|error| bad(format!("could not be read: {error}")))?;
    let Some(png) = store::png(&bytes) else {
        return Err(bad(String::from("is no PNG")));
    };
    if !display.sizes().contains(&(png.width, png.height)) {
        let sizes: Vec<String> = display
            .sizes()
            .iter()
            .map(|(w, h)| format!("{w}x{h}"))
            .collect();
        return Err(bad(format!(
            "is {}x{}: App Store Connect takes {} for {}",
            png.width,
            png.height,
            sizes.join(", "),
            display.connect()
        )));
    }
    if png.alpha {
        return Err(bad(String::from(
            "has alpha, which App Store Connect refuses",
        )));
    }
    Ok(())
}

/// The App Store Connect id of `edition`'s app, looked up by its bundle
/// identifier.
fn app_id(client: &Client, app: &App, edition: &Edition) -> Result<String, Fault> {
    let bundle_id = edition.bundle_id_in(app)?;
    let answer = client.call("GET", &connect::app_lookup(bundle_id), None)?;
    connect::app_id(Refusal::StoreFailed, &answer, bundle_id)
}

/// Answers `store push`: what differs, made so unless `dry_run`.
fn push(app: &App, editions: &[Edition], shots: &[Taken], dry_run: bool) -> Result<Answer, Fault> {
    let client = Client::from_env(Refusal::StoreFailed, "agent-xcode store push --dry-run")?;
    let wanted = editions
        .iter()
        .map(|edition| {
            edition
                .review
                .as_ref()
                .map(|r| review::wanted(r, |name| env::var(name).ok()))
                .transpose()
        })
        .collect::<Result<Vec<_>, Fault>>()?;
    let mut changes = Vec::new();
    let mut findings = Vec::new();
    if shots.is_empty() {
        findings.push(Finding {
            finding: format!(
                "there are no screenshots under {}, so none was compared",
                store::SHOTS_DIR
            ),
            fix: String::from("run `agent-xcode store shots` first"),
        });
    }
    for (edition, wanted) in editions.iter().zip(&wanted) {
        let app_id = app_id(&client, app, edition)?;
        if let Some(wanted) = &edition.storefronts {
            let difference = push_storefronts(&client, edition, wanted, &app_id, dry_run)?;
            changes.extend(difference.change);
            findings.extend(difference.later);
        }
        let info = store::editable_info(&client.call("GET", &store::infos(&app_id), None)?)?;
        let gives = |level: Level| {
            edition
                .listings
                .iter()
                .any(|listing| listing.values.iter().any(|(field, _)| field.level == level))
        };
        match info {
            Some(info) => {
                changes.extend(level(&client, edition, None, Level::Info, &info, dry_run)?);
            }
            None if gives(Level::Info) => findings.push(Finding {
                finding: format!(
                    "App Store Connect takes no change of {}'s name, subtitle or privacy policy URL while every app info is live or in review",
                    edition.name
                ),
                fix: String::from("prepare a new version in App Store Connect (`agent-xcode store status` shows each), then run `store push` again"),
            }),
            None => {}
        }
        for platform in &app.platforms {
            let versions = held_versions(&client, &app_id, platform)?;
            let Some(version) = store::editable(&versions) else {
                findings.push(Finding {
                    finding: format!(
                        "{} has no version on {platform} App Store Connect takes changes of, so its description, keywords, support URL, screenshots and review details were not compared",
                        edition.name
                    ),
                    fix: String::from("a person makes the version in App Store Connect (+ Version), then run `store push` again"),
                });
                continue;
            };
            changes.extend(level(
                &client,
                edition,
                Some(platform),
                Level::Version,
                &version.id,
                dry_run,
            )?);
            if let Some(wanted) = wanted {
                changes.extend(details(
                    &client,
                    edition,
                    platform,
                    &version.id,
                    wanted,
                    dry_run,
                )?);
            }
            let held = store::held(
                Level::Version,
                &client.call("GET", &Level::Version.listed(&version.id), None)?,
            )?;
            for taken in shots {
                if !edition.listings.iter().any(|l| l.locale == taken.locale)
                    || !store::displays(platform).contains(&taken.display)
                {
                    continue;
                }
                let localization = held
                    .iter()
                    .find(|h| h.locale == taken.locale)
                    .map(|h| h.id.clone());
                if let Some(change) =
                    screenshots(&client, edition, platform, taken, localization, dry_run)?
                {
                    changes.push(change);
                }
            }
        }
    }
    Ok(Answer::Pushed {
        changes,
        pushed: !dry_run,
        findings,
    })
}

/// How App Store Connect's storefronts of `edition`, the app `app_id`,
/// differ from `wanted`, made to hold them unless `dry_run`.
fn push_storefronts(
    client: &Client,
    edition: &Edition,
    wanted: &Storefronts,
    app_id: &str,
    dry_run: bool,
) -> Result<Difference, Fault> {
    let difference = match storefronts_differ(client, edition, wanted, app_id)? {
        Some(difference) => difference,
        None => {
            let listed = pages(client, String::from(storefronts::TERRITORIES))?;
            storefronts::unset(&edition.name, wanted, app_id, &listed)?
        }
    };
    if !dry_run {
        let during = format!("setting {}'s storefronts", edition.name);
        for (method, path, body) in &difference.requests {
            store::accepted(&client.call(method, path, Some(body))?, &during)?;
        }
    }
    Ok(difference)
}

/// How the storefronts App Store Connect holds of `edition`, the app
/// `app_id`, differ from `wanted`, none when it holds none yet.
fn storefronts_differ(
    client: &Client,
    edition: &Edition,
    wanted: &Storefronts,
    app_id: &str,
) -> Result<Option<Difference>, Fault> {
    let answer = client.call("GET", &storefronts::path(app_id), None)?;
    let Some(held) = storefronts::held(&answer)? else {
        return Ok(None);
    };
    let listed = pages(client, held.storefronts.clone())?;
    storefronts::differs(&edition.name, wanted, &held, &listed).map(Some)
}

/// Each page of the storefronts listed at `path`.
fn pages(client: &Client, path: String) -> Result<Vec<String>, Fault> {
    let mut pages = Vec::new();
    let mut next = Some(path);
    while let Some(path) = next {
        let page = client.call("GET", &path, None)?;
        next = storefronts::next(&page)?;
        pages.push(page);
    }
    Ok(pages)
}

/// The changes of `edition`'s listing at `level` under `parent`, on
/// `platform` (none for the app's info), each made unless `dry_run`.
fn level(
    client: &Client,
    edition: &Edition,
    platform: Option<&str>,
    level: Level,
    parent: &str,
    dry_run: bool,
) -> Result<Vec<Change>, Fault> {
    let held = store::held(level, &client.call("GET", &level.listed(parent), None)?)?;
    let writes = store::writes(level, &edition.listings, &held);
    if !dry_run {
        for write in &writes {
            let (method, path, body) = store::request(level, parent, write);
            let during = format!("writing {}'s {} listing", edition.name, write.locale);
            store::accepted(&client.call(method, &path, Some(&body))?, &during)?;
        }
    }
    Ok(store::changes(&edition.name, platform, &writes))
}

/// The changes of `edition`'s review details on `platform`, the version
/// `version`'s, to `wanted`, made unless `dry_run`.
fn details(
    client: &Client,
    edition: &Edition,
    platform: &str,
    version: &str,
    wanted: &[(Detail, String)],
    dry_run: bool,
) -> Result<Vec<Change>, Fault> {
    let held = review::held(&client.call("GET", &review::path(version), None)?)?;
    let writes = review::writes(wanted, held.as_ref());
    if !dry_run && !writes.is_empty() {
        let (method, path, body) = review::request(version, held.as_ref(), &writes);
        let during = format!("writing {}'s review details on {platform}", edition.name);
        store::accepted(&client.call(method, &path, Some(&body))?, &during)?;
    }
    Ok(review::changes(&edition.name, platform, &writes))
}

/// The change of the screenshots `taken` under the version localization
/// `localization` (none when App Store Connect holds none yet), made unless
/// `dry_run`: none when App Store Connect holds them.
fn screenshots(
    client: &Client,
    edition: &Edition,
    platform: &str,
    taken: &Taken,
    localization: Option<String>,
    dry_run: bool,
) -> Result<Option<Change>, Fault> {
    let Taken {
        locale,
        display,
        files,
    } = taken;
    let display = *display;
    let mut set = None;
    let mut held = Vec::new();
    if let Some(localization) = &localization {
        let sets = store::held_sets(&client.call("GET", &store::sets(localization), None)?)?;
        set = sets
            .into_iter()
            .find(|(_, kind)| kind == display.connect())
            .map(|(id, _)| id);
        if let Some(set) = &set {
            held = store::held_screenshots(&client.call("GET", &store::screenshots(set), None)?)?;
        }
    }
    let local: Vec<String> = files.iter().map(|file| file.md5.clone()).collect();
    if store::same(&held, &local) {
        return Ok(None);
    }
    let change = Change {
        edition: edition.name.clone(),
        platform: Some(String::from(platform)),
        locale: Some(String::from(locale)),
        field: format!("screenshots {}", display.connect()),
        was: (!held.is_empty()).then(|| format!("{} screenshots", held.len())),
        now: format!("{} screenshots", files.len()),
    };
    if dry_run {
        return Ok(Some(change));
    }
    let Some(localization) = localization else {
        return Err(Fault {
            code: Refusal::StoreFailed,
            message: format!(
                "App Store Connect holds no {locale} listing of {} on {platform} to file screenshots under",
                edition.name
            ),
            fix: String::from(
                "give the edition's <locale>.toml a description, which creates the listing, then run `store push` again",
            ),
        });
    };
    let set = match set {
        Some(set) => set,
        None => connect::created(
            Refusal::StoreFailed,
            &client.call(
                "POST",
                "/v1/appScreenshotSets",
                Some(&store::set_body(&localization, display)),
            )?,
            "making a screenshot set",
        )?,
    };
    for (id, _) in &held {
        store::accepted(
            &client.call("DELETE", &format!("/v1/appScreenshots/{id}"), None)?,
            "deleting a screenshot",
        )?;
    }
    for file in files {
        let size = fs::metadata(&file.path)
            .map(|m| m.len())
            .unwrap_or_default();
        let reserved = client.call(
            "POST",
            "/v1/appScreenshots",
            Some(&store::screenshot_body(&set, &file.name, size)),
        )?;
        let (id, parts) = connect::parts(&reserved)?;
        for part in &parts {
            client.send(&file.path, part)?;
        }
        let committed = client.call(
            "PATCH",
            &format!("/v1/appScreenshots/{id}"),
            Some(&store::committed_body(&id, &file.md5)),
        )?;
        store::delivered(&committed, &file.name)?;
    }
    Ok(Some(change))
}

/// The versions of `app_id` on `platform`, the newest first.
fn held_versions(client: &Client, app_id: &str, platform: &str) -> Result<Vec<HeldVersion>, Fault> {
    store::held_versions(&client.call("GET", &store::versions(app_id, platform), None)?)
}

/// Answers `store status`: each edition's newest version on each
/// platform, and each material App Review needs, judged.
fn status(app: &App, editions: &[Edition]) -> Result<Answer, Fault> {
    let client = Client::from_env(Refusal::StoreFailed, "agent-xcode store status")?;
    let mut versions = Vec::new();
    let mut judged = Vec::new();
    for edition in editions {
        let app_id = app_id(&client, app, edition)?;
        judged.extend(info_materials(&client, edition, &app_id)?);
        if let Some(wanted) = &edition.storefronts {
            let difference = storefronts_differ(&client, edition, wanted, &app_id)?;
            let place = Place {
                edition: &edition.name,
                platform: None,
                locale: None,
            };
            judged.push(ready::storefronts(place, difference.as_ref()));
        }
        for platform in &app.platforms {
            let held = held_versions(&client, &app_id, platform)?;
            if let Some(newest) = held.first() {
                versions.push(version(edition, platform, newest));
            }
            judged.extend(version_materials(&client, edition, platform, &held)?);
        }
    }
    let (materials, findings) = ready::split(judged);
    Ok(Answer::Versions {
        versions,
        materials,
        findings,
    })
}

/// The materials of `edition`'s app info, `app_id`'s that App Review
/// reads: each info field of each language, and the age rating.
fn info_materials(client: &Client, edition: &Edition, app_id: &str) -> Result<Vec<Judged>, Fault> {
    let place = Place {
        edition: &edition.name,
        platform: None,
        locale: None,
    };
    let Some(info) = store::reviewed_info(&client.call("GET", &store::infos(app_id), None)?)?
    else {
        return Ok(vec![ready::age_rating(place, false)]);
    };
    let held = store::held(
        Level::Info,
        &client.call("GET", &Level::Info.listed(&info), None)?,
    )?;
    let mut judged = Vec::new();
    for listing in &edition.listings {
        let place = Place {
            locale: Some(&listing.locale),
            ..place
        };
        let there = held.iter().find(|h| h.locale == listing.locale);
        judged.extend(ready::listing(place, Level::Info, listing, there));
    }
    let declared = ready::declared(&client.call("GET", &ready::age_rating_path(&info), None)?)?;
    judged.push(ready::age_rating(place, declared));
    Ok(judged)
}

/// The materials of `edition` on `platform`, of the version of `versions`
/// App Store Connect takes changes of: each version field and the
/// screenshots of each display, in each language, and the review details;
/// only the version, not ready, when there is none.
fn version_materials(
    client: &Client,
    edition: &Edition,
    platform: &str,
    versions: &[HeldVersion],
) -> Result<Vec<Judged>, Fault> {
    let place = Place {
        edition: &edition.name,
        platform: Some(platform),
        locale: None,
    };
    let (judged_version, picked) = ready::version(place, versions);
    let mut judged = vec![judged_version];
    let Some(picked) = picked else {
        return Ok(judged);
    };
    let held = store::held(
        Level::Version,
        &client.call("GET", &Level::Version.listed(&picked.id), None)?,
    )?;
    for listing in &edition.listings {
        let place = Place {
            locale: Some(&listing.locale),
            ..place
        };
        let localization = held.iter().find(|h| h.locale == listing.locale);
        judged.extend(ready::listing(place, Level::Version, listing, localization));
        let sets = match localization {
            Some(localization) => {
                store::held_sets(&client.call("GET", &store::sets(&localization.id), None)?)?
            }
            None => Vec::new(),
        };
        for display in store::displays(platform) {
            let count = match sets.iter().find(|(_, kind)| kind == display.connect()) {
                Some((set, _)) => {
                    store::held_screenshots(&client.call("GET", &store::screenshots(set), None)?)?
                        .len()
                }
                None => 0,
            };
            judged.push(ready::screenshots(place, *display, count));
        }
    }
    let details = review::held(&client.call("GET", &review::path(&picked.id), None)?)?;
    judged.push(ready::details(
        place,
        edition.review.as_ref(),
        details.as_ref(),
    ));
    Ok(judged)
}

/// `held` of `edition` on `platform`, as an answer names it.
fn version(edition: &Edition, platform: &str, held: &HeldVersion) -> Version {
    Version {
        edition: edition.name.clone(),
        platform: String::from(platform),
        version: held.version.clone(),
        state: held.state.clone(),
    }
}

/// Nothing, or the refusal that `store <action>` is the owner's: run with
/// `--owner`, and not by a factorium worker.
fn owned(owner: bool, action: &str) -> Result<(), Fault> {
    let worker = env::var("FACTORIUM_WORKER").is_ok_and(|value| !value.is_empty());
    if owner && !worker {
        return Ok(());
    }
    Err(Fault {
        code: Refusal::NotTheOwner,
        message: if worker {
            format!(
                "`store {action}` runs under a factorium worker (FACTORIUM_WORKER is set): only the owner submits for review and releases"
            )
        } else {
            format!("`store {action}` was run without `--owner`")
        },
        fix: if worker {
            String::from(
                "leave it to the owner: say in your report which version waits, as `agent-xcode store status` answers it",
            )
        } else {
            format!("the owner runs `agent-xcode store {action} --owner`")
        },
    })
}

/// Answers `store submit`: each editable version submitted for review.
fn submit(app: &App, editions: &[Edition]) -> Result<Answer, Fault> {
    let client = Client::from_env(Refusal::StoreFailed, "agent-xcode store submit --owner")?;
    let submitted = each_version(
        &client,
        app,
        editions,
        store::editable,
        "ready to submit",
        |app_id, platform, held| {
            let submission = connect::created(
                Refusal::StoreFailed,
                &client.call(
                    "POST",
                    "/v1/reviewSubmissions",
                    Some(&store::submission_body(app_id, platform)),
                )?,
                "starting a review submission",
            )?;
            store::accepted(
                &client.call(
                    "POST",
                    "/v1/reviewSubmissionItems",
                    Some(&store::item_body(&submission, &held.id)),
                )?,
                "adding the version to the review submission",
            )?;
            store::accepted(
                &client.call(
                    "PATCH",
                    &format!("/v1/reviewSubmissions/{submission}"),
                    Some(&store::submitted_body(&submission)),
                )?,
                "submitting for review",
            )
        },
    )?;
    Ok(Answer::Submitted { submitted })
}

/// Answers `store publish`: each version that passed review released.
fn publish(app: &App, editions: &[Edition]) -> Result<Answer, Fault> {
    let client = Client::from_env(Refusal::StoreFailed, "agent-xcode store publish --owner")?;
    let published = each_version(
        &client,
        app,
        editions,
        store::releasable,
        "waiting for its release",
        |_, _, held| {
            store::accepted(
                &client.call(
                    "POST",
                    "/v1/appStoreVersionReleaseRequests",
                    Some(&store::release_body(&held.id)),
                )?,
                "releasing the version",
            )
        },
    )?;
    Ok(Answer::Published { published })
}

/// For each edition and platform, `act` on the version `pick` finds, then
/// that version as App Store Connect then holds it; refused when no
/// edition has one, which the fault calls `wanted`.
fn each_version(
    client: &Client,
    app: &App,
    editions: &[Edition],
    pick: fn(&[HeldVersion]) -> Option<&HeldVersion>,
    wanted: &str,
    act: impl Fn(&str, &str, &HeldVersion) -> Result<(), Fault>,
) -> Result<Vec<Version>, Fault> {
    let mut done = Vec::new();
    for edition in editions {
        let app_id = app_id(client, app, edition)?;
        for platform in &app.platforms {
            let held = held_versions(client, &app_id, platform)?;
            let Some(picked) = pick(&held) else {
                continue;
            };
            act(&app_id, platform, picked)?;
            let after = held_versions(client, &app_id, platform)?;
            if let Some(now) = after.iter().find(|v| v.id == picked.id) {
                done.push(version(edition, platform, now));
            }
        }
    }
    if done.is_empty() {
        return Err(Fault {
            code: Refusal::StoreFailed,
            message: format!("no version of {} is {wanted}", names(editions)),
            fix: String::from("run `agent-xcode store status` to see where each version is"),
        });
    }
    Ok(done)
}

/// The editions' names, as a message lists them.
fn names(editions: &[Edition]) -> String {
    let names: Vec<&str> = editions.iter().map(|e| e.name.as_str()).collect();
    names.join(", ")
}

/// Answers `store shots`: the app's screenshot test run on each display of
/// each platform, every locale and scene, each screenshot checked and its
/// alpha removed.
fn shots(dir: &Path, app: &App, editions: &[Edition]) -> Result<Answer, Vec<Fault>> {
    let one = |fault: Fault| vec![fault];
    let scenes_path = dir.join(store::DIR).join(store::SCENES_FILE);
    let scenes = fs::read_to_string(&scenes_path)
        .map_err(|_| {
            bad_store(format!(
                "{} is missing: give it `scenes = [\"…\"]`, the scenes the app's screenshot test takes",
                scenes_path.display()
            ))
        })
        .and_then(|text| store::scenes(&text))
        .map_err(one)?;
    let locales = locales(editions);
    let mut findings = Vec::new();
    crate::logged(
        dir,
        store::RAW_DIR,
        "xcodegen",
        &[String::from("generate")],
        &[],
        "generate",
    )
    .map_err(one)?;
    let mut shots = Vec::new();
    for platform in &app.platforms {
        if *platform != "IOS" {
            findings.push(Finding {
                finding: format!("no screenshots of {platform} were taken: `store shots` takes them on iOS simulators only"),
                fix: String::from("put the Mac's screenshots, 2880x1800 without alpha, under .build/store/shots/<locale>/APP_DESKTOP/ yourself; `store push` uploads them"),
            });
            continue;
        }
        for display in store::displays(platform) {
            take(dir, app, *display, &locales, &scenes).map_err(one)?;
            for locale in &locales {
                for (index, scene) in scenes.iter().enumerate() {
                    let raw = dir.join(store::raw(locale, *display, scene));
                    let png = store::shot(locale, *display, index, scene);
                    opaque(&raw, &dir.join(&png), *display).map_err(one)?;
                    shots.push(Shot {
                        locale: locale.clone(),
                        display: String::from(display.connect()),
                        scene: scene.clone(),
                        png,
                    });
                }
            }
        }
    }
    Ok(Answer::Shots { shots, findings })
}

/// Runs the app's screenshot test, its scheme `App::screenshots`, on a
/// simulator of `display` leased from simhangar's pool: each of `locales` and
/// `scenes` written under [`store::RAW_DIR`].
fn take(
    dir: &Path,
    app: &App,
    display: Display,
    locales: &[String],
    scenes: &[String],
) -> Result<(), Fault> {
    let no_device = |why: String| Fault {
        code: Refusal::NoSimulator,
        message: format!("no simulator for {}: {why}", display.connect()),
        fix: String::from(
            "install the newest iOS simulators in Xcode (Settings, Components), then run `store shots` again",
        ),
    };
    let named = display.device().unwrap_or_default();
    let device_type = simctl::device_type(named)
        .map_err(no_device)?
        .ok_or_else(|| {
            no_device(format!(
                "`xcrun simctl list devicetypes` lists none named like {named}"
            ))
        })?;
    let leased = simhangar::run(&[
        String::from("lease"),
        String::from("--device"),
        device_type,
        String::from("--holder"),
        std::process::id().to_string(),
    ])?;
    let udid = leased["udid"]
        .as_str()
        .map(String::from)
        .ok_or_else(|| no_device(format!("simhangar leased none: {leased}")))?;
    let raw = dir.join(store::RAW_DIR).join(display.connect());
    let _ = fs::remove_dir_all(&raw);
    let absolute = fs::create_dir_all(&raw)
        .and_then(|()| raw.canonicalize())
        .unwrap_or_else(|_| raw.clone());
    let args = store::test_args(app, &udid);
    let envs = [
        (
            String::from("TEST_RUNNER_AGENT_XCODE_SHOTS"),
            absolute.display().to_string(),
        ),
        (
            String::from("TEST_RUNNER_AGENT_XCODE_LOCALES"),
            locales.join(","),
        ),
        (
            String::from("TEST_RUNNER_AGENT_XCODE_SCENES"),
            scenes.join(","),
        ),
    ];
    let ran = crate::logged(
        dir,
        store::RAW_DIR,
        "xcodebuild",
        &args,
        &envs,
        &format!("test-{}", display.connect()),
    );
    // Few gates lease a display's device type: it is shut down now, before
    // the next display's is booted, and kept for the next `store shots`.
    let _ = simhangar::run(&[
        String::from("release"),
        udid,
        String::from("--idle"),
        String::from("0"),
    ]);
    ran
}

/// The screenshot at `raw` checked for `display` and written to `png`
/// without alpha: each pixel laid over white.
fn opaque(raw: &Path, png: &Path, display: Display) -> Result<(), Fault> {
    let bad = |what: String| Fault {
        code: Refusal::BadScreenshot,
        message: format!("{} {what}", raw.display()),
        fix: String::from(
            "the app's screenshot test writes <AGENT_XCODE_SHOTS>/<locale>/<scene>.png for each locale and scene it is given (`agent-xcode store --help`); fix it, then run `store shots` again",
        ),
    };
    let bytes = fs::read(raw).map_err(|_| {
        bad(String::from(
            "is missing: the screenshot test did not write it",
        ))
    })?;
    let flat = flatten(&bytes).ok_or_else(|| bad(String::from("is no PNG this can read")))?;
    if let Some(parent) = png.parent() {
        let _ = fs::create_dir_all(parent);
    }
    fs::write(png, flat).map_err(|error| {
        bad(format!(
            "could not be written to {}: {error}",
            png.display()
        ))
    })?;
    checked(png, display)
}

/// The PNG `bytes` as 8-bit RGB, each pixel laid over white: none when
/// they are no PNG.
fn flatten(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut pixels = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut pixels).ok()?;
    let pixels = pixels.get(..frame.buffer_size())?;
    let over_white = |value: u8, alpha: u8| -> u8 {
        let (value, alpha) = (u32::from(value), u32::from(alpha));
        u8::try_from((value * alpha + 255 * (255 - alpha)) / 255).unwrap_or(u8::MAX)
    };
    let rgb: Vec<u8> = match frame.color_type {
        png::ColorType::Rgb => pixels.to_vec(),
        png::ColorType::Rgba => pixels
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|[r, g, b, a]| [over_white(*r, *a), over_white(*g, *a), over_white(*b, *a)])
            .collect(),
        png::ColorType::Grayscale => pixels.iter().flat_map(|g| [*g, *g, *g]).collect(),
        png::ColorType::GrayscaleAlpha => pixels
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|[gray, a]| {
                let g = over_white(*gray, *a);
                [g, g, g]
            })
            .collect(),
        png::ColorType::Indexed => return None,
    };
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, frame.width, frame.height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(&rgb).ok()?;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A PNG of `width` by `height`, `color` its type, `pixels` its bytes.
    fn encoded(width: u32, height: u32, color: png::ColorType, pixels: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(color);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(pixels)
            .unwrap();
        out
    }

    #[test]
    fn flattening_lays_each_pixel_over_white_and_drops_alpha() {
        let rgba = encoded(2, 1, png::ColorType::Rgba, &[10, 20, 30, 255, 0, 0, 0, 0]);
        assert!(store::png(&rgba).unwrap().alpha);
        let gray = encoded(2, 1, png::ColorType::Grayscale, &[10, 200]);
        let gray_alpha = encoded(2, 1, png::ColorType::GrayscaleAlpha, &[10, 255, 0, 0]);
        for (image, flattened) in [
            (rgba, [10, 20, 30, 255, 255, 255]),
            (gray, [10, 10, 10, 200, 200, 200]),
            (gray_alpha, [10, 10, 10, 255, 255, 255]),
        ] {
            let flat = flatten(&image).unwrap();
            let header = store::png(&flat).unwrap();
            assert_eq!((header.width, header.height, header.alpha), (2, 1, false));
            let mut reader = png::Decoder::new(std::io::Cursor::new(flat))
                .read_info()
                .unwrap();
            let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
            reader.next_frame(&mut pixels).unwrap();
            assert_eq!(pixels, flattened);
        }
        assert_eq!(flatten(b"no png"), None);
    }

    #[test]
    fn a_screenshot_is_written_without_alpha_or_refused_naming_why() {
        let root =
            std::env::temp_dir().join(format!("agent-xcode-service-opaque-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let raw = root.join("raw.png");
        let png = root.join("en-US/home.png");
        fs::write(
            &raw,
            encoded(1280, 800, png::ColorType::Rgba, &vec![0; 1280 * 800 * 4]),
        )
        .unwrap();
        let laid = opaque(&raw, &png, Display::Desktop);
        let header = fs::read(&png).ok().and_then(|bytes| store::png(&bytes));
        fs::write(root.join("file"), "mine\n").unwrap();
        let unwritable = opaque(&raw, &root.join("file/home.png"), Display::Desktop);
        fs::write(&raw, "no png").unwrap();
        let unreadable = opaque(&raw, &png, Display::Desktop);
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(laid, Ok(()));
        let header = header.unwrap();
        assert_eq!(
            (header.width, header.height, header.alpha),
            (1280, 800, false)
        );
        let message = |fault: Result<(), Fault>| fault.unwrap_err().message;
        assert!(
            message(unwritable).contains(" could not be written to "),
            "unwritable"
        );
        assert!(message(unreadable).ends_with(" is no PNG this can read"));
    }

    #[test]
    fn shots_without_the_scenes_file_are_refused_naming_it() {
        let root =
            std::env::temp_dir().join(format!("agent-xcode-service-scenes-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("store/main")).unwrap();
        fs::write(
            root.join("agent-xcode.toml"),
            "name = \"Tally\"\nplatforms = [\"ios\"]\n",
        )
        .unwrap();
        fs::write(root.join("store/main/en-US.toml"), "name = \"Tally\"\n").unwrap();
        let answer = store(&Store {
            action: StoreAction::Shots,
            dir: Some(root.display().to_string()),
            edition: None,
        });
        fs::remove_dir_all(&root).unwrap();
        let Answer::Refused { faults, .. } = answer else {
            panic!("{answer:?}")
        };
        assert_eq!(faults.len(), 1, "{faults:?}");
        assert_eq!(faults[0].code, Refusal::BadStore);
        assert!(
            faults[0].message.starts_with(&format!(
                "{} is missing: give it `scenes = [",
                root.join("store/screenshots.toml").display()
            )),
            "{}",
            faults[0].message
        );
    }

    /// An app whose `store/` holds no directory, only a stray file, is
    /// refused once: saying what to give it, or, asked for one edition, that
    /// it has none.
    #[test]
    fn a_store_holding_no_edition_is_refused_saying_what_to_give_it() {
        let root = std::env::temp_dir().join(format!(
            "agent-xcode-service-no-edition-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("store")).unwrap();
        fs::write(
            root.join("agent-xcode.toml"),
            "name = \"Tally\"\nplatforms = [\"ios\"]\n",
        )
        .unwrap();
        fs::write(root.join("store/en-US.toml"), "name = \"Tally\"\n").unwrap();
        let ask = |edition: Option<&str>| {
            store(&Store {
                action: StoreAction::Status,
                dir: Some(root.display().to_string()),
                edition: edition.map(String::from),
            })
        };
        let answers = [
            (
                ask(None),
                "holds no edition: give it a directory per edition",
            ),
            (
                ask(Some("cn")),
                "has no edition `cn`: its editions are none",
            ),
        ];
        fs::remove_dir_all(&root).unwrap();
        for (answer, said) in answers {
            let Answer::Refused { faults, .. } = answer else {
                panic!("{answer:?}")
            };
            assert_eq!(faults.len(), 1, "{faults:?}");
            assert_eq!(faults[0].code, Refusal::BadStore);
            let message = format!("{} {said}", root.join("store").display());
            assert!(faults[0].message.starts_with(&message), "{faults:?}");
        }
    }

    /// `store push` uploads no screenshot with alpha, though its size is one
    /// its display takes: it is refused before App Store Connect is asked.
    #[test]
    fn a_push_refuses_a_screenshot_with_alpha() {
        let root =
            std::env::temp_dir().join(format!("agent-xcode-service-alpha-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let shots = root.join(store::SHOTS_DIR).join("en-US/APP_DESKTOP");
        fs::create_dir_all(&shots).unwrap();
        fs::create_dir_all(root.join("store/main")).unwrap();
        fs::write(
            root.join("agent-xcode.toml"),
            "name = \"Tally\"\nplatforms = [\"macos\"]\n",
        )
        .unwrap();
        fs::write(root.join("store/main/en-US.toml"), "name = \"Tally\"\n").unwrap();
        let shot = shots.join("01-home.png");
        // A PNG's start, all the check reads: 1280 by 800, 8-bit RGBA.
        let header = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\x05\0\0\0\x03\x20\x08\x06\0\0\0";
        fs::write(&shot, header).unwrap();
        let answer = store(&Store {
            action: StoreAction::Push { dry_run: true },
            dir: Some(root.display().to_string()),
            edition: None,
        });
        fs::remove_dir_all(&root).unwrap();
        let Answer::Refused { faults, .. } = answer else {
            panic!("{answer:?}")
        };
        assert_eq!(faults.len(), 1, "{faults:?}");
        assert_eq!(faults[0].code, Refusal::BadScreenshot);
        assert_eq!(
            faults[0].message,
            format!(
                "{} has alpha, which App Store Connect refuses",
                shot.display()
            )
        );
    }
}
