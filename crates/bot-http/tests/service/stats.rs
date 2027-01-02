// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_core::moment;
use serde_json::{Value, json};
use twilight_model::id::Id;

use crate::shelf::two_publications;
use crate::support::{Fault, command, service, text};

#[tokio::test]
async fn the_numbers_are_those_of_the_api() -> Result<(), Fault> {
    let service = service("stats").await?;
    let bot = &service.bot;
    let early = service.interact(&command(1, "stats", &[])).await?;
    assert!(
        text(&early).contains("Images in the catalog: no data"),
        "{early}"
    );
    bot.meet(&[Id::new(200), Id::new(300)]).await;
    bot.take_catalog(two_publications().0)?;
    let (hour, minute) = (moment::hour_now(), moment::now() / 60);
    for _ in 0..40 {
        bot.store.count("run", hour);
    }
    bot.store.beat(minute - 9, true);
    bot.store.beat(minute, true);
    let english = service.interact(&command(1, "stats", &[])).await?;
    let mut asked = command(1, "stats", &[]);
    asked["locale"] = json!("fr");
    let french = service.interact(&asked).await?;
    let (_, state) = service.get("/api").await?;
    let state: Value = serde_json::from_str(&state)?;
    assert_eq!(state["commands_all_time"], 43);
    let share = state["availability_hundredths_of_percent"].as_u64();
    let share = share.ok_or("no availability")?;
    let (whole, rest) = (share / 100, share % 100);
    let day = state["commands_since"].as_str().ok_or("no day")?;
    for line in [
        "Servers: 2".to_owned(),
        format!("Commands: 42, since {day}"),
        format!("Availability over 30 days: {whole}.{rest:02} %"),
        format!("Images in the catalog: {}", state["catalog"]["images"]),
    ] {
        assert!(text(&english).contains(&line), "{line}: {english}");
    }
    assert!(text(&french).contains("Commandes : 43"), "{french}");
    assert!(text(&french).contains(&format!("{whole},{rest:02} %")));
    let link = &english["data"]["components"][0]["components"][0]["url"];
    assert_eq!(link, "https://example.org/");
    for personal in ["ada", "<@", "200", "300"] {
        assert!(!text(&english).contains(personal), "{personal}");
    }
    Ok(())
}
