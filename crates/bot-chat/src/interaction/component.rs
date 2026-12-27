// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::sync::Arc;

use twilight_model::application::interaction::Interaction;
use twilight_model::guild::Permissions;
use twilight_model::http::interaction::{InteractionResponse, InteractionResponseType};

use super::lookup;
use crate::bot::Bot;
use crate::reply::Reply;

pub(super) fn respond(bot: &Arc<Bot>, interaction: &Interaction, id: &str) -> InteractionResponse {
    match id.split_once(':') {
        Some(("explain", code)) => {
            let mut reply = lookup::explain(bot, Some(code));
            reply.private = true;
            reply.into_response()
        }
        Some(("delete", owner)) => delete(bot, interaction, owner),
        _ => Reply::private("This button is not known.").into_response(),
    }
}

fn delete(bot: &Arc<Bot>, interaction: &Interaction, owner: &str) -> InteractionResponse {
    let own = interaction
        .author_id()
        .is_some_and(|author| author.to_string() == owner);
    let moderates = interaction
        .member
        .as_ref()
        .and_then(|member| member.permissions)
        .is_some_and(|held| held.contains(Permissions::MANAGE_MESSAGES));
    if !own && !moderates {
        return Reply::private("Only its author removes this answer.").into_response();
    }
    let bot = Arc::clone(bot);
    let token = interaction.token.clone();
    tokio::spawn(async move {
        tokio::time::sleep(super::HEAD_START).await;
        let client = bot.http.interaction(bot.settings.application);
        if let Err(error) = client.delete_response(&token).await {
            tracing::error!(%error, "an answer is not removed");
        }
    });
    InteractionResponse {
        kind: InteractionResponseType::DeferredUpdateMessage,
        data: None,
    }
}
