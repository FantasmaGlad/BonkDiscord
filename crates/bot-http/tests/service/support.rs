// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use bot_chat::{Bot, Parts, Settings};
use bot_core::Knowledge;
use bot_core::moment::{self, hour_now};
use bot_http::{Hashes, PublicKey, router, visitors};
use bot_knowledge::{Bonk, Codes, Examples, Guides, Reference, Setup};
use bot_simulation::{Capacity, Machines, Sandbox, Simulator};
use bot_store::Store;
use ed25519_dalek::{Signer, SigningKey};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::world::repeats_an_id;

pub type Fault = Box<dyn Error + Send + Sync>;

pub const GUILD: &str = "200";
pub const INVITE: &str = "https://discord.gg/example";
pub const SECRET: &[u8] = b"webhook secret";

pub struct Service {
    pub router: Router,
    pub bot: Arc<Bot>,
    key: SigningKey,
}

fn data(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data")
        .join(name)
}

fn program(variable: &str) -> Result<PathBuf, Fault> {
    std::env::var_os(variable)
        .map(PathBuf::from)
        .ok_or_else(|| format!("{variable} names no program: see .github/scripts/tools.sh").into())
}

fn settings(name: &str) -> Result<Settings, Fault> {
    let invite = name.contains("open").then_some(INVITE);
    let claims = (name == "claim-role").then_some("10");
    let shared = name == "tutorials-shared";
    let tutorials = if shared { "8" } else { "45" };
    let codes = if name == "no-codes" {
        json!([])
    } else {
        json!(["40", "41"])
    };
    Ok(serde_json::from_value(json!({
        "application": "100", "guild": GUILD, "site": "https://example.org",
        "address": "https://bot.example.org", "owner": "nobody",
        "product": "Bonk", "repositories": ["Bonk"], "default_machine": "linux-laptop", "invite": invite, "installable": invite.is_some(), "blocked": ["666"],
        "channels": {"announcements": "1", "github_feed": "2", "contribute": "3", "bot_log": "5", "catalog": "8", "codes": codes, "tutorials": tutorials},
        "roles": {"releases": "7", "catalog": "9", "claims": claims}
    }))?)
}

pub async fn service(name: &str) -> Result<Service, Fault> {
    let nowhere = "http://127.0.0.1:9";
    let http = twilight_http::Client::builder()
        .proxy("127.0.0.1:9".to_owned(), true)
        .build();
    service_with(name, http, nowhere).await
}

pub fn folder(name: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join(name)
}

pub fn fresh(name: &str) -> Result<(), Fault> {
    let folder = folder(name);
    if folder.exists() {
        std::fs::remove_dir_all(&folder)?;
    }
    Ok(std::fs::create_dir_all(&folder)?)
}

fn simulator(folder: &Path) -> Result<Simulator, Fault> {
    let machines = Machines::load(&data("machines"))?;
    let sandbox = Sandbox::prepare(
        &program("BONK")?,
        &program("BOT_RUNNER")?,
        &data("samples"),
        &folder.join("captures"),
        &machines,
    )?;
    let capacity = Capacity {
        parallel: std::thread::available_parallelism()?.get(),
        waiting: 1000,
        cached: 1024,
    };
    Ok(Simulator::new(machines, sandbox, capacity))
}

pub async fn bot(name: &str, http: twilight_http::Client, github: &str) -> Result<Bot, Fault> {
    let folder = folder(name);
    let bonk = Bonk::new(&program("BONK")?, &folder);
    let read = |name: &str| std::fs::read_to_string(data(name));
    Ok(Bot::new(Parts {
        settings: settings(name)?,
        knowledge: Knowledge::new(
            bonk.version().await?,
            Codes::read(&bonk).await?.graded(&read("severity.toml")?)?,
            Reference::read(&bonk, &["list", "backup"]).await?,
            Setup::parse(&read("packages.toml")?, &read("downloads.toml")?)?,
            Examples::parse(&read("examples.toml")?)?,
            Guides::parse(&read("guides.toml")?)?,
        ),
        simulator: simulator(&folder)?,
        store: Store::open(&folder.join("bot.sqlite"), hour_now())?,
        http,
        github: bot_github::Client::new(github, "nobody"),
    }))
}

pub async fn service_with(
    name: &str,
    http: twilight_http::Client,
    github: &str,
) -> Result<Service, Fault> {
    fresh(name)?;
    let bot = Arc::new(bot(name, http, github).await?);
    bot.settle_home();
    serving(bot)
}

pub fn serving(bot: Arc<Bot>) -> Result<Service, Fault> {
    let key = SigningKey::from_bytes(&[7; 32]);
    let public = hex(key.verifying_key().as_bytes());
    let served = bot_http::Service {
        bot: Arc::clone(&bot),
        public_key: PublicKey::parse(&public)?,
        github_secret: SECRET.to_vec(),
        started: Instant::now(),
        version: "0.0.0",
        hashes: Hashes::default(),
        visitors: visitors(),
    };
    Ok(Service {
        router: router(Arc::new(served)),
        bot,
        key,
    })
}

pub async fn announce(bot: &Arc<Bot>, later: u64) {
    bot.plan();
    bot.tell_followers(|| {}).await;
    bot.deliver(moment::now() + later).await;
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn command(author: u64, name: &str, options: &[(&str, &str)]) -> Value {
    let options: Vec<Value> = options
        .iter()
        .map(|(name, value)| json!({"name": name, "type": 3, "value": value}))
        .collect();
    interaction(
        author,
        2,
        "0",
        json!({"id": "1", "type": 1, "name": name, "options": options}),
    )
}

pub fn interaction(author: u64, kind: u8, permissions: &str, data: Value) -> Value {
    static LAST: AtomicU64 = AtomicU64::new(0);
    let id = LAST.fetch_add(1, Ordering::Relaxed) + 1;
    json!({
        "application_id": "100", "id": id.to_string(), "token": "t", "type": kind, "version": 1, "guild_id": GUILD,
        "attachment_size_limit": 10_485_760, "entitlements": [], "authorizing_integration_owners": {"0": GUILD},
        "context": 0, "locale": "en-US", "data": data,
        "member": {
            "avatar": null, "communication_disabled_until": null, "deaf": false, "flags": 0,
            "joined_at": "2026-01-01T00:00:00.000000+00:00", "mute": false, "nick": null, "pending": false,
            "permissions": permissions, "premium_since": null, "roles": [],
            "user": {"id": author.to_string(), "username": "ada", "avatar": null, "discriminator": "0"}
        }
    })
}

pub fn click(author: u64, id: &str, chosen: &[&str]) -> Value {
    let kind = if chosen.is_empty() { 2 } else { 3 };
    let data = json!({"component_type": kind, "custom_id": id, "values": chosen});
    interaction(author, 3, "0", data)
}

pub fn buttons(answer: &Value) -> Vec<String> {
    let rows = answer["data"]["components"]
        .as_array()
        .into_iter()
        .flatten();
    rows.flat_map(|row| row["components"].as_array().into_iter().flatten())
        .filter_map(|part| part["custom_id"].as_str().map(str::to_owned))
        .collect()
}

impl Service {
    pub async fn send(&self, request: Request<Body>) -> Result<(StatusCode, String), Fault> {
        let response = self.router.clone().oneshot(request).await?;
        let status = response.status();
        let body = to_bytes(response.into_body(), 4 << 20).await?;
        Ok((status, String::from_utf8(body.to_vec())?))
    }

    pub async fn get(&self, path: &str) -> Result<(StatusCode, String), Fault> {
        self.send(Request::get(path).body(Body::empty())?).await
    }

    pub async fn signed(&self, body: Vec<u8>) -> Result<(StatusCode, String), Fault> {
        let at = SystemTime::now()
            .duration_since(UNIX_EPOCH)?
            .as_secs()
            .to_string();
        let signature = self.key.sign(&[at.as_bytes(), &body].concat());
        let request = Request::post("/interactions")
            .header("x-signature-ed25519", hex(&signature.to_bytes()))
            .header("x-signature-timestamp", at)
            .body(Body::from(body))?;
        self.send(request).await
    }

    pub async fn interact(&self, interaction: &Value) -> Result<Value, Fault> {
        let (status, body) = self.signed(serde_json::to_vec(interaction)?).await?;
        if status != StatusCode::OK {
            return Err(format!("{status}: {body}").into());
        }
        let answer: Value = serde_json::from_str(&body)?;
        if repeats_an_id(&answer["data"]) {
            return Err(format!("two components share an identifier: {body}").into());
        }
        Ok(answer)
    }
}

pub fn text(answer: &Value) -> &str {
    answer["data"]["content"].as_str().unwrap_or_default()
}

pub fn is_private(answer: &Value) -> bool {
    answer["data"]["flags"]
        .as_u64()
        .is_some_and(|flags| flags & 64 != 0)
}
