// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt::Display;
use std::sync::Arc;
use std::time::Instant;

use bot_text::Language;
use twilight_model::application::interaction::Interaction;

use crate::bot::Bot;
use crate::reply::Reply;

#[derive(Clone)]
pub(crate) struct Ask {
    pub(crate) bot: Arc<Bot>,
    pub(crate) language: Language,
    pub(crate) member: u64,
}

impl Ask {
    pub(crate) fn new(bot: &Arc<Bot>, interaction: &Interaction) -> Self {
        Self {
            bot: Arc::clone(bot),
            language: Language::of(interaction.locale.as_deref()),
            member: interaction.author_id().map_or(0, |id| id.get()),
        }
    }

    pub(crate) fn text(&self, key: &str) -> &'static str {
        self.language.text(key)
    }

    pub(crate) fn fill(&self, key: &str, values: &[(&str, &dyn Display)]) -> String {
        self.language.fill(key, values)
    }

    pub(crate) fn refuse(&self, key: &str) -> Reply {
        Reply::private(self.text(key))
    }

    pub(crate) fn refusal(&self) -> Option<Reply> {
        let wait = self.bot.members.admit(self.member, Instant::now()).err()?;
        let seconds = wait.as_secs() + 1;
        Some(Reply::private(
            self.fill("limit.member", &[("seconds", &seconds)]),
        ))
    }
}
