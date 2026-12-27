// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use twilight_model::channel::message::component::{ActionRow, Button, ButtonStyle};
use twilight_model::channel::message::{AllowedMentions, Component, MessageFlags};
use twilight_model::http::attachment::Attachment;
use twilight_model::http::interaction::{
    InteractionResponse, InteractionResponseData, InteractionResponseType,
};

use crate::text;

pub(crate) const LIMIT: usize = 2000;
const MAX_BUTTONS: usize = 5;

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Reply {
    pub(crate) text: String,
    pub(crate) private: bool,
    pub(crate) buttons: Vec<Button>,
    pub(crate) file: Option<Attachment>,
}

fn button(label: &str) -> Button {
    Button {
        custom_id: None,
        disabled: false,
        emoji: None,
        id: None,
        label: Some(text::cut(label, 80)),
        sku_id: None,
        style: ButtonStyle::Secondary,
        url: None,
    }
}

impl Reply {
    pub(crate) fn public(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    pub(crate) fn private(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            private: true,
            ..Self::default()
        }
    }

    pub(crate) fn action(mut self, label: &str, id: String) -> Self {
        self.buttons.push(Button {
            custom_id: Some(id),
            ..button(label)
        });
        self
    }

    pub(crate) fn link(mut self, label: &str, url: &str) -> Self {
        self.buttons.push(Button {
            style: ButtonStyle::Link,
            url: Some(url.to_owned()),
            ..button(label)
        });
        self
    }

    pub(crate) fn content(&self) -> String {
        text::cut(&self.text, LIMIT)
    }

    pub(crate) fn components(&self) -> Vec<Component> {
        let row: Vec<Component> = self
            .buttons
            .iter()
            .take(MAX_BUTTONS)
            .cloned()
            .map(Component::Button)
            .collect();
        if row.is_empty() {
            return Vec::new();
        }
        vec![Component::ActionRow(ActionRow {
            components: row,
            id: None,
        })]
    }

    pub(crate) fn into_response(self) -> InteractionResponse {
        InteractionResponse {
            kind: InteractionResponseType::ChannelMessageWithSource,
            data: Some(InteractionResponseData {
                allowed_mentions: Some(AllowedMentions::default()),
                components: Some(self.components()),
                content: Some(self.content()),
                flags: Some(flags(self.private)),
                ..InteractionResponseData::default()
            }),
        }
    }
}

pub(crate) fn flags(private: bool) -> MessageFlags {
    let base = MessageFlags::SUPPRESS_EMBEDS;
    if private {
        base | MessageFlags::EPHEMERAL
    } else {
        base
    }
}

pub(crate) fn deferred(private: bool) -> InteractionResponse {
    InteractionResponse {
        kind: InteractionResponseType::DeferredChannelMessageWithSource,
        data: Some(InteractionResponseData {
            flags: private.then_some(MessageFlags::EPHEMERAL),
            ..InteractionResponseData::default()
        }),
    }
}
