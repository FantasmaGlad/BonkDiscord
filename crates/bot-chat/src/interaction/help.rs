// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt::Write as _;

use crate::ask::Ask;
use crate::reply::Reply;
use crate::text;

pub(super) fn help(ask: &Ask) -> Reply {
    let bot = &ask.bot;
    let mut shown = format!("**{}**\n", ask.text("help.title"));
    let machines = bot.simulator.machines();
    for command in crate::listing(machines, &bot.knowledge.setup, &bot.settings) {
        let summary = ask.text(&format!("command.{}", command.name));
        let _ = writeln!(shown, "`/{}` {summary}.", command.name);
    }
    let default = &bot.settings.default_machine;
    let other = machines.all().iter().find(|known| known.id != *default);
    let mut examples = "@Bonk list --all".to_owned();
    if let Some(other) = other {
        let _ = write!(examples, "\n@Bonk {} list --all", other.id);
    }
    let _ = write!(
        shown,
        "\n{}\n{}\n{}",
        ask.text("help.mention"),
        text::code_block("text", &examples),
        ask.text("help.menu")
    );
    let page = format!("{}/cli", bot.settings.site);
    Reply::private(shown).link(ask.text("help.link"), &page)
}
