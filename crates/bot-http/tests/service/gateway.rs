// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::sync::Arc;
use std::time::Duration;

use bot_chat::listen;
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;

use crate::journal::Journal;
use crate::pasted::message;
use crate::support::{Fault, GUILD};
use crate::websocket::Line;
use crate::world::World;

const CONTENT: u64 = 1 << 15;
const DISALLOWED: u16 = 4014;
const SECRET: &str = "KX-7781";

struct Gateway {
    address: String,
    events: mpsc::UnboundedSender<Value>,
    asked: mpsc::UnboundedReceiver<u64>,
}

fn dispatch(name: &str, sequence: u64, data: &Value) -> Value {
    json!({"op": 0, "t": name, "s": sequence, "d": data})
}

fn ready(address: &str) -> Value {
    json!({"v": 10, "application": {"id": "100", "flags": 0}, "guilds": [{"id": GUILD, "unavailable": true}],
        "resume_gateway_url": address, "session_id": "s",
        "user": {"id": "100", "username": "bonk", "discriminator": "0000", "avatar": null, "bot": true, "mfa_enabled": false}})
}

async fn serve(
    listener: TcpListener,
    address: String,
    refuses: bool,
    asked: mpsc::UnboundedSender<u64>,
    mut events: mpsc::UnboundedReceiver<Value>,
) -> Result<(), Fault> {
    loop {
        let mut line = Line::accept(listener.accept().await?.0).await?;
        line.say(&json!({"op": 10, "d": {"heartbeat_interval": 45_000}}))
            .await?;
        let intents = loop {
            let heard = line.hear().await?.unwrap_or_default();
            if heard["op"] == 2 {
                break heard["d"]["intents"].as_u64().ok_or("no intent")?;
            }
        };
        asked.send(intents)?;
        if refuses && intents & CONTENT != 0 {
            line.close(DISALLOWED).await?;
            continue;
        }
        line.say(&dispatch("READY", 1, &ready(&address))).await?;
        let mut sequence = 1;
        while let Some(event) = events.recv().await {
            sequence += 1;
            line.say(&dispatch("MESSAGE_CREATE", sequence, &event))
                .await?;
        }
        return Ok(());
    }
}

impl Gateway {
    async fn open(refuses: bool) -> Result<Self, Fault> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = format!("ws://{}", listener.local_addr()?);
        let (events, sent) = mpsc::unbounded_channel();
        let (heard, asked) = mpsc::unbounded_channel();
        tokio::spawn(serve(listener, address.clone(), refuses, heard, sent));
        Ok(Self {
            address,
            events,
            asked,
        })
    }

    async fn intents(&mut self) -> Result<u64, Fault> {
        let patience = Duration::from_secs(20);
        let asked = tokio::time::timeout(patience, self.asked.recv()).await?;
        Ok(asked.ok_or("the gateway is gone")?)
    }
}

async fn answered(world: &World, channel: u64) -> Result<Value, Fault> {
    for _ in 0..200 {
        let said = world.rooms(|rooms| rooms.read(channel));
        if let Some(said) = said.first() {
            return Ok(said.clone());
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    Err("no answer".into())
}

async fn start(
    name: &str,
    gateway: &Gateway,
) -> Result<(World, watch::Sender<bool>, JoinHandle<()>), Fault> {
    let (world, service) = World::open(name).await?;
    world.application_flags(1 << 18);
    let (stop, stopped) = watch::channel(false);
    let address = Some(gateway.address.clone());
    let bot = Arc::clone(&service.bot);
    let task = tokio::spawn(listen(bot, "Bot token".to_owned(), address, stopped));
    Ok((world, stop, task))
}

#[tokio::test]
async fn an_event_that_is_not_readable_leaves_no_text_in_the_journal() -> Result<(), Fault> {
    let (journal, _guard) = Journal::open();
    let mut gateway = Gateway::open(false).await?;
    let (world, stop, task) = start("gateway-unread", &gateway).await?;
    assert_ne!(gateway.intents().await? & CONTENT, 0);
    let embed = json!({"title": SECRET, "description": SECRET});
    let poll = json!({"question": {"text": SECRET}, "answers": [], "allow_multiselect": false, "expiry": null});
    let color = json!({"type": "rich", "color": SECRET});
    for (field, unread) in [
        ("embeds", json!([embed])),
        ("poll", poll),
        ("embeds", json!([color])),
        ("id", json!(SECRET)),
    ] {
        let mut wrong = message(2, 41, &format!("serial {SECRET}"));
        wrong[field] = unread;
        gateway.events.send(wrong)?;
    }
    gateway.events.send(message(2, 41, "then E4001"))?;
    let said = answered(&world, 41).await?;
    assert!(
        said["content"]
            .as_str()
            .is_some_and(|c| c.contains("E4001"))
    );
    let lines = journal.take("");
    let unread = |why: &str| lines.iter().filter(|line| line.contains(why)).count();
    assert_eq!(
        unread("an event of the gateway is not readable"),
        4,
        "{lines:?}"
    );
    assert_eq!(unread("missing field `type`"), 1, "{lines:?}");
    assert_eq!(unread("missing field `layout_type`"), 1, "{lines:?}");
    assert_eq!(unread(SECRET), 0, "{lines:?}");
    stop.send(true)?;
    drop(gateway);
    task.abort();
    Ok(())
}

#[tokio::test]
async fn a_right_withdrawn_while_running_keeps_the_mentions() -> Result<(), Fault> {
    let (journal, _guard) = Journal::open();
    let mut gateway = Gateway::open(true).await?;
    let (world, stop, task) = start("gateway-withdrawn", &gateway).await?;
    assert_ne!(gateway.intents().await? & CONTENT, 0);
    assert_eq!(gateway.intents().await? & CONTENT, 0);
    gateway.events.send(message(2, 41, "<@100>"))?;
    let said = answered(&world, 41).await?;
    let said = said["content"].as_str().unwrap_or_default();
    assert!(said.contains("Write a command after the mention"), "{said}");
    assert_eq!(journal.take("no message content intent").len(), 1);
    stop.send(true)?;
    drop(gateway);
    task.abort();
    Ok(())
}
