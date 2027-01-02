// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::error::Error;

use bot_catalog::Filter;
use bot_core::moment;
use bot_store::Subscription;

use super::draft::Draft;
use super::{MAX_SUBSCRIPTIONS, language, rights, screens};
use crate::ask::Ask;
use crate::cause::cause;
use crate::delivery::Topic;
use crate::refused;
use crate::reply::Reply;
use crate::text;

pub(super) fn target(action: &str) -> Option<(&str, u64)> {
    let (action, number) = action.split_once(':')?;
    Some((action, number.parse().ok()?))
}

pub(super) fn add(ask: &Ask, value: Option<&str>) -> Reply {
    let server = ask.server.unwrap_or_default();
    if ask.bot.store.subscriptions(server).len() >= MAX_SUBSCRIPTIONS {
        return full(ask);
    }
    let Some(topic) = value.and_then(Topic::named) else {
        return screens::home(ask, None);
    };
    open(
        ask,
        Subscription {
            server,
            topic: topic.id().to_owned(),
            ..Subscription::default()
        },
    )
}

fn full(ask: &Ask) -> Reply {
    let notice = ask.fill("setup.full", &[("limit", &MAX_SUBSCRIPTIONS)]);
    screens::home(ask, Some(&notice))
}

fn known(ask: &Ask, id: u64) -> Option<Subscription> {
    let known = ask.bot.store.subscription(id);
    known.filter(|known| Some(known.server) == ask.server)
}

pub(super) fn change(ask: &Ask, value: Option<&str>) -> Reply {
    let id = value.and_then(|value| value.parse().ok());
    match id.and_then(|id| known(ask, id)) {
        Some(known) => open(ask, known),
        None => screens::home(ask, None),
    }
}

fn open(ask: &Ask, own: Subscription) -> Reply {
    let draft = ask.bot.drafts.open(ask, own);
    screens::draft(ask, &draft, None)
}

pub(super) async fn step(ask: &Ask, action: &str, value: Option<&str>) -> Reply {
    let drafts = &ask.bot.drafts;
    let found = target(action).and_then(|(action, number)| {
        let draft = match action {
            "save" | "remove_sure" => drafts.take(ask, number),
            _ => drafts.read(ask, number),
        };
        Some((action, draft?))
    });
    let Some((action, mut draft)) = found else {
        return ask.refuse("setup.expired");
    };
    match action {
        "save" => return save(ask, draft).await,
        "try" => return try_out(ask, &draft).await,
        "remove" => return confirm_removal(ask, &draft),
        "remove_sure" => return remove(ask, &draft.own),
        _ => {}
    }
    let notice = revise(ask, &mut draft.own, action, value);
    if drafts.write(ask, &draft) {
        screens::draft(ask, &draft, notice.as_deref())
    } else {
        ask.refuse("setup.expired")
    }
}

fn revise(ask: &Ask, own: &mut Subscription, action: &str, value: Option<&str>) -> Option<String> {
    let id = value.and_then(|value| value.parse().ok());
    match action {
        "channel" => own.channel = id.unwrap_or(own.channel),
        "role" => own.role = id,
        "typed" => return choose_systems(ask, own, value.unwrap_or_default()),
        _ => {}
    }
    None
}

fn choose_systems(ask: &Ask, own: &mut Subscription, typed: &str) -> Option<String> {
    let (filters, unknown) = ask.bot.knowledge.catalog().filters(typed);
    if !filters.is_empty() || unknown.is_empty() {
        own.filter = Filter::encode(&filters);
    }
    if unknown.is_empty() {
        return None;
    }
    let names = text::plain(&unknown.join(", "));
    Some(ask.fill("draft.unknown", &[("names", &names)]))
}

fn confirm_removal(ask: &Ask, draft: &Draft) -> Reply {
    match known(ask, draft.own.id) {
        Some(known) => screens::sure_to_remove(ask, draft.number, &known),
        None => screens::home(ask, None),
    }
}

fn remove(ask: &Ask, own: &Subscription) -> Reply {
    ask.bot.store.remove_subscription(own.server, own.id);
    screens::home(ask, Some(ask.text("draft.removed")))
}

async fn allowed(ask: &Ask, own: &Subscription) -> Result<bool, String> {
    if let Some(refusal) = ask.refusal() {
        return Err(refusal.text);
    }
    match rights::read(&ask.bot, own).await {
        Ok(rights) if rights.missing.is_empty() => Ok(rights.notifies),
        Ok(rights) => {
            let missing: Vec<&str> = rights.missing.iter().map(|key| ask.text(key)).collect();
            let missing = missing.join(", ");
            let channel = screens::channel(own.channel);
            Err(ask.fill(
                "check.missing",
                &[("channel", &channel), ("rights", &missing)],
            ))
        }
        Err(error) => {
            tracing::warn!(error = cause(&*error), "the rights are not read");
            Err(explain(ask, own.channel, error.as_ref()))
        }
    }
}

fn explain(ask: &Ask, channel: u64, error: &(dyn Error + 'static)) -> String {
    if error.downcast_ref().is_some_and(refused::is_refusal) {
        let channel = screens::channel(channel);
        ask.fill("check.refused", &[("channel", &channel)])
    } else {
        ask.text("check.silent").to_owned()
    }
}

async fn save(ask: &Ask, draft: Draft) -> Reply {
    let notifies = match allowed(ask, &draft.own).await {
        Ok(notifies) => notifies,
        Err(why) if ask.bot.drafts.put_back(ask, &draft) => {
            return screens::draft(ask, &draft, Some(&why));
        }
        Err(_) => return ask.refuse("setup.expired"),
    };
    let (store, mut new) = (&ask.bot.store, draft.own);
    if store.server_language(new.server).is_none() {
        store.set_server_language(new.server, language(ask).id());
    }
    let now = moment::now();
    if new.id == 0 {
        new.since = now;
    }
    (new.refused, new.paused) = (0, None);
    let role = new.role.filter(|_| !notifies).map(screens::role);
    let saved = store.save_subscription_within(MAX_SUBSCRIPTIONS, new, now);
    if saved.is_none() {
        return full(ask);
    }
    let mut notice = ask.text("draft.saved").to_owned();
    if let Some(role) = role {
        notice = format!("{notice} {}", ask.fill("check.role", &[("role", &role)]));
    }
    screens::home(ask, Some(&notice))
}

async fn try_out(ask: &Ask, draft: &Draft) -> Reply {
    let own = &draft.own;
    if let Err(why) = allowed(ask, own).await {
        return screens::draft(ask, draft, Some(&why));
    }
    let sample = ask.bot.sample(own, ask.member, language(ask));
    let notice = match ask.bot.send(own.channel, &sample, None, ask.id).await {
        Ok(()) => {
            let channel = screens::channel(own.channel);
            ask.fill("draft.tried", &[("channel", &channel)])
        }
        Err(error) => {
            tracing::warn!(
                error = cause(&error),
                code = refused::code(&error),
                "a sample is not sent"
            );
            explain(ask, own.channel, &error)
        }
    };
    screens::draft(ask, draft, Some(&notice))
}
