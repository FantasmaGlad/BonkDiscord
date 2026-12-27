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
    Offered,
    Withdrawn,
    LinkDown,
    LinkBack,
}

impl ChangeKind {
    pub const ALL: [Self; 12] = [
        Self::SystemAdded,
        Self::SystemRemoved,
        Self::Version,
        Self::Hash,
        Self::Address,
        Self::Channel,
        Self::Added,
        Self::Removed,
        Self::Offered,
        Self::Withdrawn,
        Self::LinkDown,
        Self::LinkBack,
    ];

    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::SystemAdded => "system_added",
            Self::SystemRemoved => "system_removed",
            Self::Version => "version",
            Self::Hash => "hash",
            Self::Address => "address",
            Self::Channel => "channel",
            Self::Added => "added",
            Self::Removed => "removed",
            Self::Offered => "offered",
            Self::Withdrawn => "withdrawn",
            Self::LinkDown => "link_down",
            Self::LinkBack => "link_back",
        }
    }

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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub former: Vec<String>,
}

fn hash(image: &Image) -> Option<String> {
    image
        .download
        .as_ref()
        .map(|download| download.sha256.clone())
}

impl Change {
    pub(crate) fn of_image(kind: ChangeKind, image: &Image) -> Self {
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
            sha256: hash(image),
            was_sha256: None,
            former: Vec::new(),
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
            former: Vec::new(),
        }
    }

    fn from(mut self, before: &str, after: &str) -> Self {
        self.before = Some(before.to_owned());
        self.after = Some(after.to_owned());
        self
    }

    fn instead_of(mut self, image: &Image) -> Self {
        self.was_sha256 = hash(image).filter(|was| Some(was) != self.sha256.as_ref());
        self
    }

    pub(crate) fn former_title(&self) -> String {
        let arch = self.arch.as_deref().unwrap_or_default();
        match (self.kind, &self.before, &self.after) {
            (ChangeKind::Version, Some(before), Some(after)) => {
                format!("{} {arch}", self.title.replacen(after, before, 1))
            }
            _ => format!("{} {arch}", self.title).trim_end().to_owned(),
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
    let after: HashSet<&str> = new.images().iter().map(|i| i.id.as_str()).collect();
    let mut found = systems(old, new);
    let mut replaced: HashSet<&str> = HashSet::new();
    for image in new.images() {
        match before.get(image.id.as_str()) {
            Some(was) => found.extend(evolution(was, image)),
            None if old.families().iter().any(|f| f.id == image.family) => {
                let (change, was) = arrival(old, image, |was| {
                    after.contains(was.id.as_str()) || replaced.contains(was.id.as_str())
                });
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

fn missing(from: &Catalog, to: &Catalog, kind: ChangeKind) -> Vec<Change> {
    let known: HashSet<&str> = to.families().iter().map(|f| f.id.as_str()).collect();
    let gone = from.families().iter();
    gone.filter(|family| !known.contains(family.id.as_str()))
        .map(|family| Change::of_system(kind, &family.id, &family.name))
        .collect()
}

fn systems(old: &Catalog, new: &Catalog) -> Vec<Change> {
    let mut found = missing(old, new, ChangeKind::SystemRemoved);
    for change in &mut found {
        let own = old.images().iter().filter(|i| i.family == change.family);
        change.former = own.filter_map(hash).collect();
    }
    found.extend(missing(new, old, ChangeKind::SystemAdded));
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
        (Some(_), None) => Some(Change::of_image(ChangeKind::Withdrawn, is)),
        (None, Some(_)) => Some(Change::of_image(ChangeKind::Offered, is)),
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

fn arrival<'a>(
    old: &'a Catalog,
    image: &Image,
    stays: impl Fn(&Image) -> bool,
) -> (Change, Option<&'a str>) {
    let slot = old.images().iter().filter(|was| was.slot() == image.slot());
    let slot: Vec<&Image> = slot.collect();
    let known = slot.iter().any(|was| was.version == image.version);
    let left = slot.iter().filter(|was| !stays(was));
    let left = left.max_by_key(|was| &was.released);
    let latest = left.or_else(|| slot.iter().max_by_key(|was| &was.released));
    match latest {
        Some(was) if !known && image.is_supported() && image.released >= was.released => {
            let change = Change::of_image(ChangeKind::Version, image);
            let change = change.from(&was.version, &image.version);
            match left {
                Some(_) => (change.instead_of(was), Some(&was.id)),
                None => (change, None),
            }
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
