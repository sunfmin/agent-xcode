//! The String Catalog `--with l10n` seeds, `Apps/Shared/Localizable.xcstrings`:
//! each word the skeleton's screens show, as a key, translated into each
//! language the app chose. The catalog is then the app's own, and the one
//! home of its words and of its languages.

use agent_xcode_core::{Fault, Refusal};

use crate::fault;

/// Each key of the seeded catalog, in the order Xcode writes them, and the
/// choices it is written for (all of them): the views name each by the
/// symbol Xcode generates from it, `.addOne`.
const KEYS: [(&str, &[&str]); 6] = [
    ("addOne", &[]),
    ("appName", &["macos", "native"]),
    ("count", &[]),
    ("countMenu", &["macos"]),
    ("quit", &["macos", "native"]),
    ("removeOne", &[]),
];

/// Each language agent-xcode has the skeleton's words in, by the code
/// Apple's platforms name it, and those words in [`KEYS`]' order. The app's
/// name is the same in each.
pub const LANGUAGES: [(&str, [&str; 6]); 10] = [
    (
        "en",
        [
            "Add one",
            "{{Name}}",
            "Count: %lld",
            "Count",
            "Quit %@",
            "Remove one",
        ],
    ),
    (
        "de",
        [
            "Eins hinzufügen",
            "{{Name}}",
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
            "{{Name}}",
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
            "{{Name}}",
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
            "{{Name}}",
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
            "{{Name}}",
            "カウント: %lld",
            "カウント",
            "%@を終了",
            "1つ削除",
        ],
    ),
    (
        "ko",
        [
            "하나 추가",
            "{{Name}}",
            "개수: %lld",
            "개수",
            "%@ 종료",
            "하나 제거",
        ],
    ),
    (
        "ms",
        [
            "Tambah satu",
            "{{Name}}",
            "Kiraan: %lld",
            "Kiraan",
            "Keluar dari %@",
            "Buang satu",
        ],
    ),
    (
        "zh-Hans",
        ["加一", "{{Name}}", "计数：%lld", "计数", "退出 %@", "减一"],
    ),
    (
        "zh-Hant",
        ["加一", "{{Name}}", "計數：%lld", "計數", "結束 %@", "減一"],
    ),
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
    let mut rows: Vec<&(&str, [&str; 6])> = LANGUAGES
        .iter()
        .filter(|(code, _)| languages.contains(code))
        .collect();
    rows.sort_unstable_by_key(|(code, _)| *code);
    let mut strings: Vec<String> = Vec::new();
    for (index, (key, needs)) in KEYS.iter().enumerate() {
        if !needs.iter().all(|choice| on(choice)) {
            continue;
        }
        let units: Vec<String> = rows
            .iter()
            .filter_map(|(code, words)| {
                words.get(index).map(|word| {
                    format!(
                        "        \"{code}\" : {{\n          \"stringUnit\" : {{\n            \"state\" : \"translated\",\n            \"value\" : \"{}\"\n          }}\n        }}",
                        word.replace("{{Name}}", name)
                    )
                })
            })
            .collect();
        strings.push(format!(
            "    \"{key}\" : {{\n      \"extractionState\" : \"manual\",\n      \"localizations\" : {{\n{}\n      }}\n    }}",
            units.join(",\n")
        ));
    }
    format!(
        "{{\n  \"sourceLanguage\" : \"{source}\",\n  \"strings\" : {{\n{}\n  }},\n  \"version\" : \"1.0\"\n}}\n",
        strings.join(",\n")
    )
}
