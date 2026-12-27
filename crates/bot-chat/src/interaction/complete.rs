// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_catalog::{Field, Image};
use bot_knowledge::ErrorCode;
use twilight_model::application::command::{CommandOptionChoice, CommandOptionChoiceValue};
use twilight_model::application::interaction::application_command::{
    CommandData, CommandOptionValue,
};
use twilight_model::http::interaction::{
    InteractionResponse, InteractionResponseData, InteractionResponseType,
};

use crate::bot::Bot;
use crate::text;

const MAX_CHOICES: usize = 25;
const MAX_LABEL: usize = 100;

pub(super) fn respond(bot: &Bot, member: u64, data: &CommandData) -> InteractionResponse {
    let focused = data.options.iter().find_map(|option| match &option.value {
        CommandOptionValue::Focused(text, _) => Some((option.name.as_str(), text.as_str())),
        _ => None,
    });
    let (name, typed) = focused.unwrap_or_default();
    let catalog = bot.knowledge.catalog();
    let choices = match (data.name.as_str(), Field::named(name)) {
        ("explain", _) => codes(bot.knowledge.codes.search(typed)),
        ("image" | "compare", _) => images(&catalog.search(typed, MAX_CHOICES)),
        ("unfollow", _) => {
            let own = bot.store.followed_by(member);
            let mut known = catalog.values(Field::System, typed);
            known.retain(|(_, id)| own.iter().any(|follow| follow.system == *id));
            values(&known)
        }
        (_, Some(field)) => values(&catalog.values(field, typed)),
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

fn images(found: &[&Image]) -> Vec<CommandOptionChoice> {
    found
        .iter()
        .filter(|image| image.id.len() <= MAX_LABEL)
        .map(|image| choice(&format!("{} {}", image.title(), image.arch), &image.id))
        .collect()
}

fn values(known: &[(String, String)]) -> Vec<CommandOptionChoice> {
    let known = known.iter().take(MAX_CHOICES);
    known.map(|(label, id)| choice(label, id)).collect()
}
