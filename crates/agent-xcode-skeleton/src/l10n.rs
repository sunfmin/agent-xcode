//! The String Catalog `--with l10n` seeds, `Apps/Shared/Localizable.xcstrings`:
//! each word the skeleton's screens show, as a key, translated into each
//! language the app chose. The catalog is then the app's own, and the one
//! home of its words and of its languages.

use agent_xcode_core::{Fault, Refusal};

use crate::fault;

/// Each key of the seeded catalog the languages translate, and the choices
/// it is written for (all of them): the views name each by the symbol Xcode
/// generates from it, `.addOne`.
const KEYS: [(&str, &[&str]); 5] = [
    ("addOne", &[]),
    ("count", &[]),
    ("countMenu", &["macos"]),
    ("quit", &["macos", "native"]),
    ("removeOne", &[]),
];

/// The key holding the app's name, the same in each language, and the
/// choices it is written for.
const NAME: (&str, &[&str]) = ("appName", &["macos", "native"]);

/// Each language agent-xcode has the skeleton's words in, by the code
/// Apple's platforms name it, and those words in [`KEYS`]' order.
pub const LANGUAGES: [(&str, [&str; 5]); 10] = [
    (
        "en",
        ["Add one", "Count: %lld", "Count", "Quit %@", "Remove one"],
    ),
    (
        "de",
        [
            "Eins hinzufügen",
            "Anzahl: %lld",
            "Anzahl",
            "%@ beenden",
            "Eins entfernen",
        ],
    ),
    (
        "es",
        [
            "Añadir uno",
            "Cantidad: %lld",
            "Cantidad",
            "Salir de %@",
            "Quitar uno",
        ],
    ),
    (
        "fr",
        [
            "Ajouter un",
            "Nombre : %lld",
            "Nombre",
            "Quitter %@",
            "Retirer un",
        ],
    ),
    (
        "it",
        [
            "Aggiungi uno",
            "Conteggio: %lld",
            "Conteggio",
            "Esci da %@",
            "Rimuovi uno",
        ],
    ),
    (
        "ja",
        [
            "1つ追加",
            "カウント: %lld",
            "カウント",
            "%@を終了",
            "1つ削除",
        ],
    ),
    (
        "ko",
        ["하나 추가", "개수: %lld", "개수", "%@ 종료", "하나 제거"],
    ),
    (
        "ms",
        [
            "Tambah satu",
            "Kiraan: %lld",
            "Kiraan",
            "Keluar dari %@",
            "Buang satu",
        ],
    ),
    ("zh-Hans", ["加一", "计数：%lld", "计数", "退出 %@", "减一"]),
    ("zh-Hant", ["加一", "計數：%lld", "計數", "結束 %@", "減一"]),
];

/// [`LANGUAGES`]' codes as the manual and a fix write them: `` `en` ``,
/// comma-separated.
pub fn listed() -> String {
    let quoted: Vec<String> = LANGUAGES
        .iter()
        .map(|(code, _)| format!("`{code}`"))
        .collect();
    quoted.join(", ")
}

/// Each language of `list`, comma-separated, the development language
/// first; `en` when it is empty and `l10n` is `chosen`, none when it is not.
/// A fault for each that is none of [`LANGUAGES`] or named twice, and for a
/// list given without `l10n`.
pub(crate) fn languages(list: &str, chosen: bool, faults: &mut Vec<Fault>) -> Vec<&'static str> {
    let fix = format!(
        "give --languages codes from {}, comma-separated, each once, the development language first (Chinese is `zh-Hans` and `zh-Hant`); add any other language in the catalog by hand",
        listed()
    );
    if list.trim().is_empty() {
        return if chosen { vec!["en"] } else { Vec::new() };
    }
    if !chosen {
        faults.push(fault(
            Refusal::BadLanguages,
            format!("--languages is `{list}`, but --with has no `l10n`"),
            "add `l10n` to --with, or leave --languages out",
        ));
        return Vec::new();
    }
    let mut chosen: Vec<&'static str> = Vec::new();
    for name in list.split(',').map(str::trim) {
        match LANGUAGES.iter().find(|(code, _)| *code == name) {
            Some((code, _)) if chosen.contains(code) => faults.push(fault(
                Refusal::BadLanguages,
                format!("--languages names `{name}` twice"),
                &fix,
            )),
            Some((code, _)) => chosen.push(code),
            None => faults.push(fault(
                Refusal::BadLanguages,
                format!("--languages names `{name}`, which agent-xcode has no words for"),
                &fix,
            )),
        }
    }
    chosen
}

/// The catalog of the app called `name`, in `languages` (the first its
/// development language), holding each key whose choices `on` says were
/// made: as Xcode writes it, keys and languages in order, so its first save
/// changes nothing.
pub(crate) fn catalog(name: &str, languages: &[&str], on: &impl Fn(&str) -> bool) -> String {
    let source = languages.first().copied().unwrap_or("en");
    let mut rows: Vec<&(&str, [&str; 5])> = LANGUAGES
        .iter()
        .filter(|(code, _)| languages.contains(code))
        .collect();
    rows.sort_unstable_by_key(|(code, _)| *code);
    let chosen = |needs: &[&str]| needs.iter().all(|choice| on(choice));
    let mut keys: Vec<(&str, Vec<(&str, &str)>)> = Vec::new();
    for (index, (key, needs)) in KEYS.iter().enumerate() {
        if chosen(needs) {
            let words = rows
                .iter()
                .filter_map(|(code, words)| words.get(index).map(|word| (*code, *word)))
                .collect();
            keys.push((key, words));
        }
    }
    if chosen(NAME.1) {
        keys.push((NAME.0, rows.iter().map(|(code, _)| (*code, name)).collect()));
    }
    keys.sort_unstable_by_key(|(key, _)| *key);
    let strings: Vec<String> = keys
        .iter()
        .map(|(key, words)| {
            let units: Vec<String> = words
                .iter()
                .map(|(code, word)| {
                    format!(
                        "        \"{code}\" : {{\n          \"stringUnit\" : {{\n            \"state\" : \"translated\",\n            \"value\" : \"{word}\"\n          }}\n        }}"
                    )
                })
                .collect();
            format!(
                "    \"{key}\" : {{\n      \"extractionState\" : \"manual\",\n      \"localizations\" : {{\n{}\n      }}\n    }}",
                units.join(",\n")
            )
        })
        .collect();
    format!(
        "{{\n  \"sourceLanguage\" : \"{source}\",\n  \"strings\" : {{\n{}\n  }},\n  \"version\" : \"1.0\"\n}}\n",
        strings.join(",\n")
    )
}
