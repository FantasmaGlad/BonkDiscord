// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap};

use crate::catalog::Catalog;
use crate::image::Image;

const SEPARATOR: char = '|';
const GIGABYTE: u64 = 1_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    System,
    Arch,
    Kind,
    Desktop,
    Usage,
}

impl Field {
    pub const ALL: [(Self, &'static str); 5] = [
        (Self::System, "system"),
        (Self::Arch, "arch"),
        (Self::Kind, "type"),
        (Self::Desktop, "desktop"),
        (Self::Usage, "use"),
    ];

    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        let found = Self::ALL.iter().find(|(_, known)| *known == name);
        found.map(|(field, _)| *field)
    }

    fn of(self, image: &Image) -> Option<&str> {
        match self {
            Self::System => Some(&image.family),
            Self::Arch => Some(&image.arch),
            Self::Kind => image.kind.as_deref(),
            Self::Desktop => image.desktop.as_deref(),
            Self::Usage => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Value {
    pub id: String,
    name: String,
    names: BTreeMap<String, String>,
    pub images: Option<usize>,
}

impl Value {
    fn new(id: &str, name: &str) -> Self {
        Self {
            id: id.to_owned(),
            name: name.to_owned(),
            names: BTreeMap::new(),
            images: None,
        }
    }

    fn translated(id: &str, names: &HashMap<String, serde_json::Value>) -> Self {
        let names = names.iter();
        let names = names
            .filter_map(|(language, name)| Some((language.clone(), name.as_str()?.to_owned())));
        let names: BTreeMap<String, String> = names.collect();
        let name = names.get("en").map_or(id, String::as_str).to_owned();
        Self {
            names,
            ..Self::new(id, &name)
        }
    }

    #[must_use]
    pub fn name(&self, language: &str) -> &str {
        self.names.get(language).unwrap_or(&self.name)
    }

    fn names(&self) -> impl Iterator<Item = String> {
        let own = [&self.name, &self.id].into_iter();
        own.chain(self.names.values())
            .map(|name| name.to_lowercase())
    }

    fn matches(&self, typed: &str) -> bool {
        self.names().any(|name| name.contains(typed))
    }

    fn starts_with(&self, typed: &str) -> bool {
        self.names().any(|name| name.starts_with(typed))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Query {
    pub system: Option<String>,
    pub arch: Option<String>,
    pub kind: Option<String>,
    pub desktop: Option<String>,
    pub usage: Option<String>,
    pub max_gb: Option<u64>,
    pub text: String,
}

impl Query {
    #[must_use]
    pub fn encode(&self) -> String {
        let clean = |text: &str| text.replace(SEPARATOR, " ");
        let field = |value: &Option<String>| clean(value.as_deref().unwrap_or_default());
        [
            field(&self.system),
            field(&self.arch),
            field(&self.kind),
            field(&self.desktop),
            field(&self.usage),
            self.max_gb.map_or_else(String::new, |gb| gb.to_string()),
            clean(&self.text),
        ]
        .join(&SEPARATOR.to_string())
    }

    #[must_use]
    pub fn decode(text: &str) -> Option<Self> {
        let parts: Vec<&str> = text.split(SEPARATOR).collect();
        let [system, arch, kind, desktop, usage, max_gb, text] = parts[..] else {
            return None;
        };
        let field = |value: &str| (!value.is_empty()).then(|| value.to_owned());
        Some(Self {
            system: field(system),
            arch: field(arch),
            kind: field(kind),
            desktop: field(desktop),
            usage: field(usage),
            max_gb: max_gb.parse().ok(),
            text: text.to_owned(),
        })
    }
}

impl Catalog {
    #[must_use]
    pub fn select(&self, query: &Query) -> Vec<&Image> {
        let system = query.system.as_deref();
        let system = system.map(|typed| self.family(typed).map_or(typed, |family| &family.id));
        let arch = query.arch.as_deref();
        let arch = arch.map(|typed| self.arch(typed).unwrap_or_else(|| typed.to_owned()));
        let same = |wanted: Option<&str>, found: Option<&str>| {
            wanted
                .is_none_or(|wanted| found.is_some_and(|found| found.eq_ignore_ascii_case(wanted)))
        };
        let serves = |image: &Image| {
            query.usage.as_ref().is_none_or(|usage| {
                let family = self
                    .families()
                    .iter()
                    .find(|known| known.id == image.family);
                family.is_some_and(|family| family.uses.iter().any(|known| known == usage))
            })
        };
        let small = |image: &Image| {
            query.max_gb.is_none_or(|gb| {
                let size = image.download.as_ref().map(|download| download.size_bytes);
                size.is_some_and(|size| size <= gb.saturating_mul(GIGABYTE))
            })
        };
        let kept = self.images().iter().filter(|image| {
            same(system, Some(&image.family))
                && same(arch.as_deref(), Some(&image.arch))
                && same(query.kind.as_deref(), image.kind.as_deref())
                && same(query.desktop.as_deref(), image.desktop.as_deref())
                && serves(image)
                && small(image)
        });
        ranked(kept, &query.text)
    }

    #[must_use]
    pub fn search(&self, typed: &str, limit: usize) -> Vec<&Image> {
        let mut found = ranked(self.images().iter(), typed);
        found.truncate(limit);
        found
    }

    #[must_use]
    pub fn values(&self, field: Field, typed: &str) -> Vec<Value> {
        let typed = typed.to_lowercase();
        let mut found = match field {
            Field::System => {
                let families = self.families().iter();
                families.map(|f| Value::new(&f.id, &f.name)).collect()
            }
            Field::Usage => {
                let uses = self.uses().iter();
                uses.map(|u| Value::translated(&u.id, &u.names)).collect()
            }
            _ => self.counted(field),
        };
        found.retain(|value| value.matches(&typed));
        found.sort_by_key(|value| !value.starts_with(&typed));
        found
    }

    fn counted(&self, field: Field) -> Vec<Value> {
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for value in self.images().iter().filter_map(|image| field.of(image)) {
            *counts.entry(value).or_default() += 1;
        }
        let mut counts: Vec<_> = counts.into_iter().collect();
        counts.sort_by_key(|(_, count)| Reverse(*count));
        let values = counts.into_iter().map(|(value, count)| Value {
            images: Some(count),
            ..Value::new(value, value)
        });
        values.collect()
    }
}

fn ranked<'a>(images: impl Iterator<Item = &'a Image>, typed: &str) -> Vec<&'a Image> {
    let typed = typed.to_lowercase();
    let words: Vec<&str> = typed.split_whitespace().collect();
    let mut found: Vec<(u8, &Image)> = images
        .filter_map(|image| rank(image, &words).map(|rank| (rank, image)))
        .collect();
    found.sort_by_key(|(rank, _)| Reverse(*rank));
    found.into_iter().map(|(_, image)| image).collect()
}

fn rank(image: &Image, words: &[&str]) -> Option<u8> {
    let Some(first) = words.first() else {
        return Some(0);
    };
    let name = image.name.to_lowercase();
    let text = format!("{name} {} {} {}", image.id, image.version, image.arch);
    if !words.iter().all(|word| text.contains(word)) {
        return None;
    }
    let exact = u8::from(name == *first || image.family == *first) * 4;
    let starts = u8::from(name.starts_with(first)) * 2;
    let common = u8::from(image.arch == "x86_64");
    let version = image.version.to_lowercase();
    let release = |word: &&str| version.split('.').next() == Some(*word) || version == **word;
    let version = u8::from(words.iter().any(release)) * 8;
    Some(version + exact + starts + common)
}
