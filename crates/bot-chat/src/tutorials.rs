// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_knowledge::Guide;
use bot_text::Language;
use twilight_model::channel::message::{AllowedMentions, MessageFlags, MessageType};
use twilight_model::id::Id;
use twilight_model::id::marker::ChannelMarker;

use crate::bot::Bot;
use crate::cause::cause;
use crate::refused::Sent;

const READ: u16 = 100;

pub(crate) fn title(guide: &Guide, language: Language) -> &str {
    language.data("guide", &guide.id, &guide.title)
}

pub(crate) fn summary(guide: &Guide, language: Language) -> &str {
    language.data("about", &guide.id, &guide.summary)
}

impl Bot {
    pub async fn sync_tutorials(&self) -> bool {
        let Some(channel) = self.settings.channels.tutorials else {
            return true;
        };
        if self.settings.channels.has_another_use(channel) {
            tracing::error!(%channel, "the channel of the guides has another use, and gets no guide");
            return true;
        }
        let done = self.keep_tutorials(channel).await;
        if let Err(error) = &done {
            tracing::warn!(
                error = cause(&**error),
                "the guides are not kept in their channel"
            );
        }
        done.is_ok()
    }

    fn tutorial(&self, guide: &Guide) -> String {
        let parts = Language::all().map(|language| {
            format!(
                "**{}**\n{}\n<{}>",
                title(guide, language),
                summary(guide, language),
                self.knowledge.guides.link(guide, language.id())
            )
        });
        parts.collect::<Vec<_>>().join("\n\n")
    }

    async fn keep_tutorials(&self, channel: Id<ChannelMarker>) -> Sent<()> {
        let asked = self.http.channel_messages(channel).limit(READ);
        let mut known = asked.await?.models().await?;
        if known.len() >= usize::from(READ) {
            return Err("the channel holds too many messages to find the guides".into());
        }
        let own = self.settings.application.get();
        let mark = self.knowledge.guides.index(Language::ENGLISH.id());
        let mark = format!("<{mark}");
        known.retain(|said| {
            said.author.id.get() == own
                && said.kind == MessageType::Regular
                && said.content.contains(&mark)
        });
        known.reverse();
        for guide in self.knowledge.guides.all() {
            let text = self.tutorial(guide);
            let link = self.knowledge.guides.link(guide, Language::ENGLISH.id());
            let link = format!("<{link}>");
            match known.iter().position(|said| said.content.contains(&link)) {
                None => {
                    self.http
                        .create_message(channel)
                        .content(&text)
                        .flags(MessageFlags::SUPPRESS_EMBEDS)
                        .allowed_mentions(Some(&AllowedMentions::default()))
                        .await?;
                }
                Some(at) => {
                    let said = known.remove(at);
                    if said.content != text {
                        self.http
                            .update_message(channel, said.id)
                            .content(Some(&text))
                            .allowed_mentions(Some(&AllowedMentions::default()))
                            .await?;
                    }
                }
            }
        }
        for extra in known {
            self.http.delete_message(channel, extra.id).await?;
        }
        Ok(())
    }
}
