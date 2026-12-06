//! App Review's details of an edition, as `store/<edition>/review.toml`
//! gives them: the contact App Review calls, the notes it reads, and the
//! account a reviewer signs in with, named by the environment variables
//! that hold it, never by its values. How they differ from the review
//! detail App Store Connect keeps per version (`appStoreReviewDetails`),
//! the request that makes it hold them, and what it still lacks.

use agent_xcode_core::{Change, Fault, Refusal};
use serde_json::Value;

use super::{bad, id, single, text};
use crate::connect::{data, linked, object};

/// An edition's review details, beside its languages.
pub const FILE: &str = "review.toml";

/// What a change says of the password, in place of its values.
const HIDDEN: &str = "(not shown)";

/// A detail of App Review's: as `review.toml` and a change name it, as App
/// Store Connect's API names the attribute, and what it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Detail {
    pub key: &'static str,
    attribute: &'static str,
    kind: Kind,
}

/// What a detail holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// Text of at most this many characters.
    Text(usize),
    /// `true` or `false`.
    Flag,
    /// Text never answered.
    Secret,
}

impl Detail {
    pub const CONTACT_FIRST_NAME: Detail =
        Detail::text("contact_first_name", "contactFirstName", usize::MAX);
    pub const CONTACT_LAST_NAME: Detail =
        Detail::text("contact_last_name", "contactLastName", usize::MAX);
    pub const CONTACT_PHONE: Detail = Detail::text("contact_phone", "contactPhone", usize::MAX);
    pub const CONTACT_EMAIL: Detail = Detail::text("contact_email", "contactEmail", usize::MAX);
    pub const NOTES: Detail = Detail::text("notes", "notes", 4000);
    pub const ACCOUNT_REQUIRED: Detail = Detail {
        key: "demo_account_required",
        attribute: "demoAccountRequired",
        kind: Kind::Flag,
    };
    pub const ACCOUNT_NAME: Detail =
        Detail::text("demo_account_name", "demoAccountName", usize::MAX);
    pub const ACCOUNT_PASSWORD: Detail = Detail {
        key: "demo_account_password",
        attribute: "demoAccountPassword",
        kind: Kind::Secret,
    };

    const fn text(key: &'static str, attribute: &'static str, limit: usize) -> Detail {
        Detail {
            key,
            attribute,
            kind: Kind::Text(limit),
        }
    }
}

/// Every detail, in the order a change names them.
pub const DETAILS: [Detail; 8] = [
    Detail::CONTACT_FIRST_NAME,
    Detail::CONTACT_LAST_NAME,
    Detail::CONTACT_PHONE,
    Detail::CONTACT_EMAIL,
    Detail::NOTES,
    Detail::ACCOUNT_REQUIRED,
    Detail::ACCOUNT_NAME,
    Detail::ACCOUNT_PASSWORD,
];

/// The details App Review needs whatever else: the contact.
const CONTACT: [Detail; 4] = [
    Detail::CONTACT_FIRST_NAME,
    Detail::CONTACT_LAST_NAME,
    Detail::CONTACT_PHONE,
    Detail::CONTACT_EMAIL,
];

/// The details `review.toml` gives as values.
const GIVEN: [Detail; 5] = [
    Detail::CONTACT_FIRST_NAME,
    Detail::CONTACT_LAST_NAME,
    Detail::CONTACT_PHONE,
    Detail::CONTACT_EMAIL,
    Detail::NOTES,
];

/// The keys of `review.toml` naming the account's variables.
const NAME_ENV: &str = "demo_account_name_env";
const PASSWORD_ENV: &str = "demo_account_password_env";

/// An edition's `review.toml`: each detail it gives, and the account a
/// reviewer signs in with, none when no sign-in is needed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Review {
    pub values: Vec<(Detail, String)>,
    pub account: Option<Account>,
}

/// The review account, as the environment variables holding its name and
/// its password.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    pub name_env: String,
    pub password_env: String,
}

/// The `review.toml` of `edition`, its text `text`: every fault at once.
pub fn review(edition: &str, text: &str) -> Result<Review, Vec<Fault>> {
    let path = format!("{}/{edition}/{FILE}", super::DIR);
    let table = text.parse::<toml::Table>().map_err(|error| {
        vec![bad(format!(
            "{path} is no TOML: {}",
            error.message().trim()
        ))]
    })?;
    let mut faults = Vec::new();
    let mut values = Vec::new();
    let (mut name_env, mut password_env) = (None, None);
    for (key, value) in &table {
        let detail = GIVEN.iter().find(|detail| detail.key == key);
        match (key.as_str(), detail, value.as_str()) {
            (NAME_ENV, _, Some(name)) if variable(name) => name_env = Some(String::from(name)),
            (PASSWORD_ENV, _, Some(name)) if variable(name) => {
                password_env = Some(String::from(name));
            }
            (NAME_ENV | PASSWORD_ENV, _, _) => faults.push(bad(format!(
                "{path}'s `{key}` names no environment variable: give the variable's name, such as REVIEW_ACCOUNT_NAME, never its value"
            ))),
            (_, Some(detail), Some(text)) => match detail.kind {
                Kind::Text(limit) if text.chars().count() > limit => faults.push(bad(format!(
                    "{path}'s `{key}` has {} characters: App Store Connect takes at most {limit}",
                    text.chars().count()
                ))),
                _ => values.push((*detail, String::from(text))),
            },
            _ => faults.push(bad(format!(
                "{path} holds `{key}`: review details are strings named {}",
                keys()
            ))),
        }
    }
    let account = match (name_env, password_env) {
        (Some(name_env), Some(password_env)) => Some(Account {
            name_env,
            password_env,
        }),
        (None, None) => None,
        _ => {
            faults.push(bad(format!(
                "{path} gives one of `{NAME_ENV}` and `{PASSWORD_ENV}`: give both for a review account, or neither when no sign-in is needed"
            )));
            None
        }
    };
    if faults.is_empty() {
        values.sort_by_key(|(detail, _)| DETAILS.iter().position(|d| d == detail));
        Ok(Review { values, account })
    } else {
        Err(faults)
    }
}

/// Whether `name` is an environment variable's name: letters, digits and
/// `_`, not starting with a digit.
fn variable(name: &str) -> bool {
    name.bytes()
        .next()
        .is_some_and(|first| !first.is_ascii_digit())
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// `review.toml`'s keys, as a fault names them.
fn keys() -> String {
    let mut named: Vec<String> = GIVEN
        .iter()
        .map(|detail| format!("`{}`", detail.key))
        .collect();
    named.push(format!("`{NAME_ENV}`"));
    named.push(format!("`{PASSWORD_ENV}`"));
    named.join(", ")
}

/// What App Store Connect's review detail is to hold: each detail `review`
/// gives, whether a sign-in is needed, and the account's name and password
/// read through `env`; refused naming each variable it lacks.
pub fn wanted(
    review: &Review,
    env: impl Fn(&str) -> Option<String>,
) -> Result<Vec<(Detail, String)>, Fault> {
    let mut wanted = review.values.clone();
    let required = review.account.is_some();
    wanted.push((Detail::ACCOUNT_REQUIRED, required.to_string()));
    if let Some(account) = &review.account {
        let read = |name: &str| env(name).filter(|value| !value.is_empty());
        let (name, password) = (read(&account.name_env), read(&account.password_env));
        let mut missing = Vec::new();
        for (variable, value) in [
            (&account.name_env, &name),
            (&account.password_env, &password),
        ] {
            if value.is_none() {
                missing.push(variable.as_str());
            }
        }
        let (Some(name), Some(password)) = (name, password) else {
            return Err(Fault {
                code: Refusal::NoCredentials,
                message: format!(
                    "the environment lacks {}, the review account `review.toml` names",
                    missing.join(", ")
                ),
                fix: String::from(
                    "run it with the review account in the environment, from the optokens profile that keeps it (`(eval \"$(optokens env <profile>)\"; agent-xcode store push)`)",
                ),
            });
        };
        wanted.push((Detail::ACCOUNT_NAME, name));
        wanted.push((Detail::ACCOUNT_PASSWORD, password));
    }
    Ok(wanted)
}

/// A review detail App Store Connect holds: its id, and each detail, none
/// where unset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    pub id: String,
    pub values: Vec<(Detail, Option<String>)>,
}

impl Held {
    /// What it holds of `detail`, none where unset or empty.
    fn of(&self, detail: Detail) -> Option<&str> {
        self.values
            .iter()
            .find(|(d, _)| *d == detail)
            .and_then(|(_, value)| value.as_deref())
            .filter(|value| !value.is_empty())
    }
}

/// The path reading the review detail of the version `version`.
pub fn path(version: &str) -> String {
    format!("/v1/appStoreVersions/{version}/appStoreReviewDetail")
}

/// The review detail `answer` holds, none when App Store Connect holds none
/// (it answers 404, or no data).
pub fn held(answer: &str) -> Result<Option<Held>, Fault> {
    let Some(detail) = single(answer, "reading the review details")? else {
        return Ok(None);
    };
    let values = DETAILS
        .iter()
        .map(|detail_of| {
            let value = match detail_of.kind {
                Kind::Flag => detail["attributes"][detail_of.attribute]
                    .as_bool()
                    .map(|flag| flag.to_string()),
                _ => text(&detail, detail_of.attribute),
            };
            (*detail_of, value)
        })
        .collect();
    Ok(Some(Held {
        id: id(&detail),
        values,
    }))
}

/// Each detail of `wanted` that `held` differs on: what it held there and
/// what it is to hold.
pub fn writes(
    wanted: &[(Detail, String)],
    held: Option<&Held>,
) -> Vec<(Detail, Option<String>, String)> {
    wanted
        .iter()
        .filter_map(|(detail, now)| {
            let was = held.and_then(|held| {
                held.values
                    .iter()
                    .find(|(d, _)| d == detail)
                    .and_then(|(_, value)| value.clone())
            });
            (was.as_deref() != Some(now.as_str())).then(|| (*detail, was, now.clone()))
        })
        .collect()
}

/// Each change `writes` make to `edition`'s review details on `platform`:
/// the password's values never in it.
pub fn changes(
    edition: &str,
    platform: &str,
    writes: &[(Detail, Option<String>, String)],
) -> Vec<Change> {
    writes
        .iter()
        .map(|(detail, was, now)| {
            let (was, now) = if detail.kind == Kind::Secret {
                (
                    was.as_ref().map(|_| String::from(HIDDEN)),
                    String::from(HIDDEN),
                )
            } else {
                (was.clone(), now.clone())
            };
            Change {
                edition: String::from(edition),
                platform: Some(String::from(platform)),
                locale: None,
                field: String::from(detail.key),
                was,
                now,
            }
        })
        .collect()
}

/// The request that makes `writes` so for the version `version`, `held`
/// its review detail when App Store Connect holds one: its method, path and
/// body.
pub fn request(
    version: &str,
    held: Option<&Held>,
    writes: &[(Detail, Option<String>, String)],
) -> (&'static str, String, String) {
    const KIND: &str = "appStoreReviewDetails";
    let mut attributes = serde_json::Map::new();
    for (detail, _, now) in writes {
        let value = match detail.kind {
            Kind::Flag => Value::from(now == "true"),
            _ => Value::from(now.as_str()),
        };
        attributes.insert(String::from(detail.attribute), value);
    }
    match held {
        Some(held) => (
            "PATCH",
            format!("/v1/{KIND}/{}", held.id),
            data(KIND, Some(&held.id), Value::Object(attributes), None),
        ),
        None => (
            "POST",
            format!("/v1/{KIND}"),
            data(
                KIND,
                None,
                Value::Object(attributes),
                Some(object([(
                    "appStoreVersion",
                    linked("appStoreVersions", version),
                )])),
            ),
        ),
    }
}

/// What App Review would find lacking in `held`, given `review`: each
/// detail of the contact unset, each detail `review` gives that differs,
/// and the sign-in: required as `review` says, and then a name and a
/// password held. Empty when ready.
pub fn lacking(review: Option<&Review>, held: Option<&Held>) -> Vec<String> {
    let Some(held) = held else {
        return vec![String::from("App Store Connect holds no review details")];
    };
    let mut lacking = Vec::new();
    for detail in CONTACT {
        if held.of(detail).is_none() {
            lacking.push(format!("`{}` unset", detail.key));
        }
    }
    if let Some(review) = review {
        for (detail, value) in &review.values {
            if held.of(*detail).is_some_and(|there| there != value) {
                lacking.push(format!("`{}` differs from `review.toml`", detail.key));
            }
        }
    }
    let required = held.of(Detail::ACCOUNT_REQUIRED) == Some("true");
    if let Some(review) = review
        && review.account.is_some() != required
    {
        lacking.push(format!(
            "`{}` is {required}, and `review.toml` says otherwise",
            Detail::ACCOUNT_REQUIRED.key
        ));
    }
    if required {
        for detail in [Detail::ACCOUNT_NAME, Detail::ACCOUNT_PASSWORD] {
            if held.of(detail).is_none() {
                lacking.push(format!("`{}` unset, and a sign-in is required", detail.key));
            }
        }
    }
    lacking
}

#[cfg(test)]
mod tests;
