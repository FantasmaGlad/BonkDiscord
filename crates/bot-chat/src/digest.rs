// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt::Write as _;

use bot_catalog::{Change, ChangeKind};

use crate::text;

const ROOM: usize = 1500;

struct Line<'a> {
    kind: ChangeKind,
    title: &'a str,
    detail: String,
    images: Vec<&'a Change>,
}

fn detail(change: &Change) -> String {
    match (change.kind, &change.before, &change.after) {
        (ChangeKind::Version, Some(before), _) => format!(", after {before}"),
        (ChangeKind::Channel, Some(before), Some(after)) => {
            let plain = |channel: &str| channel.replace('_', " ");
            format!(", from {} to {}", plain(before), plain(after))
        }
        _ => String::new(),
    }
}

fn lines<'a>(changes: &[&'a Change]) -> Vec<Line<'a>> {
    let mut lines: Vec<Line<'a>> = Vec::new();
    for change in changes {
        let detail = detail(change);
        let same = |line: &&mut Line<'a>| {
            line.kind == change.kind && line.title == change.title && line.detail == detail
        };
        match lines.iter_mut().find(same) {
            Some(line) => line.images.push(change),
            None => lines.push(Line {
                kind: change.kind,
                title: &change.title,
                detail,
                images: vec![change],
            }),
        }
    }
    lines
}

fn write(line: &Line<'_>) -> String {
    let linked = |change: &&Change| {
        let arch = change.arch.as_deref()?;
        Some(match &change.url {
            Some(url) => format!("[{arch}](<{url}>)"),
            None => arch.to_owned(),
        })
    };
    let images: Vec<String> = line.images.iter().filter_map(linked).collect();
    let images = if images.is_empty() {
        String::new()
    } else {
        format!(": {}", images.join(", "))
    };
    format!("{}{images}{}", line.title, line.detail)
}

pub(crate) fn digest(changes: &[&Change], page: &str) -> String {
    let lines = lines(changes);
    let mut shown = String::new();
    let mut told = 0;
    for (kind, heading) in ChangeKind::ALL {
        let mut opened = false;
        for line in lines.iter().filter(|line| line.kind == kind) {
            let text = write(line);
            if shown.len() + text.len() + heading.len() > ROOM {
                break;
            }
            if !opened {
                let _ = writeln!(shown, "\n**{heading}**");
                opened = true;
            }
            let _ = writeln!(shown, "{text}");
            told += line.images.len();
        }
    }
    let left = changes.len() - told;
    if left > 0 {
        let _ = writeln!(shown, "\n{left} more on the page of this publication.");
    }
    let _ = write!(shown, "\n<{page}>");
    shown
}

pub(crate) fn hashes(changes: &[&Change]) -> Option<String> {
    let mut list = String::new();
    for change in changes {
        if change.kind.is_about_a_link() {
            continue;
        }
        if let (Some(hash), Some(url)) = (&change.sha256, &change.url) {
            let name = url.rsplit('/').next().unwrap_or_default();
            let _ = writeln!(list, "{hash}  {}", name.replace("%20", " "));
        }
    }
    (!list.is_empty()).then_some(list)
}

pub(crate) fn heading(sequence: u64) -> String {
    format!("**Catalog of {}**", crate::moment::stamp(sequence))
}

pub(crate) fn short(changes: &[&Change], page: &str, sequence: u64) -> String {
    let body = digest(changes, page);
    text::cut(&format!("{}\n{body}", heading(sequence)), 1900)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(kind: ChangeKind, title: &str, arch: &str) -> Change {
        let content = serde_json::json!({"kind": kind, "family": "fedora", "name": "Fedora", "title": title,
            "arch": arch, "before": "43", "after": "44", "sha256": "ab",
            "url": format!("https://example.org/f%20{arch}.iso")});
        serde_json::from_value(content).unwrap_or_else(|error| panic!("{error}"))
    }

    #[test]
    fn architectures_share_a_line_and_hashes_a_file() {
        let changes = [
            change(ChangeKind::Version, "Fedora 44", "x86_64"),
            change(ChangeKind::Version, "Fedora 44", "aarch64"),
            change(ChangeKind::LinkDown, "Fedora 42", "aarch64"),
        ];
        let changes: Vec<&Change> = changes.iter().collect();
        let shown = digest(&changes, "https://example.org/1");
        assert!(shown.contains(
            "**New versions**\nFedora 44: [x86_64](<https://example.org/f%20x86_64.iso>), [aarch64]"
        ));
        assert!(shown.contains(", after 43\n") && !shown.contains("more on the page"));
        assert_eq!(
            hashes(&changes).as_deref(),
            Some("ab  f x86_64.iso\nab  f aarch64.iso\n")
        );
        assert_eq!(hashes(&changes[2..]), None);
    }

    #[test]
    fn a_long_publication_is_counted_not_cut() {
        let changes: Vec<Change> = (0..100)
            .map(|n| change(ChangeKind::Version, &format!("System {n}"), "x86_64"))
            .collect();
        let changes: Vec<&Change> = changes.iter().collect();
        let shown = short(&changes, "https://example.org/1", 0);
        assert!(shown.len() < 1900 && shown.contains(" more on the page of this publication."));
        assert!(shown.ends_with("<https://example.org/1>"));
    }
}
