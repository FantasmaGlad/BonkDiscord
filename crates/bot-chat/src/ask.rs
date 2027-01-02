// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt::Display;
use std::sync::Arc;
use std::time::Instant;

use bot_text::Language;
use twilight_model::application::interaction::Interaction;
use twilight_model::guild::Permissions;
use twilight_model::id::Id;

use crate::bot::Bot;
use crate::reply::Reply;

#[derive(Clone)]
pub(crate) struct Ask {
    pub(crate) bot: Arc<Bot>,
    pub(crate) id: u64,
    pub(crate) language: Language,
    pub(crate) member: u64,
    pub(crate) server: Option<u64>,
    pub(crate) manages: bool,
    pub(crate) moderates: bool,
}

fn held(interaction: &Interaction) -> Option<Permissions> {
    interaction.member.as_ref()?.permissions
}

fn manages(interaction: &Interaction) -> bool {
    let held = held(interaction);
    let needed = Permissions::MANAGE_GUILD.union(Permissions::ADMINISTRATOR);
    interaction.guild_id.is_some() && held.is_some_and(|held| held.intersects(needed))
}

impl Ask {
    pub(crate) fn new(bot: &Arc<Bot>, interaction: &Interaction) -> Self {
        Self {
            bot: Arc::clone(bot),
            id: interaction.id.get(),
            language: Language::of(interaction.locale.as_deref()),
            member: interaction.author_id().map_or(0, |id| id.get()),
            server: interaction.guild_id.map(Id::get),
            manages: manages(interaction),
            moderates: held(interaction)
                .is_some_and(|held| held.contains(Permissions::MANAGE_MESSAGES)),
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
        let now = Instant::now();
        let crowd = |server| self.bot.crowds.admit(server, now).err();
        let member = self.bot.members.admit(self.member, now).err();
        let (key, wait) = match member {
            Some(wait) => ("limit.member", wait),
            None => ("limit.server", self.server.and_then(crowd)?),
        };
        let seconds = wait.as_secs() + 1;
        Some(Reply::private(self.fill(key, &[("seconds", &seconds)])))
    }
}
