// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use serde::Deserialize;
use twilight_model::id::Id;
use twilight_model::id::marker::{ApplicationMarker, ChannelMarker, GuildMarker, RoleMarker};

#[derive(Debug, Clone, Deserialize)]
pub struct Settings {
    pub application: Id<ApplicationMarker>,
    pub guild: Id<GuildMarker>,
    pub site: String,
    #[serde(default)]
    address: Option<String>,
    pub owner: String,
    pub product: String,
    pub repositories: Vec<String>,
    pub default_machine: String,
    #[serde(default)]
    pub invite: Option<String>,
    #[serde(default)]
    pub installable: bool,
    #[serde(default)]
    pub blocked: Vec<Id<GuildMarker>>,
    pub channels: Channels,
    pub roles: Roles,
}

impl Settings {
    pub fn check(&self) -> Result<(), String> {
        let is_address = |text: &str| {
            text.starts_with("https://") && text.chars().all(|c| c.is_ascii_graphic() && c != '"')
        };
        for (name, root) in [("site", self.site.as_str()), ("address", self.address())] {
            if !is_address(root) || root.ends_with('/') {
                return Err(format!("{name}: {root} is not the root of an HTTPS site"));
            }
        }
        match &self.invite {
            Some(link) if !link.starts_with("https://discord.gg/") || !is_address(link) => {
                Err(format!("invite: {link} is not an invitation of Discord"))
            }
            _ => Ok(()),
        }
    }

    #[must_use]
    pub fn address(&self) -> &str {
        self.address.as_deref().unwrap_or(&self.site)
    }

    #[must_use]
    pub fn has_own_address(&self) -> bool {
        self.address.is_some()
    }

    #[must_use]
    pub fn page(&self, name: &str) -> String {
        format!("{}/{name}/", self.site)
    }

    #[must_use]
    pub fn publication_page(&self, sequence: u64) -> String {
        format!("{}?at={sequence}", self.page("catalog"))
    }

    #[must_use]
    pub fn install_link(&self) -> Option<String> {
        let application = self.application;
        self.installable
            .then(|| format!("https://discord.com/oauth2/authorize?client_id={application}"))
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Channels {
    pub announcements: Id<ChannelMarker>,
    pub github_feed: Id<ChannelMarker>,
    pub contribute: Id<ChannelMarker>,
    pub bot_log: Id<ChannelMarker>,
    #[serde(default)]
    pub catalog: Option<Id<ChannelMarker>>,
    #[serde(default)]
    pub tutorials: Option<Id<ChannelMarker>>,
    #[serde(default)]
    pub codes: Vec<Id<ChannelMarker>>,
}

impl Channels {
    pub(crate) fn has_another_use(&self, channel: Id<ChannelMarker>) -> bool {
        [
            self.announcements,
            self.github_feed,
            self.contribute,
            self.bot_log,
        ]
        .into_iter()
        .chain(self.catalog)
        .chain(self.codes.iter().copied())
        .any(|known| known == channel)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Roles {
    pub releases: Id<RoleMarker>,
    #[serde(default)]
    pub catalog: Option<Id<RoleMarker>>,
    #[serde(default)]
    pub claims: Option<Id<RoleMarker>>,
}
