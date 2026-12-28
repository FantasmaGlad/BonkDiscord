// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_knowledge::ErrorCode;
use twilight_model::application::interaction::application_command::CommandData;

use crate::ask::Ask;
use crate::reply::Reply;

const MAX_CODES: usize = 5;

fn describe(ask: &Ask, code: &ErrorCode) -> String {
    let causes: String = code
        .causes
        .iter()
        .map(|cause| format!("> {cause}\n"))
        .collect();
    let exit = ask.fill("explain.exit", &[("code", &code.exit_code)]);
    format!(
        "**{} {}**\n{exit}\n{causes}{}",
        code.code, code.title, code.remedy
    )
}

pub(super) fn explain(ask: &Ask, typed: Option<&str>) -> Reply {
    let typed = typed.unwrap_or_default();
    let codes = &ask.bot.knowledge.codes;
    match codes.find(typed).or_else(|| codes.search(typed).next()) {
        Some(code) => Reply::public(describe(ask, code)),
        None => ask.refuse("explain.none"),
    }
}

pub(super) fn explain_message(ask: &Ask, data: &CommandData) -> Reply {
    let found = ask.bot.knowledge.codes.named_in(super::targeted(data));
    if found.is_empty() {
        return ask.refuse("explain.message");
    }
    let found = found.into_iter().take(MAX_CODES);
    let shown: Vec<String> = found.map(|code| describe(ask, code)).collect();
    Reply::private(shown.join("\n\n"))
}
