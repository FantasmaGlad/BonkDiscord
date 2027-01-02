// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::BTreeSet;

use serde::Deserialize;

use crate::program::ReadError;

const MAIN: &str = "en";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Guide {
    pub id: String,
    pub title: String,
    pub summary: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Guides {
    site: String,
    guides: Vec<Guide>,
}

fn is_segment(id: &str) -> bool {
    let known = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    !id.is_empty() && id.chars().all(known)
}

impl Guides {
    pub fn parse(text: &str) -> Result<Self, ReadError> {
        let guides: Self = toml::from_str(text).map_err(ReadError::new)?;
        let mut seen = BTreeSet::new();
        for guide in &guides.guides {
            if !is_segment(&guide.id) || !seen.insert(&guide.id) {
                return Err(ReadError::new(format!("wrong guide: {:?}", guide.id)));
            }
        }
        if seen.is_empty() || !guides.site.starts_with("https://") || guides.site.ends_with('/') {
            return Err(ReadError::new("no guide, or no site"));
        }
        Ok(guides)
    }

    #[must_use]
    pub fn all(&self) -> &[Guide] {
        &self.guides
    }

    #[must_use]
    pub fn index(&self, language: &str) -> String {
        if language == MAIN {
            format!("{}/docs/", self.site)
        } else {
            format!("{}/{language}/docs/", self.site)
        }
    }

    #[must_use]
    pub fn link(&self, guide: &Guide, language: &str) -> String {
        format!("{}{}/", self.index(language), guide.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guide(id: &str) -> String {
        format!("[[guides]]\nid = \"{id}\"\ntitle = \"t\"\nsummary = \"s\"\n")
    }

    #[test]
    fn a_wrong_list_of_guides_is_refused() {
        let site = "site = \"https://example.org\"\n";
        let right = format!("{site}{}{}", guide("a"), guide("b-2"));
        assert!(Guides::parse(&right).is_ok_and(|guides| guides.all().len() == 2));
        for wrong in [
            site.to_owned() + "guides = []",
            format!("{site}{}{}", guide("a"), guide("a")),
            format!("{site}{}", guide("../a")),
            format!("{site}{}", guide("")),
            right.replace("https", "http"),
            right.replace("example.org", "example.org/"),
        ] {
            assert!(Guides::parse(&wrong).is_err(), "{wrong}");
        }
    }
}
