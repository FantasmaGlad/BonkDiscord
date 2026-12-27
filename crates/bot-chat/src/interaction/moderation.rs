// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use twilight_http::request::AuditLogReason;
use twilight_model::application::interaction::Interaction;
use twilight_model::application::interaction::application_command::CommandData;
use twilight_model::guild::Permissions;
use twilight_model::id::Id;
use twilight_model::id::marker::{MessageMarker, UserMarker};
use twilight_model::util::Timestamp;

use super::options::Options;
use crate::bot::Bot;
use crate::reply::Reply;

const BULK_DELETE_DAYS: u64 = 14;

struct Case<'a> {
    target: Id<UserMarker>,
    reason: &'a str,
}

fn required(command: &str) -> Option<Permissions> {
    Some(match command {
        "warn" | "timeout" => Permissions::MODERATE_MEMBERS,
        "kick" => Permissions::KICK_MEMBERS,
        "ban" => Permissions::BAN_MEMBERS,
        "purge" => Permissions::MANAGE_MESSAGES,
        "contributor" => Permissions::MANAGE_ROLES,
        _ => return None,
    })
}

pub(super) async fn act(
    bot: &Bot,
    interaction: &Interaction,
    data: &CommandData,
    options: &Options<'_>,
) -> Reply {
    let command = data.name.as_str();
    let Some(needed) = required(command) else {
        return Reply::private("This command is not known.");
    };
    let held = interaction.member.as_ref().and_then(|m| m.permissions);
    let Some(author) = interaction
        .author_id()
        .filter(|_| held.is_some_and(|held| allows(held, needed)))
    else {
        return Reply::private("This command needs a permission you do not have.");
    };
    let reason = options.text("reason").unwrap_or("contribution");
    if command == "purge" {
        let count = options.number("count").unwrap_or(1);
        return purge(bot, interaction, author, count, reason).await;
    }
    let Some(target) = options.member("member") else {
        return Reply::private("A member is expected.");
    };
    if target == author || is_protected(data, target) {
        return Reply::private("This member is not moderated by a command.");
    }
    let case = Case { target, reason };
    match sanction(bot, command, &case, options.number("minutes").unwrap_or(1)).await {
        Ok(done) => {
            record(bot, &format!("<@{target}> {done} by <@{author}>: {reason}")).await;
            Reply::private(format!("<@{target}> {done}."))
        }
        Err(error) => {
            tracing::warn!(%error, command, "a sanction is refused");
            Reply::private("Discord refuses. The role of the bot must be above the member's.")
        }
    }
}

fn allows(held: Permissions, needed: Permissions) -> bool {
    held.contains(Permissions::ADMINISTRATOR) || held.contains(needed)
}

fn is_protected(data: &CommandData, target: Id<UserMarker>) -> bool {
    if data.name == "contributor" {
        return false;
    }
    let resolved = data.resolved.as_ref();
    let moderates = resolved
        .and_then(|resolved| resolved.members.get(&target))
        .is_some_and(|member| allows(member.permissions, Permissions::MODERATE_MEMBERS));
    let robot = resolved
        .and_then(|resolved| resolved.users.get(&target))
        .is_some_and(|user| user.bot);
    moderates || robot
}

async fn sanction(
    bot: &Bot,
    command: &str,
    case: &Case<'_>,
    minutes: u64,
) -> Result<String, twilight_http::Error> {
    let guild = bot.settings.guild;
    let Case { target, reason } = *case;
    Ok(match command {
        "timeout" => {
            let until = in_minutes(minutes);
            bot.http
                .update_guild_member(guild, target)
                .communication_disabled_until(until)
                .reason(reason)
                .await?;
            format!("cannot write for {minutes} min")
        }
        "kick" => {
            tell(bot, case, "removed from the Bonk server").await;
            bot.http
                .remove_guild_member(guild, target)
                .reason(reason)
                .await?;
            "is removed".to_owned()
        }
        "ban" => {
            tell(bot, case, "banned from the Bonk server").await;
            bot.http.create_ban(guild, target).reason(reason).await?;
            "is banned".to_owned()
        }
        "contributor" => {
            let role = bot.settings.roles.contributor;
            bot.http
                .add_guild_member_role(guild, target, role)
                .reason(reason)
                .await?;
            "has the Contributor role".to_owned()
        }
        _ => {
            if tell(bot, case, "warned on the Bonk server").await {
                "is warned".to_owned()
            } else {
                "is warned, without a private message, which this member refuses".to_owned()
            }
        }
    })
}

async fn tell(bot: &Bot, case: &Case<'_>, what: &str) -> bool {
    let Case { target, reason } = *case;
    let text = format!("You are {what}. Reason: {reason}");
    let channel = async {
        bot.http
            .create_private_channel(target)
            .await?
            .model()
            .await
            .map_err(Box::<dyn std::error::Error + Send + Sync>::from)
    };
    match channel.await {
        Ok(channel) => bot
            .http
            .create_message(channel.id)
            .content(&text)
            .await
            .is_ok(),
        Err(_) => false,
    }
}

async fn purge(
    bot: &Bot,
    interaction: &Interaction,
    author: Id<UserMarker>,
    count: u64,
    reason: &str,
) -> Reply {
    let Some(channel) = interaction.channel.as_ref().map(|channel| channel.id) else {
        return Reply::private("This channel is not known.");
    };
    let limit = u16::try_from(count.clamp(1, 100)).unwrap_or(1);
    let found = match bot.http.channel_messages(channel).limit(limit).await {
        Ok(response) => response.models().await.unwrap_or_default(),
        Err(error) => {
            tracing::warn!(%error, "messages are not read");
            return Reply::private("The bot cannot read this channel.");
        }
    };
    let oldest = since_epoch().saturating_sub(Duration::from_secs(BULK_DELETE_DAYS * 86_400));
    let recent: Vec<Id<MessageMarker>> = found
        .iter()
        .filter(|message| {
            u64::try_from(message.timestamp.as_secs()).is_ok_and(|at| at > oldest.as_secs())
        })
        .map(|message| message.id)
        .collect();
    let deleted = match recent.as_slice() {
        [] => return Reply::private("No message younger than 14 days."),
        [one] => bot.http.delete_message(channel, *one).reason(reason).await,
        many => bot.http.delete_messages(channel, many).reason(reason).await,
    };
    if let Err(error) = deleted {
        tracing::warn!(%error, "messages are not deleted");
        return Reply::private("Discord refuses to delete these messages.");
    }
    let count = recent.len();
    record(
        bot,
        &format!("{count} messages deleted in <#{channel}> by <@{author}>: {reason}"),
    )
    .await;
    Reply::private(format!("{count} messages deleted."))
}

async fn record(bot: &Bot, line: &str) {
    bot.post(bot.settings.channels.mod_log, line).await;
}

fn since_epoch() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

fn in_minutes(minutes: u64) -> Option<Timestamp> {
    let end = since_epoch() + Duration::from_secs(minutes * 60);
    Timestamp::from_secs(i64::try_from(end.as_secs()).ok()?).ok()
}
