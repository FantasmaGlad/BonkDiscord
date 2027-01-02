// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::BTreeMap;
use std::fmt::Write as _;

use axum::extract::State;
use axum::http::header;
use axum::response::IntoResponse;
use bot_catalog::{ChangeKind, Publication};
use bot_core::{Component, moment};
use bot_store::Incident;
use bot_text::Language;

use crate::{Service, Shared};

const ENTRIES: usize = 30;

fn escape(text: &str) -> String {
    let mut safe = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => safe.push_str("&amp;"),
            '<' => safe.push_str("&lt;"),
            '>' => safe.push_str("&gt;"),
            '"' => safe.push_str("&quot;"),
            '\'' => safe.push_str("&#39;"),
            c => safe.push(c),
        }
    }
    safe
}

fn heading(kind: ChangeKind) -> &'static str {
    Language::ENGLISH.text(&format!("change.{}", kind.id()))
}

fn outline(publication: &Publication) -> String {
    let mut counts: BTreeMap<ChangeKind, usize> = BTreeMap::new();
    for change in &publication.changes {
        *counts.entry(change.kind).or_default() += 1;
    }
    let parts: Vec<String> = counts
        .into_iter()
        .map(|(kind, count)| format!("{}: {count}", heading(kind)))
        .collect();
    parts.join("; ")
}

fn lasted(incident: &Incident) -> String {
    let Some(ended) = incident.ended else {
        return "still open".to_owned();
    };
    let minutes = ended.saturating_sub(incident.started);
    match (minutes / 60, minutes % 60) {
        (0, minutes) => format!("{minutes} min"),
        (hours, minutes) => format!("{hours} h {minutes} min"),
    }
}

struct Feed {
    name: &'static str,
    path: &'static str,
    page: String,
    entries: Vec<Entry>,
}

struct Entry {
    id: String,
    page: String,
    title: String,
    updated: u64,
    text: String,
}

impl Feed {
    fn write(&self, service: &Service) -> impl IntoResponse + use<> {
        let settings = &service.bot.settings;
        let (site, address) = (&settings.site, settings.address());
        let Self { name, path, .. } = self;
        let latest = self.entries.first().map(|entry| entry.updated);
        let updated = latest.unwrap_or_else(|| service.running_since());
        let mut feed = format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<feed xmlns=\"http://www.w3.org/2005/Atom\">\n<id>{site}{path}</id>\n<title>{name}</title>\n<updated>{}</updated>\n<author><name>Bonk</name></author>\n<link rel=\"self\" href=\"{address}{path}\"/>\n<link href=\"{}\"/>\n",
            moment::iso(updated),
            escape(&self.page)
        );
        for entry in &self.entries {
            let _ = writeln!(
                feed,
                "<entry><id>{site}{}</id><title>{}</title><updated>{}</updated><link href=\"{}\"/><content type=\"text\">{}</content></entry>",
                escape(&entry.id),
                escape(&entry.title),
                moment::iso(entry.updated),
                escape(&entry.page),
                escape(&entry.text)
            );
        }
        feed.push_str("</feed>\n");
        let kind = (header::CONTENT_TYPE, "application/atom+xml; charset=utf-8");
        ([kind, (header::CACHE_CONTROL, "public, max-age=300")], feed)
    }
}

pub(crate) async fn catalog(State(service): Shared) -> impl IntoResponse {
    let settings = &service.bot.settings;
    let entry = |publication: &Publication| {
        let sequence = publication.sequence;
        let mut text = outline(publication);
        for change in &publication.changes {
            let arch = change.arch.as_deref().unwrap_or_default();
            let _ = write!(text, "\n{}: {} {arch}", heading(change.kind), change.title);
        }
        Entry {
            id: format!("/catalog/{sequence}"),
            page: settings.publication_page(sequence),
            title: format!("Catalog of {}", moment::stamp(sequence)),
            updated: sequence,
            text,
        }
    };
    let history = service.bot.knowledge.history();
    let latest = history.iter().rev().take(ENTRIES);
    let feed = Feed {
        name: "Bonk catalog changes",
        path: "/catalog.atom",
        page: settings.page("catalog"),
        entries: latest.map(entry).collect(),
    };
    feed.write(&service)
}

pub(crate) async fn incidents(State(service): Shared) -> impl IntoResponse {
    let page = service.bot.settings.page("incidents");
    let entry = |incident: &Incident| {
        let (component, started) = (&incident.component, incident.started);
        Entry {
            id: format!("/incidents#{component}-{started}"),
            page: format!("{page}#{component}-{started}"),
            title: format!(
                "{}: {}",
                Component::title(component),
                moment::stamp(started * 60)
            ),
            updated: incident.ended.unwrap_or(started) * 60,
            text: format!("Duration: {}.", lasted(incident)),
        }
    };
    let incidents = service.latest_incidents();
    let entries = incidents.iter().take(ENTRIES).map(entry).collect();
    let feed = Feed {
        name: "Bonk on Discord, incidents",
        path: "/incidents.atom",
        page: page.clone(),
        entries,
    };
    feed.write(&service)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup_is_escaped() {
        assert_eq!(
            escape(r#"<a b="c">'&"#),
            "&lt;a b=&quot;c&quot;&gt;&#39;&amp;"
        );
    }
}
