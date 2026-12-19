//! Pure-`std` localization catalog, layered pack loading, interpolation, and
//! structured multiplayer text messages.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(feature = "client-i18n")]
mod client;
#[cfg(feature = "client-i18n")]
pub use client::*;

/// Default fallback locale identifier.
pub const DEFAULT_LOCALE: &str = "zh_cn";

const MAX_LOCALE_LEN: usize = 32;

/// Validated lowercase ASCII locale identifier (e.g. `zh_cn`, `en_us`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Locale(String);

impl Locale {
    /// Trims, lowercases ASCII, and validates `[a-z0-9_]+` (1..=32 bytes).
    pub fn parse(raw: &str) -> Result<Self, String> {
        let s = raw.trim().to_ascii_lowercase();
        if s.is_empty() || s.len() > MAX_LOCALE_LEN {
            return Err(format!("locale length must be 1..={MAX_LOCALE_LEN}"));
        }
        if !s
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        {
            return Err(format!("locale '{s}' must match [a-z0-9_]+"));
        }
        Ok(Self(s))
    }

    /// Returns the normalized locale string slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Locale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Language-neutral message carrying a translation key and named arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextMsg {
    /// Translation key looked up in the client's `Localizer`.
    pub key: String,
    /// Ordered `(name, value)` argument pairs for interpolation.
    pub args: Vec<(String, String)>,
}

impl TextMsg {
    /// Creates a message with no arguments.
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            args: Vec::new(),
        }
    }

    /// Appends a named argument pair and returns `self` for chaining.
    pub fn with_arg(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.args.push((name.into(), value.into()));
        self
    }
}

/// Parsed key-value localization table from a single `lang/<locale>.txt` layer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LangTable {
    entries: BTreeMap<String, String>,
}

impl LangTable {
    /// Creates an empty language table.
    pub fn new() -> Self {
        Self::default()
    }

    /// Parses UTF-8 `key = value` text, skipping blanks/`#` comments,
    /// unescaping `\n`/`\r`/`\t`/`\\`, validating keys `[a-z0-9_.:-]+`,
    /// and rejecting duplicate keys within the same file.
    pub fn from_text(text: &str) -> Result<Self, String> {
        let mut table = Self::new();
        for (idx, line) in text.lines().enumerate() {
            let line_no = idx + 1;
            let trimmed = line.trim_start();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let Some((raw_key, raw_val)) = trimmed.split_once('=') else {
                return Err(format!("line {line_no}: expected 'key = value'"));
            };
            let value = unescape(raw_val.trim(), line_no)?;
            table
                .insert(raw_key.trim(), value)
                .map_err(|e| format!("line {line_no}: {e}"))?;
        }
        Ok(table)
    }

    /// Inserts a validated entry, failing if `key` already exists.
    pub fn insert(&mut self, key: impl Into<String>, val: impl Into<String>) -> Result<(), String> {
        let key = key.into();
        if !is_valid_key(&key) {
            return Err(format!("invalid key '{key}'"));
        }
        if self.entries.contains_key(&key) {
            return Err(format!("duplicate key '{key}'"));
        }
        self.entries.insert(key, val.into());
        Ok(())
    }

    /// Merges entries from `other` into `self`, overwriting matching keys.
    pub fn merge(&mut self, other: &LangTable) {
        self.entries
            .extend(other.entries.iter().map(|(k, v)| (k.clone(), v.clone())));
    }

    /// Looks up a translation value by key.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(String::as_str)
    }

    /// Returns the number of entries in this table.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` when this table contains no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Multi-layer localizer with active/fallback locales and missing-key tracking.
#[derive(Debug, Clone)]
pub struct Localizer {
    active: Locale,
    fallback: Locale,
    layers: BTreeMap<Locale, LangTable>,
    missing: BTreeSet<String>,
}

impl Localizer {
    /// Creates a localizer with the given active and fallback locales.
    pub fn new(active: Locale, fallback: Locale) -> Self {
        Self {
            active,
            fallback,
            layers: BTreeMap::new(),
            missing: BTreeSet::new(),
        }
    }

    /// Merges a language table layer into `locale`, overriding matching keys.
    pub fn load_layer(&mut self, locale: &Locale, table: &LangTable) {
        self.layers.entry(locale.clone()).or_default().merge(table);
    }

    /// Switches the active locale.
    pub fn set_locale(&mut self, locale: Locale) {
        self.active = locale;
    }

    /// Returns the currently active locale.
    pub fn locale(&self) -> &Locale {
        &self.active
    }

    /// Returns the fallback locale.
    pub fn fallback_locale(&self) -> &Locale {
        &self.fallback
    }

    /// Translates `key` (`active` -> `fallback` -> `key`), recording misses.
    pub fn tr(&mut self, key: &str) -> String {
        if let Some(found) = self.lookup(key) {
            return found.to_owned();
        }
        self.missing.insert(key.to_owned());
        key.to_owned()
    }

    /// Translates `key` without recording missing keys.
    pub fn tr_peek(&self, key: &str) -> String {
        self.lookup(key).unwrap_or(key).to_owned()
    }

    /// Translates `key` and interpolates `{name}` and positional `{0}` placeholders.
    pub fn tr_args(&self, key: &str, args: &[(&str, &str)]) -> String {
        interpolate(self.lookup(key).unwrap_or(key), args)
    }

    /// Translates and interpolates a structured `TextMsg`.
    pub fn format_msg(&self, msg: &TextMsg) -> String {
        let pairs: Vec<_> = msg
            .args
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        self.tr_args(&msg.key, &pairs)
    }

    /// Returns keys that fell through to the raw key during `tr`.
    pub fn missing_keys(&self) -> &BTreeSet<String> {
        &self.missing
    }

    /// Clears recorded missing keys.
    pub fn clear_missing(&mut self) {
        self.missing.clear();
    }

    fn lookup(&self, key: &str) -> Option<&str> {
        let get = |loc: &Locale| self.layers.get(loc).and_then(|t| t.get(key));
        get(&self.active).or_else(|| {
            (self.fallback != self.active)
                .then(|| get(&self.fallback))
                .flatten()
        })
    }
}

fn is_valid_key(key: &str) -> bool {
    !key.is_empty()
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.:-".contains(&b))
}

fn unescape(raw: &str, line_no: usize) -> Result<String, String> {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('\\') => out.push('\\'),
            Some(c) => return Err(format!("line {line_no}: unknown escape '\\{c}'")),
            None => return Err(format!("line {line_no}: trailing backslash")),
        }
    }
    Ok(out)
}

fn interpolate(template: &str, args: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            out.push_str(&rest[open..]);
            return out;
        };
        let token = &after[..close];
        if let Some(nested) = token.find('{') {
            out.push_str(&rest[open..open + 1 + nested]);
            rest = &after[nested..];
            continue;
        }
        let found = if token.is_empty() {
            None
        } else {
            args.iter()
                .find(|(name, _)| *name == token)
                .map(|(_, v)| *v)
                .or_else(|| {
                    token
                        .bytes()
                        .all(|b| b.is_ascii_digit())
                        .then(|| {
                            token
                                .parse::<usize>()
                                .ok()
                                .and_then(|i| args.get(i).map(|(_, v)| *v))
                        })
                        .flatten()
                })
        };
        out.push_str(found.unwrap_or(&rest[open..=open + close + 1]));
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    out
}
