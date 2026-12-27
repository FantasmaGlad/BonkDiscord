// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::sync::Arc;

use twilight_model::application::interaction::Interaction;
use twilight_model::application::interaction::message_component::MessageComponentInteractionData;
use twilight_model::guild::Permissions;
use twilight_model::http::interaction::{InteractionResponse, InteractionResponseType};

use super::{find, follow, image, lookup, recommend, run};
use crate::bot::Bot;
use crate::reply::Reply;

pub(super) const UNFOLLOW: &str = "unfollow";

pub(super) fn respond(
    bot: &Arc<Bot>,
    interaction: &Interaction,
    data: &MessageComponentInteractionData,
) -> InteractionResponse {
    let chosen = data.values.first().map(String::as_str);
    let Some((action, state)) = data.custom_id.split_once(':') else {
        return Reply::private("This button has expired. Run the command again.").into_response();
    };
    match action {
        "explain" => privately(lookup::explain(bot, Some(state))),
        "image" => privately(image::image(bot, chosen)),
        "find" => find::turn(bot, state).into_update(),
        "pick" => recommend::next(bot, state, chosen).into_update(),
        UNFOLLOW => privately(follow::stop(bot, run::author(interaction), Some(state))),
        "delete" => delete(bot, interaction, state),
        _ => Reply::private("This button has expired. Run the command again.").into_response(),
    }
}

fn privately(mut reply: Reply) -> InteractionResponse {
    reply.private = true;
    reply.into_response()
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
    let own = Arc::clone(bot);
    let token = interaction.token.clone();
    bot.work.start(async move {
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
