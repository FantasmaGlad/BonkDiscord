// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::sync::Arc;
use std::time::{Duration, Instant};

use bot_knowledge::ErrorCode;
use bot_text::Language;
use twilight_model::channel::Message;
use twilight_model::channel::message::MessageType;
use twilight_model::id::Id;
use twilight_model::id::marker::ChannelMarker;
use twilight_model::oauth::ApplicationFlags;

use crate::bot::Bot;
use crate::cause::cause;
use crate::mention::{is_admitted, request};
use crate::refused::Sent;
use crate::reply::Reply;

pub(crate) const NO_CONTENT: &str =
    "the application has no message content intent: pasted error codes are not explained";
const MAX_CODES: usize = 3;
const PAGE: u16 = 100;
const PAGES_OF_A_THREAD: usize = 10;
const PAGES_OF_A_CHANNEL: usize = 1;
const TRIES: usize = 3;
const PAUSE: Duration = Duration::from_secs(1);

fn heading(code: &ErrorCode) -> String {
    format!("**{} ", code.code)
}

pub(crate) fn describe(bot: &Bot, language: Language, code: &ErrorCode) -> String {
    let causes: String = code
        .causes
        .iter()
        .map(|cause| format!("> {cause}\n"))
        .collect();
    let severity = bot.knowledge.codes.severity(code).id();
    let severity = language.text(&format!("severity.{severity}"));
    let exit = language.fill("explain.exit", &[("code", &code.exit_code)]);
    format!(
        "{}{}**\n{severity} {exit}\n{causes}{}",
        heading(code),
        code.title,
        code.remedy
    )
}

pub async fn answer_codes(bot: &Arc<Bot>, message: &Message) {
    if !is_heard(bot, message) {
        return;
    }
    let mut found = bot.knowledge.codes.named_in(&message.content);
    if found.is_empty() || !is_admitted(bot, message) {
        return;
    }
    let channel = message.channel_id;
    let Some(pages) = bot.pages_to_read(channel).await else {
        return;
    };
    let _turn = bot.explaining.lock().await;
    if let Err(error) = bot.forget_told(channel, pages, &mut found).await {
        tracing::warn!(error = cause(&*error), %channel, "a channel is not read, and its error code not explained");
        return;
    }
    if found.is_empty() {
        return;
    }
    let (told, others) = found.split_at(found.len().min(MAX_CODES));
    let language = bot.language_of(bot.settings.guild.get());
    let shown = told.iter().map(|code| describe(bot, language, code));
    let mut shown: Vec<String> = shown.collect();
    if !others.is_empty() {
        let others: Vec<&str> = others.iter().map(|code| code.code.as_str()).collect();
        let others = others.join(", ");
        shown.push(language.fill("explain.others", &[("codes", &others)]));
    }
    let shown = Reply::public(shown.join("\n\n"));
    let reply = told.iter().fold(shown, |reply, code| {
        let page = bot.settings.page(&format!("errors/{}", code.code));
        reply.link(&code.code, &page)
    });
    bot.reply_to(message, &reply).await;
}

fn is_heard(bot: &Bot, message: &Message) -> bool {
    !bot.settings.channels.codes.is_empty()
        && message.guild_id == Some(bot.settings.guild)
        && !message.author.bot
        && matches!(message.kind, MessageType::Regular | MessageType::Reply)
        && request(bot, message).is_none()
}

impl Bot {
    pub async fn reads_messages(&self) -> bool {
        if self.settings.channels.codes.is_empty() {
            return false;
        }
        for _ in 0..TRIES {
            match self.application_flags().await {
                Ok(flags) => {
                    let allowed = flags.intersects(
                        ApplicationFlags::GATEWAY_MESSAGE_CONTENT
                            | ApplicationFlags::GATEWAY_MESSAGE_CONTENT_LIMITED,
                    );
                    if !allowed {
                        tracing::warn!("{NO_CONTENT}");
                    }
                    return allowed;
                }
                Err(error) => tracing::warn!(
                    error = cause(&*error),
                    "the rights of the application are not read"
                ),
            }
            tokio::time::sleep(PAUSE).await;
        }
        tracing::error!("pasted error codes are not explained until the next start");
        false
    }

    async fn application_flags(&self) -> Sent<ApplicationFlags> {
        let application = self.http.current_user_application().await?.model().await?;
        Ok(application.flags.unwrap_or(ApplicationFlags::empty()))
    }

    async fn pages_to_read(&self, channel: Id<ChannelMarker>) -> Option<usize> {
        let chosen = &self.settings.channels.codes;
        if chosen.contains(&channel) {
            return Some(PAGES_OF_A_CHANNEL);
        }
        let now = Instant::now();
        if self.unheard_channels.holds(channel.get(), now) {
            return None;
        }
        let parent = match self.http.channel(channel).await {
            Ok(found) => found.model().await.ok()?.parent_id,
            Err(error) => {
                tracing::warn!(error = cause(&error), %channel, "the forum of a thread is not read");
                return None;
            }
        };
        if parent.is_some_and(|parent| chosen.contains(&parent)) {
            return Some(PAGES_OF_A_THREAD);
        }
        self.unheard_channels.put(channel.get(), now);
        None
    }

    async fn forget_told(
        &self,
        channel: Id<ChannelMarker>,
        pages: usize,
        found: &mut Vec<&ErrorCode>,
    ) -> Sent<()> {
        let own = self.settings.application.get();
        let mut oldest = None;
        for _ in 0..pages {
            let asked = self.http.channel_messages(channel);
            let page = match oldest {
                Some(oldest) => asked.before(oldest).limit(PAGE).await?,
                None => asked.limit(PAGE).await?,
            };
            let page = page.models().await?;
            for said in page.iter().filter(|said| said.author.id.get() == own) {
                let is_told = |code: &&ErrorCode| {
                    let heading = heading(code);
                    said.content.lines().any(|line| line.starts_with(&heading))
                };
                found.retain(|code| !is_told(code));
            }
            oldest = page.last().map(|said| said.id);
            if found.is_empty() || page.len() < usize::from(PAGE) {
                break;
            }
        }
        Ok(())
    }
}
