// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::BTreeMap;
use std::fmt::Display;
use std::sync::LazyLock;

type Table = BTreeMap<String, String>;

const SOURCES: [(&str, &str); 2] = [
    ("en", include_str!("../../../data/locales/en.toml")),
    ("fr", include_str!("../../../data/locales/fr.toml")),
];

static TABLES: LazyLock<Vec<Table>> =
    LazyLock::new(|| SOURCES.iter().map(|(_, text)| read(text)).collect());

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Language(usize);

fn read(text: &str) -> Table {
    let mut table = Table::new();
    match text.parse::<toml::Table>() {
        Ok(found) => flatten("", &found, &mut table),
        Err(error) => tracing::error!(%error, "the texts are not readable"),
    }
    table
}

fn flatten(start: &str, found: &toml::Table, table: &mut Table) {
    for (name, value) in found {
        let key = if start.is_empty() {
            name.clone()
        } else {
            format!("{start}.{name}")
        };
        match value {
            toml::Value::Table(inner) => flatten(&key, inner, table),
            toml::Value::String(text) => {
                table.insert(key, text.clone());
            }
            _ => tracing::error!(key, "a text is not a string"),
        }
    }
}

impl Language {
    pub const ENGLISH: Self = Self(0);

    pub fn all() -> impl Iterator<Item = Self> {
        (0..SOURCES.len()).map(Self)
    }

    pub fn translated() -> impl Iterator<Item = Self> {
        Self::all().filter(|language| *language != Self::ENGLISH)
    }

    #[must_use]
    pub fn id(self) -> &'static str {
        SOURCES[self.0].0
    }

    #[must_use]
    pub fn named(id: &str) -> Option<Self> {
        Self::all().find(|language| language.id() == id)
    }

    #[must_use]
    pub fn of(locale: Option<&str>) -> Self {
        let start = locale.and_then(|locale| locale.split('-').next());
        start.and_then(Self::named).unwrap_or_default()
    }

    pub fn locales(self) -> impl Iterator<Item = &'static str> {
        self.text("format.locales").split(' ')
    }

    fn table(self) -> &'static Table {
        &TABLES[self.0]
    }

    #[must_use]
    pub fn get(self, key: &str) -> Option<&'static str> {
        self.table().get(key).map(String::as_str)
    }

    #[must_use]
    pub fn text(self, key: &str) -> &'static str {
        self.get(key)
            .or_else(|| Self::ENGLISH.get(key))
            .unwrap_or_else(|| {
                tracing::error!(key, "a text is missing");
                "?"
            })
    }

    #[must_use]
    pub fn fill(self, key: &str, values: &[(&str, &dyn Display)]) -> String {
        let mut shown = String::new();
        let mut rest = self.text(key);
        while let Some((before, after)) = rest.split_once('{') {
            shown.push_str(before);
            let Some((name, next)) = after.split_once('}') else {
                rest = after;
                break;
            };
            match values.iter().find(|(known, _)| *known == name) {
                Some((_, value)) => shown.push_str(&value.to_string()),
                None => tracing::error!(key, name, "a value is missing"),
            }
            rest = next;
        }
        shown.push_str(rest);
        shown
    }

    #[must_use]
    pub fn count(self, key: &str, number: usize) -> String {
        let single = self.text("format.single").split(' ');
        let one = single.into_iter().any(|known| known == number.to_string());
        let form = if one { "one" } else { "many" };
        self.fill(&format!("{key}.{form}"), &[("n", &number)])
    }

    #[must_use]
    pub fn data<'a>(self, group: &str, id: &str, english: &'a str) -> &'a str {
        self.get(&format!("data.{group}.{id}")).unwrap_or(english)
    }
}

#[must_use]
pub fn keys(language: Language) -> Vec<&'static str> {
    language.table().keys().map(String::as_str).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRENCH: Language = Language(1);

    const BUTTONS: (usize, &[&str]) = (
        80,
        &[
            "add.link",
            "all_files",
            "data_screen.erase",
            "data_screen.yes",
            "download_link",
            "draft.remove",
            "draft.save",
            "draft.systems_button",
            "draft.try",
            "find.next",
            "find.previous",
            "follow.stop",
            "follow.stop_all",
            "help.link",
            "invite.link",
            "issue.link",
            "packages.link",
            "publisher",
            "recommend.more",
            "recommend.no",
            "recommend.unknown",
            "recommend.yes",
            "release.link",
            "remove.label",
            "run.explain",
            "setup.back",
            "setup.data",
        ],
    );
    const CHOICES: (usize, &[&str]) = (
        100,
        &[
            "command.",
            "data.cpu.",
            "data.machine.",
            "data.manager.",
            "data.platform.",
            "draft.systems_help",
            "edition.",
            "format.language",
            "option.",
            "topic.",
        ],
    );
    const HINTS: (usize, &[&str]) = (
        150,
        &[
            "draft.channel_hint",
            "draft.role_hint",
            "image.show",
            "recommend.use_hint",
            "setup.add",
            "setup.change",
            "setup.language_hint",
        ],
    );
    const WINDOW: (usize, &[&str]) = (45, &["draft.systems_label", "draft.systems_title"]);

    fn places(text: &str) -> Vec<&str> {
        let mut found: Vec<&str> = text
            .split('{')
            .skip(1)
            .filter_map(|rest| rest.split('}').next())
            .collect();
        found.sort_unstable();
        found
    }

    #[test]
    fn each_text_exists_in_every_language_with_the_same_places() {
        let shared = |key: &&str| !key.starts_with("data.");
        let english: Vec<&str> = keys(Language::ENGLISH);
        assert!(english.len() > 100);
        for language in Language::translated() {
            let own: Vec<&str> = keys(language).into_iter().filter(shared).collect();
            assert_eq!(english, own, "{}", language.id());
            for key in &english {
                let (one, other) = (Language::ENGLISH.text(key), language.text(key));
                assert_eq!(places(one), places(other), "{} {key}", language.id());
                assert!(!one.trim().is_empty() && !other.trim().is_empty(), "{key}");
            }
        }
    }

    #[test]
    fn what_discord_limits_holds_in_every_language() {
        for language in Language::all() {
            for (limit, named) in [BUTTONS, CHOICES, HINTS, WINDOW] {
                for name in named {
                    let is_named =
                        |key: &&str| key == name || (name.ends_with('.') && key.starts_with(name));
                    let found: Vec<&str> = keys(language).into_iter().filter(is_named).collect();
                    let is_data = name.starts_with("data.") && language == Language::ENGLISH;
                    assert_eq!(found.is_empty(), is_data, "{} {name}", language.id());
                    for key in found {
                        let length = language.text(key).chars().count();
                        assert!(length <= limit, "{} {key}: {length}", language.id());
                    }
                }
            }
        }
    }

    #[test]
    fn a_locale_leads_to_its_language() {
        assert_eq!(Language::of(Some("fr")), FRENCH);
        assert_eq!(Language::of(Some("en-GB")), Language::ENGLISH);
        assert_eq!(Language::of(Some("de")), Language::ENGLISH);
        assert_eq!(Language::of(None), Language::ENGLISH);
    }

    #[test]
    fn values_take_their_place_and_are_not_read_again() {
        let shown = Language::ENGLISH.fill("limit.member", &[("seconds", &"{x}")]);
        assert_eq!(shown, "Too many commands. Try again in {x} s.");
        assert_eq!(Language::ENGLISH.count("find.images", 1), "1 image");
        assert_eq!(FRENCH.count("find.images", 0), "0 image");
        assert_eq!(FRENCH.data("cpu", "none", "None"), "None");
    }
}
