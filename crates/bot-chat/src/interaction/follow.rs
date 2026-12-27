// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt::Write as _;

use bot_store::Follow;

use super::image::NOT_LOADED;
use super::options::Options;
use crate::bot::Bot;
use crate::reply::Reply;

const MAX_FOLLOWS: usize = 20;

pub(super) fn slash(bot: &Bot, member: u64, options: &Options<'_>) -> Reply {
    let Some(typed) = options.text("system") else {
        return list(bot, member);
    };
    let catalog = bot.knowledge.catalog();
    if catalog.images().is_empty() {
        return Reply::private(NOT_LOADED);
    }
    let Some(family) = catalog.family(typed) else {
        return Reply::private(
            "No system of the catalog has this name. `/follow` completes as you type.",
        );
    };
    let arch = options.text("arch").map(str::to_lowercase);
    let exists = |arch: &String| {
        let mut images = catalog.images().iter();
        images.any(|image| image.family == family.id && image.arch == *arch)
    };
    if let Some(arch) = arch.as_ref().filter(|arch| !exists(arch)) {
        return Reply::private(format!(
            "{} has no `{arch}` image in the catalog.",
            family.name
        ));
    }
    let follow = Follow {
        member,
        system: family.id.clone(),
        arch,
    };
    let own = bot.store.followed_by(member);
    if own.len() >= MAX_FOLLOWS && !own.contains(&follow) {
        return Reply::private(format!(
            "A member follows {MAX_FOLLOWS} systems at most. `/unfollow` removes one."
        ));
    }
    bot.store.follow(&follow);
    let told = bot.store.told(member).max(catalog.sequence());
    bot.store.mark_told(member, told);
    Reply::private(format!(
        "You follow **{}**{}. A private message tells you when a version, a link or a hash changes, once per publication of the catalog.\nYour identifier is kept for this only, until `/unfollow` or until you leave the server. Allow direct messages from this server to receive them.",
        family.name,
        follow
            .arch
            .map_or_else(String::new, |arch| format!(" on `{arch}`"))
    ))
}

fn list(bot: &Bot, member: u64) -> Reply {
    let own = bot.store.followed_by(member);
    if own.is_empty() {
        return Reply::private("You follow no system. `/follow` with a system starts.");
    }
    let mut shown = String::from("**You follow**\n");
    for follow in own {
        let arch = follow.arch.as_deref().unwrap_or("every architecture");
        let _ = writeln!(shown, "{}, {arch}", name(bot, &follow.system));
    }
    Reply::private(shown).action("Stop all", "unfollow:".to_owned())
}

fn name(bot: &Bot, system: &str) -> String {
    let catalog = bot.knowledge.catalog();
    let family = catalog.family(system);
    family.map_or_else(|| system.to_owned(), |family| family.name.clone())
}

pub(super) fn stop(bot: &Bot, member: u64, typed: Option<&str>) -> Reply {
    let system = typed.filter(|typed| !typed.is_empty());
    let catalog = bot.knowledge.catalog();
    let id = system.map(|typed| catalog.family(typed).map_or(typed, |family| &family.id));
    match (bot.store.unfollow(member, id), id) {
        (0, Some(id)) => Reply::private(format!("You do not follow {}.", name(bot, id))),
        (0, None) => Reply::private("You follow no system."),
        (_, Some(id)) => Reply::private(format!("You no longer follow {}.", name(bot, id))),
        (_, None) => Reply::private("You follow nothing now, and your identifier is erased."),
    }
}
