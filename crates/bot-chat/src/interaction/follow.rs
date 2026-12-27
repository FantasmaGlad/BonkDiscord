// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt::Write as _;

use bot_store::Follow;

use super::options::Options;
use crate::ask::Ask;
use crate::reply::Reply;

const MAX_FOLLOWS: usize = 20;

pub(super) fn slash(ask: &Ask, options: &Options<'_>) -> Reply {
    let Some(typed) = options.text("system") else {
        return list(ask);
    };
    let catalog = ask.bot.knowledge.catalog();
    if catalog.images().is_empty() {
        return ask.refuse("catalog_missing");
    }
    let Some(family) = catalog.family(typed) else {
        return ask.refuse("follow.unknown");
    };
    let arch = options.text("arch").map(str::to_lowercase);
    if let Some(arch) = arch.as_ref().filter(|arch| !catalog.has(&family.id, arch)) {
        let values: [(&str, &dyn std::fmt::Display); 2] =
            [("system", &family.name), ("arch", arch)];
        return Reply::private(ask.fill("follow.no_arch", &values));
    }
    let follow = Follow {
        member: ask.member,
        system: family.id.clone(),
        arch,
    };
    let store = &ask.bot.store;
    let own = store.followed_by(ask.member);
    if own.len() >= MAX_FOLLOWS && !own.contains(&follow) {
        return Reply::private(ask.fill("follow.limit", &[("limit", &MAX_FOLLOWS)]));
    }
    store.follow(&follow);
    let told = store.told(ask.member).max(catalog.sequence());
    store.mark_told(ask.member, told);
    store.speak(ask.member, ask.language.id());
    let name = match &follow.arch {
        Some(arch) => ask.fill("follow.on", &[("system", &family.name), ("arch", arch)]),
        None => family.name.clone(),
    };
    Reply::private(ask.fill("follow.done", &[("system", &name)]))
}

fn list(ask: &Ask) -> Reply {
    let own = ask.bot.store.followed_by(ask.member);
    if own.is_empty() {
        return ask.refuse("follow.none");
    }
    let mut shown = format!("**{}**\n", ask.text("follow.title"));
    for follow in own {
        let arch = follow.arch.as_deref().unwrap_or(ask.text("follow.every"));
        let _ = writeln!(shown, "{}, {arch}", name(ask, &follow.system));
    }
    Reply::private(shown).action(ask.text("follow.stop_all"), "unfollow:".to_owned())
}

fn name(ask: &Ask, system: &str) -> String {
    let catalog = ask.bot.knowledge.catalog();
    let family = catalog.family(system);
    family.map_or_else(|| system.to_owned(), |family| family.name.clone())
}

pub(super) fn stop(ask: &Ask, typed: Option<&str>) -> Reply {
    let system = typed.filter(|typed| !typed.is_empty());
    let catalog = ask.bot.knowledge.catalog();
    let id = system.map(|typed| catalog.family(typed).map_or(typed, |family| &family.id));
    let about = |key: &str, id: &str| Reply::private(ask.fill(key, &[("system", &name(ask, id))]));
    match (ask.bot.store.unfollow(ask.member, id), id) {
        (0, Some(id)) => about("follow.not", id),
        (0, None) => ask.refuse("follow.nothing"),
        (_, Some(id)) => about("follow.stopped", id),
        (_, None) => ask.refuse("follow.erased"),
    }
}
