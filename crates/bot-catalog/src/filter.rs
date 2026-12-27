// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::cmp::Reverse;
use std::fmt;

use crate::catalog::Catalog;
use crate::change::{Change, ChangeKind};
use crate::image::Image;
use crate::query::Field;

const ANY: &str = "*";
const ALIASES: [(&str, &str); 7] = [
    ("arm64", "aarch64"),
    ("amd64", "x86_64"),
    ("x64", "x86_64"),
    ("x86-64", "x86_64"),
    ("x86", "i686"),
    ("i386", "i686"),
    ("riscv", "riscv64"),
];

#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Filter {
    pub system: Option<String>,
    pub arch: Option<String>,
}

impl fmt::Display for Filter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.system.as_deref().unwrap_or(ANY))?;
        match &self.arch {
            Some(arch) => write!(f, "/{arch}"),
            None => Ok(()),
        }
    }
}

impl Filter {
    #[must_use]
    pub fn concerns(&self, change: &Change) -> bool {
        let system = self.system.as_ref();
        let arch = match (&self.arch, &change.arch) {
            (Some(wanted), Some(found)) => wanted == found,
            _ => true,
        };
        arch && system.is_none_or(|system| *system == change.family)
    }

    #[must_use]
    pub fn decode(text: &str) -> Vec<Self> {
        let parts = text.split(',').filter(|part| !part.is_empty());
        parts
            .map(|part| {
                let (system, arch) = match part.split_once('/') {
                    Some((system, arch)) => (system, Some(arch.to_owned())),
                    None => (part, None),
                };
                let system = (system != ANY).then(|| system.to_owned());
                Self { system, arch }
            })
            .collect()
    }

    #[must_use]
    pub fn encode(filters: &[Self]) -> String {
        let parts: Vec<String> = filters.iter().map(Self::to_string).collect();
        parts.join(",")
    }
}

fn squeezed(text: &str) -> String {
    let kept = text.chars().filter(|c| c.is_alphanumeric());
    kept.flat_map(char::to_lowercase).collect()
}

impl Catalog {
    #[must_use]
    pub fn filters(&self, typed: &str) -> (Vec<Filter>, Vec<String>) {
        let parts = typed.split([',', ';', '\n']).map(str::trim);
        let parts = parts.filter(|part| !part.is_empty());
        let (mut found, mut unknown) = (Vec::new(), Vec::new());
        for part in parts {
            match self.filter(part) {
                Some(filter) if found.contains(&filter) => {}
                Some(filter) => found.push(filter),
                None => unknown.push(part.to_owned()),
            }
        }
        (found, unknown)
    }

    #[must_use]
    pub fn example(&self, filters: &[Filter], limit: usize) -> Vec<Change> {
        let newest = |image: &&Image| Reverse(image.released.clone());
        let mut images: Vec<&Image> = self.images().iter().filter(|i| i.is_supported()).collect();
        images.sort_by_key(newest);
        let changes = images
            .into_iter()
            .map(|i| Change::of_image(ChangeKind::Version, i));
        let wanted =
            changes.filter(|c| filters.is_empty() || filters.iter().any(|f| f.concerns(c)));
        wanted.take(limit).collect()
    }

    fn filter(&self, part: &str) -> Option<Filter> {
        if let Some(system) = self.system(part) {
            let system = Some(system);
            return Some(Filter { system, arch: None });
        }
        if let Some(arch) = self.arch(part) {
            let arch = Some(arch);
            return Some(Filter { system: None, arch });
        }
        let (system, arch) = part.rsplit_once(char::is_whitespace)?;
        let (system, arch) = (self.system(system)?, self.arch(arch)?);
        self.has(&system, &arch).then_some(Filter {
            system: Some(system),
            arch: Some(arch),
        })
    }

    fn system(&self, typed: &str) -> Option<String> {
        let typed = squeezed(typed);
        let mut known = self.families().iter();
        let found = known.find(|f| squeezed(&f.id) == typed || squeezed(&f.name) == typed);
        found.map(|family| family.id.clone())
    }

    fn arch(&self, typed: &str) -> Option<String> {
        let typed = typed.to_lowercase();
        let known = ALIASES.iter().find(|(alias, _)| *alias == typed);
        let typed = known.map_or(typed.as_str(), |(_, arch)| arch);
        let mut known = self.values(Field::Arch, "").into_iter();
        known.find(|arch| arch.id == typed).map(|arch| arch.id)
    }
}
