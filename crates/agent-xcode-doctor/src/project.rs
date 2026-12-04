//! An app's project, as the rules read it: from its `project.yml`, or, where
//! there is none beside it, from its `.xcodeproj` and the shared schemes in
//! it.

use yaml_rust2::Yaml;

use crate::{Repo, base, inside, join, numbered, parent, vendored, yaml};

/// One project of the repository.
pub(crate) struct Project {
    /// The file it was read from: its `project.yml`, or its `project.pbxproj`.
    pub(crate) file: String,
    /// Each local Swift package of the repository it depends on.
    pub(crate) packages: Vec<Package>,
    /// Each test target, with the line it is declared on.
    pub(crate) tests: Vec<(String, Option<usize>)>,
    /// Each target a scheme's test action names.
    pub(crate) schemed: Vec<String>,
    /// The platforms its targets build for, of iOS (`ios`) and macOS
    /// (`macos`).
    pub(crate) platforms: Vec<&'static str>,
    /// Each package it fetches by URL.
    pub(crate) remotes: Vec<Remote>,
    /// Each platform's deployment target its `project.yml` names in
    /// `options: deploymentTarget:`, as `(ios|macos, version)`.
    pub(crate) deployment: Vec<(&'static str, String)>,
}

/// A package fetched by URL, and where it is named.
#[derive(Clone)]
pub(crate) struct Remote {
    /// The name it is declared under: its key in `project.yml`, else the
    /// last part of its URL.
    pub(crate) name: String,
    pub(crate) url: String,
    /// The file that names it, and the line there.
    pub(crate) file: String,
    pub(crate) line: Option<usize>,
}

impl Remote {
    /// The package at `url`, named in `file` at `line`, under the name
    /// `name` or, given none, the last part of its URL.
    pub(crate) fn at(name: Option<&str>, url: &str, file: &str, line: Option<usize>) -> Remote {
        let last = url.trim_end_matches('/').trim_end_matches(".git");
        let name = name.unwrap_or_else(|| last.rsplit(['/', ':']).next().unwrap_or(last));
        Remote {
            name: String::from(name),
            url: String::from(url),
            file: String::from(file),
            line,
        }
    }
}

/// The platform a name of XcodeGen's or of an SDK is, of the two the rules
/// read.
fn platform(name: &str) -> Option<&'static str> {
    match name {
        "iOS" | "iphoneos" => Some("ios"),
        "macOS" | "macosx" => Some("macos"),
        _ => None,
    }
}

/// Adds `found` to `platforms` once.
fn add(platforms: &mut Vec<&'static str>, found: Option<&'static str>) {
    if let Some(found) = found
        && !platforms.contains(&found)
    {
        platforms.push(found);
    }
}

/// A local Swift package a project depends on.
pub(crate) struct Package {
    /// Its directory, from the repository's root.
    pub(crate) dir: String,
    /// The line of the project's file that names it.
    pub(crate) line: Option<usize>,
    /// Whether its directory holds a `Package.swift`.
    pub(crate) there: bool,
}

impl Package {
    /// The package at `relative` from the project's directory `dir`, named on
    /// the project file's `line`; none when that is outside the repository,
    /// a package it does not hold.
    fn at(repo: &Repo, dir: &str, relative: &str, line: Option<usize>) -> Option<Package> {
        let dir = join(dir, relative)?;
        let there = repo.has(&inside(&dir, "Package.swift"));
        Some(Package { dir, line, there })
    }
}

impl Project {
    /// How to put a test target in a scheme's test action, in this project.
    pub(crate) fn add_to_scheme(&self) -> &'static str {
        if base(&self.file) == "project.yml" {
            "list it under its app target's `scheme: testTargets:` in project.yml, or under a `schemes:` entry's `test: targets:`, and run the scheme in `./gate.sh`"
        } else {
            "add it to the test action of a shared scheme (Product > Scheme > Edit Scheme > Test, with Shared checked), commit the .xcscheme, and run the scheme in `./gate.sh`"
        }
    }
}

/// The product types of a test target, in a `project.yml` and a
/// `project.pbxproj`.
const TESTS: [&str; 2] = ["bundle.unit-test", "bundle.ui-testing"];

/// Each project of the repository: each `project.yml`, and each
/// `.xcodeproj` with no `project.yml` beside it.
pub(crate) fn projects(repo: &Repo) -> Vec<Project> {
    let mut found = Vec::new();
    for file in repo.files {
        let path = file.path.as_str();
        if vendored(path) {
            continue;
        }
        if base(path) == "project.yml" {
            found.push(generated(repo, path));
        } else if base(path) == "project.pbxproj" {
            let xcodeproj = parent(path);
            if xcodeproj.ends_with(".xcodeproj")
                && !repo.has(&inside(parent(xcodeproj), "project.yml"))
            {
                found.push(xcodeproj_of(repo, path));
            }
        }
    }
    found
}

/// The project `path`, a `project.yml`, says.
fn generated(repo: &Repo, path: &str) -> Project {
    let text = repo.text(path).unwrap_or_default();
    let dir = parent(path);
    let spec = yaml(text).unwrap_or(Yaml::BadValue);
    let mut packages = Vec::new();
    let mut remotes = Vec::new();
    if let Some(declared) = spec["packages"].as_hash() {
        for (name, package) in declared {
            let name = name.as_str().unwrap_or_default();
            let line = declared_at(text, name);
            let github = package["github"]
                .as_str()
                .map(|repository| format!("https://github.com/{repository}"));
            if let Some(relative) = package["path"].as_str() {
                packages.extend(Package::at(repo, dir, relative, line));
            } else if let Some(url) = package["url"].as_str().map(String::from).or(github) {
                remotes.push(Remote::at(Some(name), &url, path, line));
            }
        }
    }
    let mut deployment = Vec::new();
    if let Some(targets) = spec["options"]["deploymentTarget"].as_hash() {
        for (name, version) in targets {
            let version = match version {
                Yaml::Real(version) | Yaml::String(version) => version.clone(),
                Yaml::Integer(version) => version.to_string(),
                _ => continue,
            };
            if let Some(found) = name.as_str().and_then(platform) {
                deployment.push((found, version));
            }
        }
    }
    let mut tests = Vec::new();
    let mut schemed = Vec::new();
    let mut platforms = Vec::new();
    if let Some(targets) = spec["targets"].as_hash() {
        for (name, target) in targets {
            let name = name.as_str().unwrap_or_default();
            for key in ["platform", "supportedDestinations"] {
                let named = &target[key];
                add(&mut platforms, named.as_str().and_then(platform));
                for each in named.as_vec().map(Vec::as_slice).unwrap_or_default() {
                    add(&mut platforms, each.as_str().and_then(platform));
                }
            }
            if target["type"]
                .as_str()
                .is_some_and(|kind| TESTS.contains(&kind))
            {
                tests.push((String::from(name), declared_at(text, name)));
            }
            schemed.extend(listed(&target["scheme"]["testTargets"]));
        }
    }
    if let Some(schemes) = spec["schemes"].as_hash() {
        for scheme in schemes.values() {
            schemed.extend(listed(&scheme["test"]["targets"]));
        }
    }
    Project {
        file: String::from(path),
        packages,
        tests,
        schemed,
        platforms,
        remotes,
        deployment,
    }
}

/// The names a list of targets holds, each written as a name or as a map
/// with `name`.
fn listed(list: &Yaml) -> Vec<String> {
    let mut names = Vec::new();
    for entry in list.as_vec().map(Vec::as_slice).unwrap_or_default() {
        if let Some(name) = entry.as_str().or_else(|| entry["name"].as_str()) {
            names.push(String::from(name));
        }
    }
    names
}

/// The first line of `text` that declares the key `name`.
fn declared_at(text: &str, name: &str) -> Option<usize> {
    let key = format!("{name}:");
    for (number, line) in numbered(text) {
        if line.trim() == key {
            return Some(number);
        }
    }
    None
}

/// The project the `project.pbxproj` at `path` says, with the schemes shared
/// in its `.xcodeproj` and in any `.xcworkspace` beside it.
fn xcodeproj_of(repo: &Repo, path: &str) -> Project {
    let text = repo.text(path).unwrap_or_default();
    let xcodeproj = parent(path);
    let dir = parent(xcodeproj);
    let mut packages = Vec::new();
    let mut remotes = Vec::new();
    let mut platforms = Vec::new();
    let mut tests = Vec::new();
    let mut section = "";
    let mut name: Option<&str> = None;
    for (number, line) in numbered(text) {
        let line = line.trim();
        let sdks = value(line, "SDKROOT").or_else(|| value(line, "SUPPORTED_PLATFORMS"));
        for sdk in sdks.unwrap_or_default().split_whitespace() {
            add(&mut platforms, platform(sdk));
        }
        if let Some(begun) = line
            .strip_prefix("/* Begin ")
            .and_then(|rest| rest.strip_suffix(" section */"))
        {
            section = begun;
            name = None;
        } else if section == "XCLocalSwiftPackageReference" {
            if let Some(relative) = value(line, "relativePath") {
                packages.extend(Package::at(repo, dir, relative, Some(number)));
            }
        } else if section == "XCRemoteSwiftPackageReference" {
            if let Some(url) = value(line, "repositoryURL") {
                remotes.push(Remote::at(None, url, path, Some(number)));
            }
        } else if section == "PBXNativeTarget" {
            if let Some(named) = value(line, "name") {
                name = Some(named);
            } else if let Some(kind) = value(line, "productType")
                && TESTS.iter().any(|test| kind.ends_with(test))
                && let Some(target) = name.take()
            {
                tests.push((String::from(target), Some(number)));
            }
        }
    }
    // `<dir>/<X>.xcodeproj/xcshareddata/xcschemes/<S>.xcscheme`, or the same
    // under a `<dir>/<X>.xcworkspace`.
    let schemes = repo.read(|scheme| {
        let shared = parent(parent(scheme));
        let container = parent(shared);
        scheme.ends_with(".xcscheme")
            && base(shared) == "xcshareddata"
            && (container == xcodeproj
                || (container.ends_with(".xcworkspace") && parent(container) == dir))
    });
    let mut schemed = Vec::new();
    for (_, scheme) in schemes {
        let mut testing = false;
        for line in scheme.lines() {
            let line = line.trim();
            if line.starts_with("<TestAction") {
                testing = true;
            } else if line.starts_with("</TestAction") {
                testing = false;
            } else if testing && let Some(named) = value(line, "BlueprintName") {
                schemed.push(String::from(named));
            }
        }
    }
    Project {
        file: String::from(path),
        packages,
        tests,
        schemed,
        platforms,
        remotes,
        deployment: Vec::new(),
    }
}

/// The value of `key` in a line of a `project.pbxproj` (`key = value;`) or
/// of an `.xcscheme` (`key = "value"`), unquoted.
fn value<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(key)?.trim_start().strip_prefix('=')?;
    let rest = rest.trim().trim_end_matches(';').trim_end_matches('>');
    Some(rest.trim().trim_matches('"'))
}
