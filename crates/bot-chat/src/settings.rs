// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use serde::Deserialize;
use twilight_model::guild::Permissions;
use twilight_model::id::Id;
use twilight_model::id::marker::{ApplicationMarker, ChannelMarker, GuildMarker, RoleMarker};

const NEEDED: u64 = Permissions::VIEW_CHANNEL
    .union(Permissions::SEND_MESSAGES)
    .union(Permissions::EMBED_LINKS)
    .union(Permissions::ATTACH_FILES)
    .bits();

#[derive(Debug, Clone, Deserialize)]
pub struct Settings {
    pub application: Id<ApplicationMarker>,
    pub guild: Id<GuildMarker>,
    pub site: String,
    pub owner: String,
    pub product: String,
    pub repositories: Vec<String>,
    pub default_machine: String,
    #[serde(default)]
    pub invite: Option<String>,
    #[serde(default)]
    pub installable: bool,
    pub channels: Channels,
    pub roles: Roles,
}

impl Settings {
    pub fn check(&self) -> Result<(), String> {
        let is_address = |text: &str| {
            text.starts_with("https://") && text.chars().all(|c| c.is_ascii_graphic() && c != '"')
        };
        if !is_address(&self.site) || self.site.ends_with('/') {
            return Err(format!(
                "site: {} is not the root of an HTTPS site",
                self.site
            ));
        }
        match &self.invite {
            Some(link) if !link.starts_with("https://discord.gg/") || !is_address(link) => {
                Err(format!("invite: {link} is not an invitation of Discord"))
            }
            _ => Ok(()),
        }
    }

    #[must_use]
    pub fn install_link(&self) -> Option<String> {
        let application = self.application;
        self.installable.then(|| {
            format!("https://discord.com/oauth2/authorize?client_id={application}&permissions={NEEDED}&scope=bot+applications.commands")
        })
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
}

#[derive(Debug, Clone, Deserialize)]
pub struct Roles {
    pub releases: Id<RoleMarker>,
    #[serde(default)]
    pub catalog: Option<Id<RoleMarker>>,
}
