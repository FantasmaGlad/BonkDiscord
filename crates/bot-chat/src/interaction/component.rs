// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::sync::Arc;

use twilight_model::application::interaction::Interaction;
use twilight_model::application::interaction::message_component::MessageComponentInteractionData;
use twilight_model::guild::Permissions;
use twilight_model::http::interaction::{InteractionResponse, InteractionResponseType};

use super::{explain, find, follow, image, recommend};
use crate::ask::Ask;
use crate::reply::Reply;

pub(super) fn respond(
    ask: &Ask,
    interaction: &Interaction,
    data: &MessageComponentInteractionData,
) -> InteractionResponse {
    let chosen = data.values.first().map(String::as_str);
    let Some((action, state)) = data.custom_id.split_once(':') else {
        return ask.refuse("expired").into_response();
    };
    match action {
        "explain" => privately(explain::explain(ask, Some(state))),
        "image" => privately(image::image(ask, chosen)),
        "find" => turned(find::turn(ask, state)),
        "pick" => recommend::next(ask, state, chosen).into_update(),
        "unfollow" => privately(follow::stop(ask, Some(state))),
        "delete" => delete(ask, interaction, state),
        _ => ask.refuse("expired").into_response(),
    }
}

fn turned(reply: Reply) -> InteractionResponse {
    if reply.private {
        reply.into_response()
    } else {
        reply.into_update()
    }
}

fn privately(mut reply: Reply) -> InteractionResponse {
    reply.private = true;
    reply.into_response()
}

fn delete(ask: &Ask, interaction: &Interaction, owner: &str) -> InteractionResponse {
    let own = ask.member.to_string() == owner;
    let moderates = interaction
        .member
        .as_ref()
        .and_then(|member| member.permissions)
        .is_some_and(|held| held.contains(Permissions::MANAGE_MESSAGES));
    if !own && !moderates {
        return ask.refuse("remove.other").into_response();
    }
    let own = Arc::clone(&ask.bot);
    let token = interaction.token.clone();
    ask.bot.work.start(async move {
        tokio::time::sleep(super::HEAD_START).await;
        let client = own.http.interaction(own.settings.application);
        if let Err(error) = client.delete_response(&token).await {
            tracing::error!(%error, "an answer is not removed");
        }
    });
    InteractionResponse {
        kind: InteractionResponseType::DeferredUpdateMessage,
        data: None,
    }
}
