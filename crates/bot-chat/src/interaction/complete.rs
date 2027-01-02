// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_catalog::{Field, Image, Value};
use bot_knowledge::ErrorCode;
use twilight_model::application::command::{CommandOptionChoice, CommandOptionChoiceValue};
use twilight_model::application::interaction::application_command::{
    CommandData, CommandOptionValue,
};
use twilight_model::http::interaction::{
    InteractionResponse, InteractionResponseData, InteractionResponseType,
};

use crate::ask::Ask;
use crate::text;
use crate::tutorials::title;

const MAX_CHOICES: usize = 25;
const MAX_LABEL: usize = 100;

pub(super) fn respond(ask: &Ask, data: &CommandData) -> InteractionResponse {
    let focused = data.options.iter().find_map(|option| match &option.value {
        CommandOptionValue::Focused(text, _) => Some((option.name.as_str(), text.as_str())),
        _ => None,
    });
    let (name, typed) = focused.unwrap_or_default();
    let catalog = ask.bot.knowledge.catalog();
    let choices = match (data.name.as_str(), Field::named(name)) {
        ("explain", _) => codes(ask.bot.knowledge.codes.search(typed)),
        ("tutorial", _) => guides(ask, typed),
        ("image" | "compare", _) => images(&catalog.search(typed, MAX_CHOICES)),
        ("unfollow", _) => {
            let own = ask.bot.store.followed_by(ask.member);
            let mut known = catalog.values(Field::System, typed);
            known.retain(|value| own.iter().any(|follow| follow.system == value.id));
            values(ask, &known)
        }
        (_, Some(field)) => values(ask, &catalog.values(field, typed)),
        _ => Vec::new(),
    };
    InteractionResponse {
        kind: InteractionResponseType::ApplicationCommandAutocompleteResult,
        data: Some(InteractionResponseData {
            choices: Some(choices),
            ..InteractionResponseData::default()
        }),
    }
}

fn choice(label: &str, value: &str) -> CommandOptionChoice {
    CommandOptionChoice {
        name: text::cut(label, MAX_LABEL),
        name_localizations: None,
        value: CommandOptionChoiceValue::String(value.to_owned()),
    }
}

fn codes<'a>(found: impl Iterator<Item = &'a ErrorCode>) -> Vec<CommandOptionChoice> {
    found
        .take(MAX_CHOICES)
        .map(|code| choice(&format!("{} {}", code.code, code.title), &code.code))
        .collect()
}

fn guides(ask: &Ask, typed: &str) -> Vec<CommandOptionChoice> {
    super::tutorial::search(ask, typed)
        .take(MAX_CHOICES)
        .map(|guide| choice(title(guide, ask.language), &guide.id))
        .collect()
}

fn images(found: &[&Image]) -> Vec<CommandOptionChoice> {
    found
        .iter()
        .filter(|image| image.id.len() <= MAX_LABEL)
        .map(|image| choice(&format!("{} {}", image.title(), image.arch), &image.id))
        .collect()
}

pub(super) fn label(ask: &Ask, value: &Value) -> String {
    let name = value.name(ask.language.id());
    match value.images {
        Some(images) => format!("{name} ({})", ask.language.count("find.images", images)),
        None => name.to_owned(),
    }
}

fn values(ask: &Ask, known: &[Value]) -> Vec<CommandOptionChoice> {
    let known = known.iter().take(MAX_CHOICES);
    known
        .map(|value| choice(&label(ask, value), &value.id))
        .collect()
}
