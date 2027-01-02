// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::{HashMap, HashSet};

use bot_github::{Kind, Topic};
use twilight_model::channel::Message;
use twilight_model::channel::message::component::Button;
use twilight_model::channel::message::{AllowedMentions, Component, MessageFlags};
use twilight_model::id::Id;
use twilight_model::id::marker::ChannelMarker;

use crate::bot::Bot;
use crate::cause::cause;
use crate::refused::{self, Sent, UNKNOWN_CHANNEL, UNKNOWN_MESSAGE};
use crate::reply::Reply;

const LABEL: &str = "important";
const DAY: u64 = 24 * 3600;
const LASTS: u64 = 14 * DAY;
const RECALLED: u64 = 12 * DAY;
pub(crate) const TAKE: &str = "claim:";
pub(crate) const GIVE: &str = "release:";

pub(crate) type Board = HashMap<u64, Seat>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Claim {
    pub(crate) member: u64,
    since: u64,
    recalled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Seat {
    Absent,
    Free,
    Held(Claim),
}

impl Seat {
    pub(crate) fn claim(self) -> Option<Claim> {
        match self {
            Self::Held(claim) => Some(claim),
            Self::Absent | Self::Free => None,
        }
    }
}

enum Due {
    Recall,
    End,
}

impl Claim {
    pub(crate) fn new(member: u64, now: u64) -> Self {
        Self {
            member,
            since: now,
            recalled: false,
        }
    }

    pub(crate) fn until(self) -> u64 {
        self.since + LASTS
    }

    fn due(self, now: u64) -> Option<Due> {
        let age = now.saturating_sub(self.since);
        match age {
            LASTS.. => Some(Due::End),
            RECALLED.. if !self.recalled => Some(Due::Recall),
            _ => None,
        }
    }

    fn state(self) -> String {
        let recalled = u8::from(self.recalled);
        format!("{}:{}:{recalled}", self.member, self.since)
    }

    fn parse(state: &str) -> Option<Self> {
        let mut parts = state.split(':');
        Some(Self {
            member: parts.next()?.parse().ok()?,
            since: parts.next()?.parse().ok()?,
            recalled: parts.next()? == "1",
        })
    }
}

pub(crate) fn is_claimable(topic: &Topic) -> bool {
    let mut labels = topic.labels.iter();
    topic.kind == Kind::Issue && labels.any(|label| label.eq_ignore_ascii_case(LABEL))
}

pub(crate) struct Card {
    pub(crate) claim: Option<Claim>,
    pub(crate) body: String,
    pub(crate) url: String,
}

fn buttons(message: &Message) -> impl Iterator<Item = &Button> {
    let rows = message.components.iter().filter_map(|row| match row {
        Component::ActionRow(row) => Some(&row.components),
        _ => None,
    });
    rows.flatten().filter_map(|part| match part {
        Component::Button(button) => Some(button),
        _ => None,
    })
}

impl Card {
    fn read(message: &Message) -> Option<Self> {
        let state = |button: &Button| {
            let id = button.custom_id.as_deref()?;
            id.strip_prefix(GIVE).map(str::to_owned)
        };
        let claim = Claim::parse(&buttons(message).find_map(state)?);
        let content = message.content.as_str();
        let body = match claim {
            Some(_) => content.split_once('\n').map_or("", |(_, body)| body),
            None => content,
        };
        Some(Self {
            claim,
            body: body.to_owned(),
            url: buttons(message).find_map(|button| button.url.clone())?,
        })
    }

    fn seat(&self) -> Seat {
        self.claim.map_or(Seat::Free, Seat::Held)
    }

    pub(crate) fn reply(&self) -> Reply {
        let text = match self.claim {
            Some(claim) => format!(
                "**Claimed by <@{}>**, until <t:{}:D>.\n{}",
                claim.member,
                claim.until(),
                self.body
            ),
            None => self.body.clone(),
        };
        let state = self.claim.map(Claim::state).unwrap_or_default();
        let mut reply = Reply::public(text)
            .action("Claim", TAKE.to_owned())
            .action("Release", format!("{GIVE}{state}"))
            .link("Open on GitHub", &self.url);
        reply.buttons[0].disabled = self.claim.is_some();
        reply.buttons[1].disabled = self.claim.is_none();
        reply
    }
}

impl Bot {
    pub(crate) async fn edit(&self, thread: u64, reply: &Reply) -> Sent<()> {
        let thread: Id<ChannelMarker> = Id::new(thread);
        self.http
            .update_message(thread, thread.cast())
            .content(Some(&reply.content()))
            .components(Some(&reply.components()))
            .flags(MessageFlags::SUPPRESS_EMBEDS)
            .allowed_mentions(Some(&AllowedMentions::default()))
            .await?;
        Ok(())
    }

    pub(crate) async fn card(&self, thread: u64) -> Sent<Option<Card>> {
        let thread: Id<ChannelMarker> = Id::new(thread);
        match self.http.message(thread, thread.cast()).await {
            Ok(message) => Ok(Card::read(&message.model().await?)),
            Err(error) => match refused::code(&error) {
                Some(UNKNOWN_CHANNEL | UNKNOWN_MESSAGE) => Ok(None),
                _ => Err(error.into()),
            },
        }
    }

    pub(crate) async fn seat_on(&self, board: &mut Board, thread: u64) -> Sent<Seat> {
        if let Some(known) = board.get(&thread) {
            return Ok(*known);
        }
        let card = self.card(thread).await?;
        let seat = card.map_or(Seat::Absent, |card| card.seat());
        board.insert(thread, seat);
        Ok(seat)
    }

    pub(crate) async fn read_again(&self, board: &mut Board, thread: u64) -> Sent<Seat> {
        board.remove(&thread);
        self.seat_on(board, thread).await
    }

    pub(crate) async fn load_claims(&self, board: &mut Board) {
        let posts = self.store.posts();
        let threads: HashSet<u64> = posts.iter().map(|(_, post)| post.thread).collect();
        board.retain(|thread, _| threads.contains(thread));
        for thread in threads {
            if let Err(error) = self.seat_on(board, thread).await {
                tracing::warn!(error = cause(&*error), thread, "a claim is not read");
            }
        }
    }

    pub(crate) async fn write_claim(
        &self,
        board: &mut Board,
        thread: u64,
        card: &Card,
    ) -> Sent<()> {
        board.remove(&thread);
        self.http
            .update_thread(Id::new(thread))
            .archived(false)
            .await?;
        self.edit(thread, &card.reply()).await?;
        board.insert(thread, card.seat());
        Ok(())
    }

    pub(crate) async fn clear(&self, board: &mut Board, thread: u64) -> Sent<()> {
        if self.seat_on(board, thread).await? == Seat::Absent {
            return Ok(());
        }
        if let Some(card) = self.card(thread).await? {
            self.http
                .update_thread(Id::new(thread))
                .archived(false)
                .await?;
            self.edit(thread, &Reply::public(card.body)).await?;
        }
        board.insert(thread, Seat::Absent);
        Ok(())
    }

    pub async fn review_claims(&self, now: u64) {
        let mut board = self.forum.lock().await;
        self.load_claims(&mut board).await;
        let held = board
            .iter()
            .filter_map(|(thread, seat)| Some((*thread, seat.claim()?.due(now)?)));
        for (thread, due) in held.collect::<Vec<_>>() {
            let done = match due {
                Due::Recall => self.recall(&mut board, thread).await,
                Due::End => self.end_claim(&mut board, thread).await,
            };
            if let Err(error) = done {
                tracing::warn!(error = cause(&*error), thread, "a claim is not reviewed");
            }
        }
    }

    async fn recall(&self, board: &mut Board, thread: u64) -> Sent<()> {
        let Some(mut card) = self.card(thread).await? else {
            board.insert(thread, Seat::Absent);
            return Ok(());
        };
        let Some(claim) = card.claim else {
            return Ok(());
        };
        card.claim = Some(Claim {
            recalled: true,
            ..claim
        });
        self.write_claim(board, thread, &card).await?;
        let line = format!(
            "<@{}>, your claim ends <t:{}:R>. After that, the issue can be claimed again, by you too. Press Release to free it now.",
            claim.member,
            claim.until()
        );
        let mentions = AllowedMentions {
            users: vec![Id::new(claim.member)],
            ..AllowedMentions::default()
        };
        if !self.call(Id::new(thread), &line, &mentions).await {
            card.claim = Some(claim);
            self.write_claim(board, thread, &card).await?;
        }
        Ok(())
    }

    async fn end_claim(&self, board: &mut Board, thread: u64) -> Sent<()> {
        let Some(mut card) = self.card(thread).await? else {
            board.insert(thread, Seat::Absent);
            return Ok(());
        };
        let Some(claim) = card.claim.take() else {
            return Ok(());
        };
        self.write_claim(board, thread, &card).await?;
        let (member, days) = (claim.member, LASTS / DAY);
        let line = format!(
            "The claim of <@{member}> ended after {days} days. This issue can be claimed again."
        );
        self.post(Id::new(thread), &line).await;
        Ok(())
    }
}
