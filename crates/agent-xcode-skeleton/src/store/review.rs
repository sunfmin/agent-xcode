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
/// Store Connect's API names the attribute, what it holds, and where its
/// value comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Detail {
    pub key: &'static str,
    attribute: &'static str,
    kind: Kind,
    from: From,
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

/// Where a detail's value comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum From {
    /// `review.toml`, and App Review needs it whatever else: the contact.
    Contact,
    /// `review.toml`.
    File,
    /// The review account, through the environment.
    Account,
}

impl Detail {
    pub const CONTACT_FIRST_NAME: Detail =
        Detail::contact("contact_first_name", "contactFirstName");
    pub const CONTACT_LAST_NAME: Detail = Detail::contact("contact_last_name", "contactLastName");
    pub const CONTACT_PHONE: Detail = Detail::contact("contact_phone", "contactPhone");
    pub const CONTACT_EMAIL: Detail = Detail::contact("contact_email", "contactEmail");
    pub const NOTES: Detail = Detail::new("notes", "notes", Kind::Text(4000), From::File);
    pub const ACCOUNT_REQUIRED: Detail = Detail::new(
        "demo_account_required",
        "demoAccountRequired",
        Kind::Flag,
        From::Account,
    );
    pub const ACCOUNT_NAME: Detail = Detail::new(
        "demo_account_name",
        "demoAccountName",
        Kind::Text(usize::MAX),
        From::Account,
    );
    pub const ACCOUNT_PASSWORD: Detail = Detail::new(
        "demo_account_password",
        "demoAccountPassword",
        Kind::Secret,
        From::Account,
    );

    const fn new(key: &'static str, attribute: &'static str, kind: Kind, from: From) -> Detail {
        Detail {
            key,
            attribute,
            kind,
            from,
        }
    }

    const fn contact(key: &'static str, attribute: &'static str) -> Detail {
        Detail::new(key, attribute, Kind::Text(usize::MAX), From::Contact)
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

/// The `review.toml` at `path`, its table `table`: every fault at once.
pub fn review(path: &str, table: &toml::Table) -> Result<Review, Vec<Fault>> {
    let mut faults = Vec::new();
    let mut values = Vec::new();
    let mut named = Vec::new();
    for detail in DETAILS {
        if detail.from == From::Account {
            continue;
        }
        named.push(detail.key);
        match (detail.kind, table.get(detail.key).map(toml::Value::as_str)) {
            (_, None) => {}
            (Kind::Text(limit), Some(Some(text))) if text.chars().count() > limit => {
                faults.push(bad(format!(
                    "{path}'s `{}` has {} characters: App Store Connect takes at most {limit}",
                    detail.key,
                    text.chars().count()
                )));
            }
            (_, Some(Some(text))) => values.push((detail, String::from(text))),
            (_, Some(None)) => faults.push(bad(format!("{path}'s `{}` is no string", detail.key))),
        }
    }
    let name_env = variable(path, table, NAME_ENV, &mut faults);
    let password_env = variable(path, table, PASSWORD_ENV, &mut faults);
    named.extend([NAME_ENV, PASSWORD_ENV]);
    for key in table.keys() {
        if !named.contains(&key.as_str()) {
            faults.push(bad(format!(
                "{path} holds `{key}`: review details are strings named {}",
                keys()
            )));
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
        Ok(Review { values, account })
    } else {
        Err(faults)
    }
}

/// The environment variable `table`'s `key` names, none when it names
/// none; a fault in `faults` when it is no variable's name (letters, digits
/// and `_`, not starting with a digit).
fn variable(path: &str, table: &toml::Table, key: &str, faults: &mut Vec<Fault>) -> Option<String> {
    let value = table.get(key)?;
    let name = value.as_str().filter(|name| {
        name.bytes()
            .next()
            .is_some_and(|first| !first.is_ascii_digit())
            && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    });
    if name.is_none() {
        faults.push(bad(format!(
            "{path}'s `{key}` names no environment variable: give the variable's name, such as REVIEW_ACCOUNT_NAME, never its value"
        )));
    }
    name.map(String::from)
}

/// `review.toml`'s keys, as a fault names them.
fn keys() -> String {
    let mut named = Vec::new();
    for detail in DETAILS {
        if detail.from != From::Account {
            named.push(format!("`{}`", detail.key));
        }
    }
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

/// A review detail App Store Connect holds: its id, and the resource as it
/// answered it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    pub id: String,
    resource: Value,
}

impl Held {
    /// What it holds of `detail`, none where unset; a flag as `true` or
    /// `false`.
    fn value(&self, detail: Detail) -> Option<String> {
        match detail.kind {
            Kind::Flag => self.resource["attributes"][detail.attribute]
                .as_bool()
                .map(|flag| flag.to_string()),
            _ => text(&self.resource, detail.attribute),
        }
    }

    /// What it holds of `detail`, none where unset or empty.
    fn of(&self, detail: Detail) -> Option<String> {
        self.value(detail).filter(|value| !value.is_empty())
    }
}

/// The path reading the review detail of the version `version`.
pub fn path(version: &str) -> String {
    format!("/v1/appStoreVersions/{version}/appStoreReviewDetail")
}

/// The review detail `answer` holds, none when App Store Connect holds none
/// (it answers 404, or no data).
pub fn held(answer: &str) -> Result<Option<Held>, Fault> {
    Ok(
        single(answer, "reading the review details")?.map(|resource| Held {
            id: id(&resource),
            resource,
        }),
    )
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
            let was = held.and_then(|held| held.value(*detail));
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
    for detail in DETAILS {
        if detail.from == From::Contact && held.of(detail).is_none() {
            lacking.push(format!("`{}` unset", detail.key));
        }
    }
    if let Some(review) = review {
        for (detail, value) in &review.values {
            if held.of(*detail).is_some_and(|there| there != *value) {
                lacking.push(format!("`{}` differs from `review.toml`", detail.key));
            }
        }
    }
    let required = held.of(Detail::ACCOUNT_REQUIRED).as_deref() == Some("true");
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
