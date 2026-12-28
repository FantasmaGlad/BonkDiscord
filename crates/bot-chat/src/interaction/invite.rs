// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use crate::ask::Ask;
use crate::reply::Reply;

pub(super) fn invite(ask: &Ask) -> Reply {
    let settings = &ask.bot.settings;
    if settings.invite.is_none() {
        return ask.refuse("invite.none");
    }
    let page = format!("{}/join", settings.site);
    let title = ask.text("invite.title");
    Reply::public(format!("**{title}**\n{page}")).link(ask.text("invite.link"), &page)
}

pub(super) fn add(ask: &Ask) -> Reply {
    match ask.bot.settings.install_link() {
        Some(link) => Reply::public(ask.text("add.text")).link(ask.text("add.link"), &link),
        None => ask.refuse("add.none"),
    }
}
