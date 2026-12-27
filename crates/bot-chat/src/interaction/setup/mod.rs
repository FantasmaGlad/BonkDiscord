// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

mod draft;
mod rights;
mod screens;

use bot_catalog::Filter;
use bot_core::moment;
use bot_store::Subscription;
use bot_text::Language;
use twilight_model::application::interaction::modal::{
    ModalInteractionComponent, ModalInteractionData,
};
use twilight_model::http::interaction::InteractionResponse;

use crate::ask::Ask;
use crate::delivery::Topic;
use crate::refused;
use crate::reply::Reply;
pub(crate) use draft::Drafts;

pub(super) const GROUP: &str = "setup:";
const MAX_SUBSCRIPTIONS: usize = 10;

pub(super) fn language(ask: &Ask) -> Language {
    let server = ask.server.unwrap_or_default();
    let known = ask.bot.store.server_language(server);
    let known = known.as_deref().and_then(Language::named);
    known.unwrap_or(ask.language)
}

pub(super) fn open(ask: &Ask) -> Reply {
    if ask.manages {
        screens::home(ask, None)
    } else {
        ask.refuse("setup.manage")
    }
}

pub(super) fn window(ask: &Ask, action: &str) -> Option<InteractionResponse> {
    if action != "systems" || !ask.manages {
        return None;
    }
    let draft = ask.bot.drafts.read(ask)?;
    Some(screens::systems(ask, &draft))
}

pub(super) fn typed(data: &ModalInteractionData) -> Vec<String> {
    let inputs = data.components.iter().filter_map(|part| match part {
        ModalInteractionComponent::Label(label) => Some(label.component.as_ref()),
        _ => None,
    });
    let texts = inputs.filter_map(|input| match input {
        ModalInteractionComponent::TextInput(input) => Some(input.value.clone()),
        _ => None,
    });
    texts.collect()
}

pub(super) async fn step(ask: &Ask, action: &str, values: &[String]) -> Reply {
    if !ask.manages {
        return ask.refuse("setup.manage");
    }
    let value = values.first().map(String::as_str);
    match action {
        "home" => screens::home(ask, None),
        "language" => speak(ask, value),
        "data" => data(ask),
        "erase" => confirm_erase(ask),
        "erase_sure" => erase(ask),
        "add" => add(ask, value),
        "change" => change(ask, value),
        _ => match ask.bot.drafts.read(ask) {
            Some(draft) => edit(ask, draft, action, value).await,
            None => ask.refuse("setup.expired"),
        },
    }
}

fn speak(ask: &Ask, value: Option<&str>) -> Reply {
    let chosen = value.and_then(Language::named);
    if let (Some(server), Some(language)) = (ask.server, chosen) {
        ask.bot.store.set_server_language(server, language.id());
    }
    screens::home(ask, None)
}

fn data(ask: &Ask) -> Reply {
    Reply::private(ask.text("data_screen.text"))
        .action(ask.text("data_screen.erase"), "setup:erase".to_owned())
        .action(ask.text("setup.back"), "setup:home".to_owned())
}

fn confirm_erase(ask: &Ask) -> Reply {
    let known = ask.bot.store.subscriptions(ask.server.unwrap_or_default());
    let question = ask.fill("data_screen.sure", &[("n", &known.len())]);
    let yes = ask.text("data_screen.yes");
    screens::sure(ask, &question, yes, "erase_sure", "data")
}

fn erase(ask: &Ask) -> Reply {
    if let Some(server) = ask.server {
        ask.bot.store.erase_server(server);
    }
    ask.bot.drafts.drop(ask);
    screens::home(ask, Some(ask.text("data_screen.done")))
}

fn add(ask: &Ask, value: Option<&str>) -> Reply {
    let server = ask.server.unwrap_or_default();
    if ask.bot.store.subscriptions(server).len() >= MAX_SUBSCRIPTIONS {
        let notice = ask.fill("setup.full", &[("limit", &MAX_SUBSCRIPTIONS)]);
        return screens::home(ask, Some(&notice));
    }
    let Some(topic) = value.and_then(Topic::named) else {
        return screens::home(ask, None);
    };
    show(
        ask,
        Subscription {
            server,
            topic: topic.id().to_owned(),
            ..Subscription::default()
        },
    )
}

fn change(ask: &Ask, value: Option<&str>) -> Reply {
    let id = value.and_then(|value| value.parse().ok());
    let known = id.and_then(|id| ask.bot.store.subscription(id));
    match known.filter(|known| Some(known.server) == ask.server) {
        Some(known) => show(ask, known),
        None => screens::home(ask, None),
    }
}

fn show(ask: &Ask, draft: Subscription) -> Reply {
    let reply = screens::draft(ask, &draft, None);
    ask.bot.drafts.keep(ask, draft);
    reply
}

async fn edit(ask: &Ask, mut draft: Subscription, action: &str, value: Option<&str>) -> Reply {
    let id = value.and_then(|value| value.parse().ok());
    match action {
        "channel" => draft.channel = id.unwrap_or(draft.channel),
        "role" => draft.role = id,
        "typed" => {
            let catalog = ask.bot.knowledge.catalog();
            let (filters, unknown) = catalog.filters(value.unwrap_or_default());
            draft.filter = Filter::encode(&filters);
            if !unknown.is_empty() {
                let names = crate::text::plain(&unknown.join(", "));
                let notice = ask.fill("draft.unknown", &[("names", &names)]);
                let reply = screens::draft(ask, &draft, Some(&notice));
                ask.bot.drafts.keep(ask, draft);
                return reply;
            }
        }
        "save" => return save(ask, draft).await,
        "try" => return try_out(ask, &draft).await,
        "remove" => {
            let yes = ask.text("draft.remove");
            return screens::sure(ask, ask.text("draft.sure"), yes, "remove_sure", "draft");
        }
        "remove_sure" => {
            ask.bot.store.remove_subscription(draft.server, draft.id);
            ask.bot.drafts.drop(ask);
            return screens::home(ask, Some(ask.text("draft.removed")));
        }
        _ => {}
    }
    show(ask, draft)
}

async fn allowed(ask: &Ask, draft: &Subscription) -> Result<bool, String> {
    if let Some(refusal) = ask.refusal() {
        return Err(refusal.text);
    }
    match rights::read(&ask.bot, draft).await {
        Ok(rights) if rights.missing.is_empty() => Ok(rights.notifies),
        Ok(rights) => {
            let missing: Vec<&str> = rights.missing.iter().map(|key| ask.text(key)).collect();
            let missing = missing.join(", ");
            let channel = screens::channel(draft.channel);
            Err(ask.fill(
                "check.missing",
                &[("channel", &channel), ("rights", &missing)],
            ))
        }
        Err(error) => {
            tracing::warn!(%error, "the rights are not read");
            Err(ask.text("check.silent").to_owned())
        }
    }
}

async fn save(ask: &Ask, mut draft: Subscription) -> Reply {
    let notifies = match allowed(ask, &draft).await {
        Ok(notifies) => notifies,
        Err(why) => return screens::draft(ask, &draft, Some(&why)),
    };
    let store = &ask.bot.store;
    if store.server_language(draft.server).is_none() {
        store.set_server_language(draft.server, language(ask).id());
    }
    if draft.id == 0 || draft.paused.is_some() {
        draft.since = moment::now();
    }
    (draft.refused, draft.paused) = (0, None);
    let role = draft.role.filter(|_| !notifies).map(screens::role);
    store.save_subscription(draft);
    ask.bot.drafts.drop(ask);
    let mut notice = ask.text("draft.saved").to_owned();
    if let Some(role) = role {
        notice = format!("{notice} {}", ask.fill("check.role", &[("role", &role)]));
    }
    screens::home(ask, Some(&notice))
}

async fn try_out(ask: &Ask, draft: &Subscription) -> Reply {
    if let Err(why) = allowed(ask, draft).await {
        return screens::draft(ask, draft, Some(&why));
    }
    let bot = &ask.bot;
    let sample = bot.sample(draft, ask.member, language(ask));
    let once = moment::now();
    let notice = match bot.send(draft.channel, &sample, None, once).await {
        Ok(()) => {
            let channel = screens::channel(draft.channel);
            ask.fill("draft.tried", &[("channel", &channel)])
        }
        Err(error) => {
            tracing::warn!(%error, code = refused::code(&error), "a sample is not sent");
            ask.text("check.silent").to_owned()
        }
    };
    screens::draft(ask, draft, Some(&notice))
}
