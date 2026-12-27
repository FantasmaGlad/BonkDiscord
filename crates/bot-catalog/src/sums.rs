// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use crate::catalog::Catalog;
use crate::change::Publication;
use crate::image::Image;

const DIGITS: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sum {
    pub sha256: String,
    pub name: Option<String>,
}

#[derive(Debug, PartialEq)]
pub enum Verdict<'a> {
    Official(&'a Image),
    Former { title: String, sequence: u64 },
    Different(&'a Image),
    Unknown,
}

#[must_use]
pub fn sums(text: &str) -> Vec<Sum> {
    let mut found: Vec<Sum> = Vec::new();
    for line in text.lines() {
        for sum in on_line(line) {
            if found.iter().all(|known| known.sha256 != sum.sha256) {
                found.push(sum);
            }
        }
    }
    found
}

fn on_line(line: &str) -> Vec<Sum> {
    let digits = |word: &&str| word.len() == DIGITS && word.bytes().all(|b| b.is_ascii_hexdigit());
    let hashes: Vec<&str> = line
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(digits)
        .collect();
    let name = match hashes[..] {
        [hash] => name(line, hash),
        _ => None,
    };
    let sums = hashes.into_iter().map(|hash| Sum {
        sha256: hash.to_ascii_lowercase(),
        name: name.clone(),
    });
    sums.collect()
}

fn name(line: &str, hash: &str) -> Option<String> {
    let line = line.trim();
    let name = match line.strip_prefix("SHA256 (") {
        Some(rest) => rest.split_once(") = ")?.0,
        None => line
            .strip_prefix(hash)?
            .trim_start()
            .trim_start_matches('*'),
    };
    let name = name.rsplit('/').next()?.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

impl Catalog {
    #[must_use]
    pub fn verify(&self, sum: &Sum, history: &[Publication]) -> Verdict<'_> {
        if let Some(image) = self.by_hash(&sum.sha256) {
            return Verdict::Official(image);
        }
        for publication in history {
            let was = |hash: &Option<String>| hash.as_deref() == Some(sum.sha256.as_str());
            let mut changes = publication.changes.iter();
            if let Some(change) = changes.find(|change| was(&change.was_sha256)) {
                return Verdict::Former {
                    title: change.former_title(),
                    sequence: publication.sequence,
                };
            }
        }
        let named = sum.name.as_deref().and_then(|name| self.by_file_name(name));
        named.map_or(Verdict::Unknown, Verdict::Different)
    }
}
