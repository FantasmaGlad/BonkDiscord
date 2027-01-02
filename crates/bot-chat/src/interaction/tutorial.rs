// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_knowledge::Guide;

use crate::ask::Ask;
use crate::reply::Reply;
use crate::tutorials::{summary, title};

pub(super) fn search<'a>(ask: &'a Ask, typed: &str) -> impl Iterator<Item = &'a Guide> {
    let typed = typed.trim().to_lowercase();
    let guides = ask.bot.knowledge.guides.all().iter();
    guides.filter(move |guide| {
        let name = title(guide, ask.language).to_lowercase();
        guide.id.contains(&typed) || name.contains(&typed)
    })
}

pub(super) fn tutorial(ask: &Ask, typed: Option<&str>) -> Reply {
    let Some(typed) = typed else {
        return list(ask);
    };
    let guides = &ask.bot.knowledge.guides;
    let mut all = guides.all().iter();
    let exact = all.find(|guide| guide.id == typed);
    let Some(guide) = exact.or_else(|| search(ask, typed).next()) else {
        return ask.refuse("tutorial.none");
    };
    let (title, summary) = (title(guide, ask.language), summary(guide, ask.language));
    let link = guides.link(guide, ask.language.id());
    Reply::public(format!("**{title}**\n{summary}")).link(ask.text("tutorial.open"), &link)
}

fn list(ask: &Ask) -> Reply {
    let guides = &ask.bot.knowledge.guides;
    let language = ask.language.id();
    let lines = guides.all().iter().enumerate().map(|(at, guide)| {
        let (title, link) = (title(guide, ask.language), guides.link(guide, language));
        format!("\n{}. [{title}](<{link}>)", at + 1)
    });
    let shown = format!(
        "**{}**{}",
        ask.text("tutorial.title"),
        lines.collect::<String>()
    );
    Reply::public(shown).link(ask.text("tutorial.all"), &guides.index(language))
}
