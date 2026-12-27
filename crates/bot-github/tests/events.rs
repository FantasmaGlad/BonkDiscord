// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::error::Error;

use bot_github::{Event, Kind};

type Checked = Result<(), Box<dyn Error>>;

fn payload(action: &str, author: &str, private: bool) -> String {
    format!(
        r#"{{"action":"{action}","repository":{{"name":"Bonk","private":{private}}},"issue":{{"number":7,"title":"Keep awake",
        "body":null,"html_url":"https://github.com/x/Bonk/issues/7","user":{{"login":"ada","type":"{author}"}},
        "labels":[{{"name":"help wanted"}}],"state":"open"}}}}"#
    )
}

#[test]
fn an_issue_of_a_person_is_followed() -> Checked {
    let event = Event::parse("issues", payload("opened", "User", false).as_bytes())?;
    let Event::Topic(topic) = event else {
        return Err("not a topic".into());
    };
    assert_eq!((topic.key.number, topic.kind), (7, Kind::Issue));
    assert_eq!(topic.labels, ["help wanted"]);
    assert!(topic.open && !topic.merged);
    Ok(())
}

#[test]
fn robots_private_repositories_and_other_events_are_ignored() -> Checked {
    for (name, body) in [
        ("issues", payload("opened", "Bot", false)),
        ("issues", payload("opened", "User", true)),
        ("issues", payload("pinned", "User", false)),
        ("ping", "not even json".to_owned()),
    ] {
        assert_eq!(
            Event::parse(name, body.as_bytes())?,
            Event::Ignored,
            "{name}"
        );
    }
    assert!(Event::parse("issues", b"{").is_err());
    Ok(())
}

#[test]
fn a_published_release_is_reported() -> Checked {
    let body = br#"{"action":"published","repository":{"name":"Bonk"},"release":{"tag_name":"v1.0.0","html_url":"https://x"}}"#;
    assert!(
        matches!(Event::parse("release", body)?, Event::Released { release, .. } if release.tag_name == "v1.0.0")
    );
    Ok(())
}
