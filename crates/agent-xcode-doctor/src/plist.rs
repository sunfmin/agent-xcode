//! A property list in XML, as far as the rules read one (an Info.plist, a
//! privacy manifest): its dictionaries, arrays, strings and booleans.

use regex::Regex;

/// A value of a property list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Plist {
    Dict(Vec<(String, Plist)>),
    Array(Vec<Plist>),
    String(String),
    Bool(bool),
    /// A number, a date or data: no rule reads one.
    Other,
}

impl Plist {
    /// The value of `key`, when this is a dictionary that has it.
    pub(crate) fn get(&self, key: &str) -> Option<&Plist> {
        match self {
            Plist::Dict(entries) => entries
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    /// The keys of this dictionary, none of anything else.
    pub(crate) fn keys(&self) -> Vec<&str> {
        match self {
            Plist::Dict(entries) => entries.iter().map(|(name, _)| name.as_str()).collect(),
            _ => Vec::new(),
        }
    }

    /// The items of this array, none of anything else.
    pub(crate) fn items(&self) -> &[Plist] {
        match self {
            Plist::Array(items) => items,
            _ => &[],
        }
    }

    /// This string.
    pub(crate) fn text(&self) -> Option<&str> {
        match self {
            Plist::String(text) => Some(text),
            _ => None,
        }
    }

    /// This boolean.
    pub(crate) fn flag(&self) -> Option<bool> {
        match self {
            Plist::Bool(flag) => Some(*flag),
            _ => None,
        }
    }
}

/// A piece of the XML: an element opened, closed or empty by its name, or
/// the text between elements.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Token<'a> {
    Open(&'a str),
    Close(&'a str),
    Empty(&'a str),
    Text(&'a str),
}

/// The property list `text` holds: none when it is no XML property list,
/// a binary one among them.
pub(crate) fn parse(text: &str) -> Option<Plist> {
    let tokens = tokens(text)?;
    let start = tokens
        .iter()
        .position(|token| *token == Token::Open("plist"))?;
    let mut at = start.saturating_add(1);
    value(&tokens, &mut at)
}

/// The tokens of `text`, its comments, declaration and doctype left out,
/// and text that is only white space.
fn tokens(text: &str) -> Option<Vec<Token<'_>>> {
    let pattern =
        Regex::new(r"(?s)<!--.*?-->|<[?!][^>]*>|<(/?)([A-Za-z]+)[^>]*?(/?)>|([^<]+)").ok()?;
    let mut tokens = Vec::new();
    for captures in pattern.captures_iter(text) {
        let close = captures.get(1).is_some_and(|close| !close.is_empty());
        let empty = captures.get(3).is_some_and(|empty| !empty.is_empty());
        match (captures.get(2), captures.get(4)) {
            (Some(name), _) if close => tokens.push(Token::Close(name.as_str())),
            (Some(name), _) if empty => tokens.push(Token::Empty(name.as_str())),
            (Some(name), _) => tokens.push(Token::Open(name.as_str())),
            (None, Some(between)) if !between.as_str().trim().is_empty() => {
                tokens.push(Token::Text(between.as_str()));
            }
            _ => {}
        }
    }
    Some(tokens)
}

/// The value whose first token is `tokens[at]`, `at` moved past it.
fn value(tokens: &[Token], at: &mut usize) -> Option<Plist> {
    let token = *tokens.get(*at)?;
    *at = at.saturating_add(1);
    match token {
        Token::Empty("true") => Some(Plist::Bool(true)),
        Token::Empty("false") => Some(Plist::Bool(false)),
        Token::Empty("dict") => Some(Plist::Dict(Vec::new())),
        Token::Empty("array") => Some(Plist::Array(Vec::new())),
        Token::Empty("string") => Some(Plist::String(String::new())),
        Token::Empty(_) => Some(Plist::Other),
        Token::Open("dict") => {
            let mut entries = Vec::new();
            while tokens.get(*at) != Some(&Token::Close("dict")) {
                if tokens.get(*at) != Some(&Token::Open("key")) {
                    return None;
                }
                *at = at.saturating_add(1);
                let key = inner(tokens, at, "key")?;
                entries.push((key, value(tokens, at)?));
            }
            *at = at.saturating_add(1);
            Some(Plist::Dict(entries))
        }
        Token::Open("array") => {
            let mut items = Vec::new();
            while tokens.get(*at) != Some(&Token::Close("array")) {
                items.push(value(tokens, at)?);
            }
            *at = at.saturating_add(1);
            Some(Plist::Array(items))
        }
        Token::Open(name) => {
            let text = inner(tokens, at, name)?;
            Some(if name == "string" {
                Plist::String(text)
            } else {
                Plist::Other
            })
        }
        Token::Close(_) | Token::Text(_) => None,
    }
}

/// The text of the element `name` opened before `tokens[at]`, unescaped,
/// `at` moved past its close.
fn inner(tokens: &[Token], at: &mut usize, name: &str) -> Option<String> {
    let mut text = String::new();
    if let Some(Token::Text(between)) = tokens.get(*at) {
        text = unescaped(between);
        *at = at.saturating_add(1);
    }
    if tokens.get(*at) != Some(&Token::Close(name)) {
        return None;
    }
    *at = at.saturating_add(1);
    Some(text)
}

/// `text` with XML's five entities written as their characters.
fn unescaped(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}
