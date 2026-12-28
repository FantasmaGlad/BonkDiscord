// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use crate::support::{Fault, service};
use bot_store::Incident;

#[tokio::test]
async fn an_incident_of_the_feed_is_a_row_of_its_page() -> Result<(), Fault> {
    let service = service("incident-links").await?;
    for started in 1000..1030 {
        service.bot.store.note_incident(Incident {
            component: "github".to_owned(),
            started,
            ended: Some(started + 2),
        });
    }
    let (_, feed) = service.get("/incidents.atom").await?;
    let entries: Vec<&str> = feed.split("<entry>").skip(1).collect();
    assert_eq!(entries.len(), 30);
    for (entry, started) in entries.into_iter().zip((1000..1030).rev()) {
        let anchor = format!("github-{started}");
        let id = format!("<id>https://example.org/incidents#{anchor}</id>");
        assert!(entry.contains(&id), "{entry}");
        let link = entry.split("<link href=\"https://example.org").nth(1);
        let link = link.and_then(|rest| rest.split('"').next());
        let (path, fragment) = link.and_then(|l| l.split_once('#')).ok_or("no link")?;
        assert_eq!(fragment, anchor);
        let (_, page) = service.get(path).await?;
        assert!(page.contains(&format!("id=\"{anchor}\"")), "{path}");
    }
    Ok(())
}
