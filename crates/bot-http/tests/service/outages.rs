// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_core::moment;
use bot_store::{Incident, Subscription};

use crate::support::Fault;
use crate::world::World;

#[tokio::test]
async fn a_long_outage_is_told_when_it_starts_and_when_it_ends() -> Result<(), Fault> {
    let (world, service) = World::open("outages").await?;
    let bot = &service.bot;
    let now = moment::now();
    bot.store.set_server_language(300, "fr");
    bot.store.save_subscription(
        Subscription {
            server: 300,
            channel: 60,
            topic: "incident".to_owned(),
            since: now - 7200,
            ..Subscription::default()
        },
        now,
    );
    let mut incident = Incident {
        component: "simulation".to_owned(),
        started: now / 60 - 5,
        ended: None,
    };
    bot.store.note_incident(incident.clone());
    bot.plan();
    assert_eq!(bot.store.waiting(), 0, "five minutes are no news");
    incident.started -= 10;
    bot.store.note_incident(incident.clone());
    bot.plan();
    bot.deliver(moment::now()).await;
    let calls = world.take();
    assert!(
        calls[0].1["content"]
            .as_str()
            .is_some_and(|c| c.contains("La simulation ne fonctionne plus")
                && c.contains("<https://example.org/incidents/>")),
        "{calls:?}"
    );
    incident.ended = Some(now / 60);
    bot.store.note_incident(incident);
    bot.plan();
    bot.deliver(moment::now()).await;
    let calls = world.take();
    assert!(
        calls[0].1["content"]
            .as_str()
            .is_some_and(|c| c.contains("fonctionne de nouveau")),
        "{calls:?}"
    );
    Ok(())
}

#[tokio::test]
async fn an_outage_of_nine_days_is_told_once() -> Result<(), Fault> {
    let (world, service) = World::open("nine-days").await?;
    let bot = &service.bot;
    let now = moment::now();
    let then = now - 9 * 86_400;
    bot.store.set_server_language(300, "en");
    let id = bot.store.save_subscription(
        Subscription {
            server: 300,
            channel: 60,
            topic: "incident".to_owned(),
            since: then - 7200,
            ..Subscription::default()
        },
        now,
    );
    let started = then / 60;
    bot.store.note_incident(Incident {
        component: "simulation".to_owned(),
        started,
        ended: None,
    });
    let event = format!("incident simulation {started} open");
    assert!(bot.store.enqueue(&event, id, then));
    bot.deliver(then).await;
    assert_eq!(world.names(), ["POST /channels/60/messages"]);
    bot.store.tidy(now / 60);
    bot.plan();
    bot.deliver(moment::now()).await;
    assert!(world.names().is_empty(), "told again");
    Ok(())
}
