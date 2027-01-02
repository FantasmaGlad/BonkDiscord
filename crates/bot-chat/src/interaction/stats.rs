// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_core::moment;

use crate::ask::Ask;
use crate::reply::Reply;

pub(super) fn stats(ask: &Ask) -> Reply {
    let bot = &ask.bot;
    let (usage, catalog) = (bot.store.usage(), bot.knowledge.catalog());
    let unknown = || ask.text("stats.unknown").to_owned();
    let since = usage.since().map(|hour| moment::day(hour * 3600));
    let share = bot.store.health().availability(moment::now() / 60);
    let share = share.map(|share| {
        let point = ask.text("format.point");
        format!("{}{point}{:02}", share / 100, share % 100)
    });
    let images = catalog.is_loaded().then(|| catalog.images().len());
    let images = images.map(|images| images.to_string());
    let lines = [
        format!("**{}**", ask.text("stats.title")),
        ask.fill("stats.servers", &[("n", &bot.servers())]),
        ask.fill(
            "stats.commands",
            &[
                ("n", &usage.all_time()),
                ("since", &since.unwrap_or_else(unknown)),
            ],
        ),
        ask.fill(
            "stats.availability",
            &[("share", &share.unwrap_or_else(unknown))],
        ),
        ask.fill("stats.images", &[("n", &images.unwrap_or_else(unknown))]),
    ];
    let page = format!("{}/", bot.settings.site);
    Reply::public(lines.join("\n")).link(ask.text("stats.link"), &page)
}
