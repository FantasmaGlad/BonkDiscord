// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::catalog::Catalog;
use crate::image::Image;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    SystemAdded,
    SystemRemoved,
    Version,
    Hash,
    Address,
    Channel,
    Added,
    Removed,
    LinkDown,
    LinkBack,
}

impl ChangeKind {
    pub const ALL: [(Self, &'static str); 10] = [
        (Self::SystemAdded, "New systems"),
        (Self::SystemRemoved, "Systems removed"),
        (Self::Version, "New versions"),
        (
            Self::Hash,
            "Files replaced by their publisher, same version",
        ),
        (Self::Address, "Links moved"),
        (Self::Channel, "Support changed"),
        (Self::Added, "New images"),
        (Self::Removed, "Images removed"),
        (Self::LinkDown, "Links that stopped answering"),
        (Self::LinkBack, "Links that answer again"),
    ];

    #[must_use]
    pub fn is_about_a_link(self) -> bool {
        matches!(self, Self::LinkDown | Self::LinkBack)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub kind: ChangeKind,
    pub family: String,
    pub name: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was_sha256: Option<String>,
}

impl Change {
    fn of_image(kind: ChangeKind, image: &Image) -> Self {
        let download = image.download.as_ref();
        Self {
            kind,
            family: image.family.clone(),
            name: image.name.clone(),
            title: image.title(),
            arch: Some(image.arch.clone()),
            image: Some(image.id.clone()),
            before: None,
            after: None,
            url: download.map(|download| download.url.clone()),
            file: image.file_name(),
            sha256: download.map(|download| download.sha256.clone()),
            was_sha256: None,
        }
    }

    fn of_system(kind: ChangeKind, family: &str, name: &str) -> Self {
        Self {
            kind,
            family: family.to_owned(),
            name: name.to_owned(),
            title: name.to_owned(),
            arch: None,
            image: None,
            before: None,
            after: None,
            url: None,
            file: None,
            sha256: None,
            was_sha256: None,
        }
    }

    fn from(mut self, before: &str, after: &str) -> Self {
        self.before = Some(before.to_owned());
        self.after = Some(after.to_owned());
        self
    }

    fn instead_of(mut self, image: &Image) -> Self {
        self.was_sha256 = image.download.as_ref().map(|d| d.sha256.clone());
        self
    }

    pub(crate) fn former_title(&self) -> String {
        let arch = self.arch.as_deref().unwrap_or_default();
        match (self.kind, &self.before, &self.after) {
            (ChangeKind::Version, Some(before), Some(after)) => {
                format!("{} {arch}", self.title.replacen(after, before, 1))
            }
            _ => format!("{} {arch}", self.title),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Publication {
    pub sequence: u64,
    pub changes: Vec<Change>,
}

#[must_use]
pub fn changes(old: &Catalog, new: &Catalog) -> Vec<Change> {
    let before: HashMap<&str, &Image> = old.images().iter().map(|i| (i.id.as_str(), i)).collect();
    let mut found = systems(old, new);
    let mut replaced: HashSet<&str> = HashSet::new();
    for image in new.images() {
        match before.get(image.id.as_str()) {
            Some(was) => found.extend(evolution(was, image)),
            None if old.families().iter().any(|f| f.id == image.family) => {
                let (change, was) = arrival(old, image);
                replaced.extend(was);
                found.push(change);
            }
            None => {}
        }
    }
    found.extend(departures(old, new, &replaced));
    found.sort_by(|a, b| (a.kind, &a.family).cmp(&(b.kind, &b.family)));
    found
}

fn systems(old: &Catalog, new: &Catalog) -> Vec<Change> {
    let missing = |from: &Catalog, to: &Catalog, kind| {
        let known: HashSet<String> = to.families().iter().map(|f| f.id.clone()).collect();
        let gone = from.families().iter().filter(|f| !known.contains(&f.id));
        gone.map(|f| Change::of_system(kind, &f.id, &f.name))
            .collect::<Vec<_>>()
    };
    let mut found = missing(new, old, ChangeKind::SystemAdded);
    found.extend(missing(old, new, ChangeKind::SystemRemoved));
    found
}

fn evolution(was: &Image, is: &Image) -> Vec<Change> {
    let mut found = Vec::new();
    let link = |image: &Image| {
        image
            .download
            .as_ref()
            .map(|d| (d.url.clone(), d.sha256.clone()))
    };
    let content = match (link(was), link(is)) {
        _ if was.version != is.version => {
            let change = Change::of_image(ChangeKind::Version, is);
            Some(change.from(&was.version, &is.version))
        }
        (Some((_, old)), Some((_, new))) if old != new => {
            Some(Change::of_image(ChangeKind::Hash, is))
        }
        (Some((old, _)), Some((new, _))) if old != new => {
            Some(Change::of_image(ChangeKind::Address, is).from(&old, &new))
        }
        _ => None,
    };
    found.extend(content.map(|change| change.instead_of(was)));
    if was.channel != is.channel {
        let change = Change::of_image(ChangeKind::Channel, is);
        found.push(change.from(&was.channel, &is.channel));
    }
    match (was.is_stale(), is.is_stale()) {
        (false, true) => found.push(Change::of_image(ChangeKind::LinkDown, is)),
        (true, false) => found.push(Change::of_image(ChangeKind::LinkBack, is)),
        _ => {}
    }
    found
}

fn arrival<'a>(old: &'a Catalog, image: &Image) -> (Change, Option<&'a str>) {
    let mut slot = old.images().iter().filter(|was| was.slot() == image.slot());
    let latest = slot.next();
    let known = latest.is_some_and(|was| was.version == image.version)
        || slot.any(|was| was.version == image.version);
    match latest {
        Some(was) if !known && image.is_supported() => {
            let change = Change::of_image(ChangeKind::Version, image);
            let change = change.from(&was.version, &image.version).instead_of(was);
            (change, Some(&was.id))
        }
        _ => (Change::of_image(ChangeKind::Added, image), None),
    }
}

fn departures(old: &Catalog, new: &Catalog, replaced: &HashSet<&str>) -> Vec<Change> {
    let images: HashSet<&str> = new.images().iter().map(|i| i.id.as_str()).collect();
    let families: HashSet<&str> = new.families().iter().map(|f| f.id.as_str()).collect();
    let gone = old.images().iter().filter(|image| {
        families.contains(image.family.as_str())
            && !images.contains(image.id.as_str())
            && !replaced.contains(image.id.as_str())
    });
    let removed = gone.map(|image| {
        let mut change = Change::of_image(ChangeKind::Removed, image).instead_of(image);
        change.sha256 = None;
        change
    });
    removed.collect()
}
