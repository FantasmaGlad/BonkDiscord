// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_store::Subscription;
use twilight_model::guild::{Permissions, Role};
use twilight_model::id::Id;
use twilight_model::id::marker::{ChannelMarker, GuildMarker, RoleMarker};
use twilight_util::permission_calculator::PermissionCalculator;

use crate::bot::Bot;
use crate::delivery::Topic;
use crate::refused::{Failure, failure};

type Fault = Box<dyn std::error::Error + Send + Sync>;

const SHOWN: [(Permissions, &str); 3] = [
    (Permissions::VIEW_CHANNEL, "check.view"),
    (Permissions::SEND_MESSAGES, "check.send"),
    (Permissions::ATTACH_FILES, "check.attach"),
];

pub(super) struct Rights {
    pub(super) missing: Vec<&'static str>,
    pub(super) notifies: bool,
}

pub(super) async fn read(bot: &Bot, own: &Subscription) -> Result<Rights, Fault> {
    let server: Id<GuildMarker> = Id::new_checked(own.server).ok_or("no server")?;
    let channel: Id<ChannelMarker> = Id::new_checked(own.channel).ok_or("no channel")?;
    let user = bot.settings.application.cast();
    let (channel, roles, member) = tokio::join!(
        async { bot.http.channel(channel).await },
        async { bot.http.roles(server).await },
        async { bot.http.guild_member(server, user).await }
    );
    let channel = match channel {
        Ok(channel) => Some(channel.model().await?),
        Err(error) if failure(&error) != Failure::Passing => None,
        Err(error) => return Err(error.into()),
    };
    let Some(channel) = channel.filter(|known| known.guild_id == Some(server)) else {
        return Ok(Rights {
            missing: vec![SHOWN[0].1],
            notifies: false,
        });
    };
    let roles: Vec<Role> = roles?.models().await?;
    let held = member?.model().await?.roles;
    let of = |id: Id<RoleMarker>| roles.iter().find(|role| role.id == id);
    let everyone = of(server.cast()).map_or(Permissions::empty(), |role| role.permissions);
    let held: Vec<(Id<RoleMarker>, Permissions)> = held
        .into_iter()
        .filter_map(|id| Some((id, of(id)?.permissions)))
        .collect();
    let overwrites = channel.permission_overwrites.unwrap_or_default();
    let has = PermissionCalculator::new(server, user, everyone, &held)
        .in_channel(channel.kind, &overwrites);
    let needed = |right: &Permissions| {
        *right != Permissions::ATTACH_FILES || own.topic == Topic::Catalog.id()
    };
    let missing = SHOWN
        .iter()
        .filter(|(right, _)| needed(right) && !has.contains(*right));
    let role = own.role.and_then(Id::new_checked).and_then(of);
    Ok(Rights {
        missing: missing.map(|(_, key)| *key).collect(),
        notifies: has.contains(Permissions::MENTION_EVERYONE)
            || role.is_none_or(|role| role.mentionable),
    })
}
