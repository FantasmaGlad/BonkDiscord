// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

mod draft;
mod edit;
mod rights;
mod screens;

use bot_text::Language;
use twilight_model::application::interaction::modal::{
    ModalInteractionComponent, ModalInteractionData,
};
use twilight_model::http::interaction::InteractionResponse;

use crate::ask::Ask;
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
    let (action, number) = edit::target(action)?;
    if action != "systems" || !ask.manages {
        return None;
    }
    let draft = ask.bot.drafts.read(ask, number)?;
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
        "add" => edit::add(ask, value),
        "change" => edit::change(ask, value),
        _ => edit::step(ask, action, value).await,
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
    let question = ask.language.count("data_screen.sure", known.len());
    let yes = ask.text("data_screen.yes");
    screens::sure(ask, &question, yes, ["setup:erase_sure", "setup:data"])
}

fn erase(ask: &Ask) -> Reply {
    if let Some(server) = ask.server {
        ask.bot.store.erase_server(server);
    }
    ask.bot.drafts.drop(ask);
    screens::home(ask, Some(ask.text("data_screen.done")))
}
