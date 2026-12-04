//! An app's project, as the rules read it: from its `project.yml`, or, where
//! there is none beside it, from its `.xcodeproj` and the shared schemes in
//! it.

use yaml_rust2::Yaml;

use crate::{Repo, base, inside, join, numbered, parent, vendored, yaml};

/// One project of the repository.
pub(crate) struct Project {
    /// The file it was read from: its `project.yml`, or its `project.pbxproj`.
    pub(crate) file: String,
    /// Whether that file is a `project.yml`.
    pub(crate) generated: bool,
    /// Each local Swift package it depends on.
    pub(crate) packages: Vec<Package>,
    /// Each test target, with the line it is declared on.
    pub(crate) tests: Vec<(String, Option<usize>)>,
    /// Each target a scheme's test action names.
    pub(crate) schemed: Vec<String>,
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

impl Project {
    /// How to put a test target in a scheme's test action, in this project.
    pub(crate) fn add_to_scheme(&self) -> &'static str {
        if self.generated {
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
    if let Some(declared) = spec["packages"].as_hash() {
        for (name, package) in declared {
            let Some(relative) = package["path"].as_str() else {
                continue;
            };
            let name = name.as_str().unwrap_or_default();
            let package_dir = join(dir, relative).unwrap_or_else(|| String::from(relative));
            packages.push(Package {
                there: repo.has(&inside(&package_dir, "Package.swift")),
                dir: package_dir,
                line: declared_at(text, name),
            });
        }
    }
    let mut tests = Vec::new();
    let mut schemed = Vec::new();
    if let Some(targets) = spec["targets"].as_hash() {
        for (name, target) in targets {
            let name = name.as_str().unwrap_or_default();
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
        generated: true,
        packages,
        tests,
        schemed,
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
    let mut tests = Vec::new();
    let mut section = "";
    let mut name: Option<&str> = None;
    for (number, line) in numbered(text) {
        let line = line.trim();
        if let Some(begun) = line
            .strip_prefix("/* Begin ")
            .and_then(|rest| rest.strip_suffix(" section */"))
        {
            section = begun;
            name = None;
        } else if section == "XCLocalSwiftPackageReference" {
            if let Some(relative) = value(line, "relativePath") {
                let package_dir = join(dir, relative).unwrap_or_else(|| String::from(relative));
                packages.push(Package {
                    there: repo.has(&inside(&package_dir, "Package.swift")),
                    dir: package_dir,
                    line: Some(number),
                });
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
        generated: false,
        packages,
        tests,
        schemed,
    }
}

/// The value of `key` in a line of a `project.pbxproj` (`key = value;`) or
/// of an `.xcscheme` (`key = "value"`), unquoted.
fn value<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(key)?.trim_start().strip_prefix('=')?;
    let rest = rest.trim().trim_end_matches(';').trim_end_matches('>');
    Some(rest.trim().trim_matches('"'))
}
