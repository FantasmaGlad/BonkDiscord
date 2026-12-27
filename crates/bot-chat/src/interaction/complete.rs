// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_knowledge::{ErrorCode, Image};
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

pub(super) fn respond(bot: &Bot, data: &CommandData) -> InteractionResponse {
    let typed = data.options.iter().find_map(|option| match &option.value {
        CommandOptionValue::Focused(text, _) => Some(text.as_str()),
        _ => None,
    });
    let typed = typed.unwrap_or_default();
    let choices = match data.name.as_str() {
        "explain" => codes(bot.knowledge.codes.search(typed)),
        "image" => images(&bot.knowledge.catalog().search(typed, MAX_CHOICES)),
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
