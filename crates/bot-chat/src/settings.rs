// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use serde::Deserialize;
use twilight_model::id::Id;
use twilight_model::id::marker::{ApplicationMarker, ChannelMarker, GuildMarker, RoleMarker};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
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

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Channels {
    pub announcements: Id<ChannelMarker>,
    pub github_feed: Id<ChannelMarker>,
    pub contribute: Id<ChannelMarker>,
    pub mod_log: Id<ChannelMarker>,
    pub bot_log: Id<ChannelMarker>,
    #[serde(default)]
    pub catalog: Option<Id<ChannelMarker>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Roles {
    pub contributor: Id<RoleMarker>,
    pub releases: Id<RoleMarker>,
    #[serde(default)]
    pub catalog: Option<Id<RoleMarker>>,
}
