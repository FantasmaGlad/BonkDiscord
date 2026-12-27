// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bot_chat::{Bot, Parts, listen};
use bot_core::moment::hour_now;
use bot_store::Store;
use bot_web::{Hashes, PublicKey, Site, router, visitors};
use sha2::{Digest, Sha256};
use tokio::net::TcpListener;
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::watch;
use tokio::task::JoinSet;
use twilight_http::Client;

use crate::Fault;
use crate::assembly;
use crate::config::{Config, credential};
use crate::pulse::{Pulse, keep_alive};
use crate::supervisor::notify;
use crate::upkeep::{self, register};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const FAREWELL: Duration = Duration::from_secs(5);

pub(crate) async fn serve(config: Config) -> Result<(), Fault> {
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .map_err(|_| "the TLS provider is already set")?;
    let token = credential("discord-token")?;
    let listener = TcpListener::bind(config.listen).await?;
    let bonk = assembly::bonk(&config.paths);
    let copies = config.paths.state.join("copies");
    fs::create_dir_all(&copies)?;
    let site = site(config, &token).await?;
    let bot = Arc::clone(&site.bot);
    let (stop, stopped) = watch::channel(false);
    let mut stopping = stopped.clone();
    let server = axum::serve(listener, router(site)).with_graceful_shutdown(async move {
        let _ = stopping.changed().await;
    });
    let mut tasks = JoinSet::new();
    let pulse = Pulse::new(Instant::now());
    let greeting = Arc::clone(&bot);
    let greet = tokio::spawn(async move {
        register(Arc::clone(&greeting)).await;
        let running = &greeting.knowledge.version;
        let line = format!("Version {VERSION} is running, with bonk {running}.");
        greeting.log(&line).await;
    });
    let server = tokio::spawn(server.into_future());
    let gateway = tokio::spawn(listen(Arc::clone(&bot), token, stopped));
    upkeep::start(&mut tasks, &bot, bonk, &pulse, copies);
    let store = Arc::clone(&bot);
    tasks.spawn(keep_alive(pulse, move || store.store.is_writing()));
    notify("READY=1");
    let (mut server, mut gateway) = (server, gateway);
    let end = tokio::select! {
        end = wait_for_the_end() => end.map_err(Fault::from),
        _ = &mut server => Err("the web server stopped".into()),
        _ = &mut gateway => Err("the gateway stopped".into()),
        name = tasks.join_next() => Err(format!("a loop stopped: {name:?}").into()),
    };
    notify("STOPPING=1");
    let _ = stop.send(true);
    greet.abort();
    tasks.abort_all();
    if !gateway.is_finished() {
        let _ = tokio::time::timeout(FAREWELL, gateway).await;
    }
    if !server.is_finished() {
        let _ = tokio::time::timeout(FAREWELL, server).await;
    }
    bot.work.finish(FAREWELL).await;
    bot.store.close();
    end
}

fn sha256(path: &Path) -> std::io::Result<String> {
    let digest = Sha256::digest(fs::read(path)?);
    Ok(digest.iter().map(|byte| format!("{byte:02x}")).collect())
}

async fn site(config: Config, token: &str) -> Result<Arc<Site>, Fault> {
    let hashes = Hashes {
        bot: sha256(&std::env::current_exe()?)?,
        bonk: sha256(&config.paths.programs.join("bonk"))?,
    };
    let bot = Bot::new(Parts {
        knowledge: assembly::knowledge(&config.paths).await?,
        simulator: assembly::simulator(&config.paths)?,
        store: Store::open(&config.paths.state.join("bot.sqlite"), hour_now())?,
        http: Client::new(token.to_owned()),
        github: bot_github::Client::new(bot_github::API, &config.discord.owner),
        settings: config.discord,
    });
    bot.restore_catalog();
    bot.settle_home();
    Ok(Arc::new(Site {
        bot: Arc::new(bot),
        public_key: PublicKey::parse(&config.public_key)?,
        github_secret: credential("github-webhook")?.into_bytes(),
        indexed: config.indexed,
        started: Instant::now(),
        version: VERSION,
        hashes,
        visitors: visitors(),
    }))
}

async fn wait_for_the_end() -> std::io::Result<()> {
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    tokio::select! {
        _ = terminate.recv() => {}
        _ = interrupt.recv() => {}
    }
    Ok(())
}
