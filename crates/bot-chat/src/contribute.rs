// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::HashSet;

use bot_github::{ClientError, Event, Kind, Topic, TopicKey};
use bot_store::{Post, TopicId};
use sha2::{Digest, Sha256};
use twilight_model::channel::message::{AllowedMentions, MessageFlags};
use twilight_model::id::Id;
use twilight_model::id::marker::{ChannelMarker, TagMarker};

use crate::bot::Bot;
use crate::cause::cause;
use crate::claim::{Board, Card, Seat, is_claimable};
use crate::refused::{self, Sent, UNKNOWN_CHANNEL};
use crate::reply::Reply;
use crate::text;

const TITLE: usize = 100;
const BODY: usize = 1500;
const MAX_TAGS: usize = 5;
const TOLD_CLOSED: i64 = 0;
const CLAIMABLE: &str = "claimable";

struct Tag {
    id: Id<TagMarker>,
    name: String,
}

fn id_of(key: &TopicKey) -> TopicId {
    TopicId {
        repository: key.repository.clone(),
        number: key.number,
    }
}

fn digest(topic: &Topic) -> i64 {
    let mut content = Sha256::new();
    for part in [&topic.title, &topic.body].into_iter().chain(&topic.labels) {
        content.update(part.len().to_be_bytes());
        content.update(part);
    }
    if is_claimable(topic) {
        content.update(CLAIMABLE);
    }
    let mut start = [0; 8];
    start.copy_from_slice(&content.finalize()[..8]);
    i64::from_be_bytes(start)
}

fn title(topic: &Topic) -> String {
    let title = format!(
        "{} #{}: {}",
        topic.key.repository, topic.key.number, topic.title
    );
    title.chars().take(TITLE).collect()
}

fn body(topic: &Topic) -> String {
    let kind = match topic.kind {
        Kind::Issue => "Issue",
        Kind::PullRequest => "Pull request",
    };
    format!(
        "{kind} by {}: <{}>\n\n{}",
        text::plain(&topic.author),
        topic.url,
        text::foreign(&topic.body, BODY)
    )
}

fn seated(topic: &Topic, seat: Seat) -> Seat {
    match seat {
        _ if !is_claimable(topic) => Seat::Absent,
        Seat::Absent => Seat::Free,
        seat => seat,
    }
}

fn shown(topic: &Topic, seat: Seat) -> Reply {
    if seat == Seat::Absent {
        Reply::public(body(topic))
    } else {
        let card = Card {
            claim: seat.claim(),
            body: body(topic),
            url: topic.url.clone(),
        };
        card.reply()
    }
}

fn tags_of(topic: &Topic, known: &[Tag]) -> Vec<Id<TagMarker>> {
    let kind = match topic.kind {
        Kind::Issue => "issue",
        Kind::PullRequest => "pull request",
    };
    let wanted = std::iter::once(kind)
        .chain(topic.labels.iter().map(String::as_str))
        .chain([topic.key.repository.as_str()]);
    let mut tags = Vec::new();
    for name in wanted {
        if let Some(tag) = known.iter().find(|tag| tag.name.eq_ignore_ascii_case(name))
            && !tags.contains(&tag.id)
        {
            tags.push(tag.id);
        }
    }
    tags.truncate(MAX_TAGS);
    tags
}

const CATALOG_WORKFLOW: (&str, &str) = ("bonk-catalog", "publish");

impl Bot {
    pub async fn github_event(&self, event: Event) {
        match event {
            Event::Ignored => {}
            Event::Released {
                repository,
                release,
            } => self.released(&repository, release).await,
            Event::Deployed {
                repository,
                workflow,
            } => {
                if (repository.as_str(), workflow.as_str()) == CATALOG_WORKFLOW {
                    self.catalog_due.notify_one();
                }
            }
            Event::Topic(topic) => {
                if !self.settings.repositories.contains(&topic.key.repository) {
                    return;
                }
                if topic.merged {
                    self.merged(&topic).await;
                }
                let mut board = self.forum.lock().await;
                self.follow(&mut board, &topic).await;
            }
        }
    }

    pub async fn sync_forum(&self) {
        let mut board = self.forum.lock().await;
        let mut open = HashSet::new();
        let mut read = HashSet::new();
        for repository in &self.settings.repositories {
            let topics = match self.github.open_topics(repository).await {
                Ok(topics) => topics,
                Err(error) => {
                    tracing::warn!(
                        error = cause(&error),
                        repository,
                        "open topics are not read"
                    );
                    continue;
                }
            };
            read.insert(repository);
            for topic in topics {
                open.insert(id_of(&topic.key));
                self.follow(&mut board, &topic).await;
            }
        }
        for (id, _) in self.store.posts() {
            if read.contains(&id.repository) && !open.contains(&id) {
                self.close_missing(&mut board, &id).await;
            }
        }
    }

    async fn close_missing(&self, board: &mut Board, id: &TopicId) {
        match self.github.topic(&id.repository, id.number).await {
            Ok(topic) if topic.open => {}
            Ok(topic) => self.follow(board, &topic).await,
            Err(ClientError::NotFound) => self.forget(board, id).await,
            Err(error) => tracing::warn!(error = cause(&error), "a closed topic is not read"),
        }
    }

    async fn forget(&self, board: &mut Board, id: &TopicId) {
        let Some(post) = self.store.post(id) else {
            return;
        };
        match self.clear(board, post.thread).await {
            Ok(()) => self.store.forget_post(id),
            Err(error) => tracing::warn!(error = cause(&*error), "a claim is not erased"),
        }
    }

    async fn follow(&self, board: &mut Board, topic: &Topic) {
        let id = id_of(&topic.key);
        let done = match (self.store.post(&id), topic.open) {
            (None, false) => Ok(()),
            (None, true) => self.open_post(board, &id, topic).await,
            (Some(post), false) => self.close_post(board, &id, topic, post).await,
            (Some(post), true) if post.digest == digest(topic) => {
                self.offer(topic, post.thread).await;
                Ok(())
            }
            (Some(post), true) => self.update_post(board, &id, topic, post).await,
        };
        let Err(error) = done else { return };
        let missing = error.downcast_ref().and_then(refused::code) == Some(UNKNOWN_CHANNEL);
        if missing && self.store.post(&id).is_some() {
            tracing::info!(
                repository = id.repository,
                number = id.number,
                "a post was removed"
            );
            self.store.forget_post(&id);
        } else {
            tracing::warn!(
                error = cause(&*error),
                repository = id.repository,
                number = id.number,
                "a post is not updated"
            );
        }
    }

    async fn known_tags(&self) -> Sent<Vec<Tag>> {
        let forum = self
            .http
            .channel(self.settings.channels.contribute)
            .await?
            .model()
            .await?;
        let tags = forum.available_tags.unwrap_or_default();
        Ok(tags
            .into_iter()
            .map(|tag| Tag {
                id: tag.id,
                name: tag.name,
            })
            .collect())
    }

    async fn open_post(&self, board: &mut Board, id: &TopicId, topic: &Topic) -> Sent<()> {
        let tags = tags_of(topic, &self.known_tags().await?);
        let seat = seated(topic, Seat::Absent);
        let reply = shown(topic, seat);
        let thread = self
            .http
            .create_forum_thread(self.settings.channels.contribute, &title(topic))
            .applied_tags(&tags)
            .message()
            .content(&reply.content())
            .components(&reply.components())
            .flags(MessageFlags::SUPPRESS_EMBEDS)
            .allowed_mentions(Some(&AllowedMentions::default()))
            .await?
            .model()
            .await?;
        let post = Post {
            thread: thread.channel.id.get(),
            digest: digest(topic),
        };
        self.store.save_post(id, post);
        board.insert(post.thread, seat);
        self.offer(topic, post.thread).await;
        Ok(())
    }

    async fn update_post(
        &self,
        board: &mut Board,
        id: &TopicId,
        topic: &Topic,
        post: Post,
    ) -> Sent<()> {
        let tags = tags_of(topic, &self.known_tags().await?);
        let thread: Id<ChannelMarker> = Id::new(post.thread);
        self.http
            .update_thread(thread)
            .archived(false)
            .name(&title(topic))
            .applied_tags(Some(&tags))
            .await?;
        let seat = if is_claimable(topic) {
            seated(topic, self.seat_on(board, post.thread).await?)
        } else {
            Seat::Absent
        };
        self.edit(post.thread, &shown(topic, seat)).await?;
        board.insert(post.thread, seat);
        let digest = digest(topic);
        self.store.save_post(id, Post { digest, ..post });
        self.offer(topic, post.thread).await;
        Ok(())
    }

    async fn close_post(
        &self,
        board: &mut Board,
        id: &TopicId,
        topic: &Topic,
        post: Post,
    ) -> Sent<()> {
        let thread: Id<ChannelMarker> = Id::new(post.thread);
        let end = match (topic.kind, topic.merged) {
            (Kind::PullRequest, true) => "Merged on GitHub.",
            _ => "Closed on GitHub.",
        };
        if post.digest != TOLD_CLOSED {
            self.http.create_message(thread).content(end).await?;
            let digest = TOLD_CLOSED;
            self.store.save_post(id, Post { digest, ..post });
        }
        self.clear(board, post.thread).await?;
        self.http
            .update_thread(thread)
            .archived(true)
            .locked(true)
            .await?;
        self.store.forget_post(id);
        Ok(())
    }

    async fn offer(&self, topic: &Topic, thread: u64) {
        let Some(role) = self.settings.roles.claims.filter(|_| is_claimable(topic)) else {
            return;
        };
        let key = format!("{} {} claimable", topic.key.repository, topic.key.number);
        let mentions = AllowedMentions {
            roles: vec![role],
            ..AllowedMentions::default()
        };
        let line = format!("<@&{role}>, this issue can be claimed.");
        if !self.store.is_announced(&key) && self.call(Id::new(thread), &line, &mentions).await {
            self.store.announced(&key);
        }
    }
}
