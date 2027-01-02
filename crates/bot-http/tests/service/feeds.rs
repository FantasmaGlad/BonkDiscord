// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_core::moment;
use bot_store::Incident;

use crate::shelf::two_publications;
use crate::support::{Fault, service};

#[tokio::test]
async fn an_incident_of_the_feed_links_the_list_with_its_anchor() -> Result<(), Fault> {
    let service = service("incident-links").await?;
    for started in 1000..1030 {
        service.bot.store.note_incident(Incident {
            component: "github".to_owned(),
            started,
            ended: Some(started + 90),
        });
    }
    let (_, feed) = service.get("/incidents.atom").await?;
    for expected in [
        "<id>https://example.org/incidents.atom</id>",
        "<link rel=\"self\" href=\"https://bot.example.org/incidents.atom\"/>",
        "<link href=\"https://example.org/incidents/\"/>",
    ] {
        assert!(feed.contains(expected), "{expected}: {feed}");
    }
    let entries: Vec<&str> = feed.split("<entry>").skip(1).collect();
    assert_eq!(entries.len(), 30);
    for (entry, started) in entries.into_iter().zip((1000..1030).rev()) {
        for expected in [
            format!("<id>https://example.org/incidents#github-{started}</id>"),
            format!("<link href=\"https://example.org/incidents/#github-{started}\"/>"),
            "<title>GitHub: 1970-01-01".to_owned(),
            "Duration: 1 h 30 min.".to_owned(),
        ] {
            assert!(entry.contains(&expected), "{expected}: {entry}");
        }
    }
    Ok(())
}

#[tokio::test]
async fn a_publication_of_the_feed_leads_to_the_catalog() -> Result<(), Fault> {
    let service = service("publication-links").await?;
    let (first, second) = two_publications();
    service.bot.take_catalog(first)?;
    service.bot.take_catalog(second)?;
    let sequence = service.bot.knowledge.catalog().sequence();
    let (_, feed) = service.get("/catalog.atom").await?;
    for expected in [
        "<id>https://example.org/catalog.atom</id>".to_owned(),
        "<link rel=\"self\" href=\"https://bot.example.org/catalog.atom\"/>".to_owned(),
        "<link href=\"https://example.org/catalog/\"/>".to_owned(),
        format!("<id>https://example.org/catalog/{sequence}</id>"),
        format!("<link href=\"https://example.org/catalog/?at={sequence}\"/>"),
        format!("<updated>{}</updated>", moment::iso(sequence)),
        "New versions: fedora 44 x86_64".to_owned(),
    ] {
        assert!(feed.contains(&expected), "{expected}: {feed}");
    }
    Ok(())
}

#[tokio::test]
async fn an_empty_feed_is_as_old_as_the_service() -> Result<(), Fault> {
    let service = service("empty-feed").await?;
    let year = moment::iso(moment::now())[..4].to_owned();
    let (_, feed) = service.get("/incidents.atom").await?;
    assert!(feed.contains(&format!("<updated>{year}")), "{feed}");
    Ok(())
}
