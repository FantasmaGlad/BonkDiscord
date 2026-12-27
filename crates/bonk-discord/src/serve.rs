// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::sync::Arc;
use std::time::{Duration, Instant};

use bot_chat::{Bot, Parts, hour_now, listen};
use bot_store::Store;
use bot_web::{PublicKey, Site, router};
use tokio::net::TcpListener;
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::watch;
use twilight_http::Client;

use crate::Fault;
use crate::assembly;
use crate::config::{Config, credential};
use crate::supervisor::notify;
use crate::upkeep;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const FAREWELL: Duration = Duration::from_secs(5);

pub(crate) async fn serve(config: Config) -> Result<(), Fault> {
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .map_err(|_| "the TLS provider is already set")?;
    let token = credential("discord-token")?;
    let listener = TcpListener::bind(config.listen).await?;
    let bonk = assembly::bonk(&config.paths);
    let site = site(config, &token).await?;
    let bot = Arc::clone(&site.bot);
    let (stop, stopped) = watch::channel(false);
    let mut stopping = stopped.clone();
    let server = axum::serve(listener, router(site)).with_graceful_shutdown(async move {
        let _ = stopping.changed().await;
    });
    let server = tokio::spawn(server.into_future());
    bot.register_commands().await?;
    let gateway = tokio::spawn(listen(Arc::clone(&bot), token, stopped));
    let upkeep = upkeep::start(&bot, bonk);
    notify("READY=1");
    let running = &bot.knowledge.version;
    bot.log(&format!(
        "Version {VERSION} is running, with bonk {running}."
    ))
    .await;
    wait_for_the_end().await?;
    notify("STOPPING=1");
    let _ = stop.send(true);
    for task in upkeep {
        task.abort();
    }
    let _ = tokio::time::timeout(FAREWELL, gateway).await;
    let _ = tokio::time::timeout(FAREWELL, server).await;
    bot.store.close();
    Ok(())
}

async fn site(config: Config, token: &str) -> Result<Arc<Site>, Fault> {
    let bot = Bot::new(Parts {
        knowledge: assembly::knowledge(&config.paths).await?,
        simulator: assembly::simulator(&config.paths)?,
        store: Store::open(&config.paths.state.join("bot.sqlite"), hour_now())?,
        http: Client::new(token.to_owned()),
        github: bot_github::Client::new(bot_github::API, &config.discord.owner),
        settings: config.discord,
    });
    bot.restore_catalog();
    Ok(Arc::new(Site {
        bot: Arc::new(bot),
        public_key: PublicKey::parse(&config.public_key)?,
        github_secret: credential("github-webhook")?.into_bytes(),
        indexed: config.indexed,
        started: Instant::now(),
        version: VERSION,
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
