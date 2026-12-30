// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

mod answer;
mod api;
mod badge;
mod examples;
mod feeds;
mod github;
mod interactions;
mod moved;
mod pager;
mod period;
mod state;
mod visitors;

use std::sync::Arc;
use std::time::Instant;

use axum::Router;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::{HeaderValue, header};
use axum::middleware::{from_fn, from_fn_with_state, map_response};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get, post};
use bot_chat::Bot;
use bot_core::Limiter;

pub use interactions::{PublicKey, PublicKeyError};
pub use visitors::visitors;

const POLICY: &str = "default-src 'none'; frame-ancestors 'none'";
const NOT_INDEXED: &str = "User-agent: *\nDisallow: /\n";

pub(crate) type Shared = State<Arc<Service>>;

#[derive(Debug, Clone, Default)]
pub struct Hashes {
    pub bot: String,
    pub bonk: String,
}

pub struct Service {
    pub bot: Arc<Bot>,
    pub public_key: PublicKey,
    pub github_secret: Vec<u8>,
    pub started: Instant,
    pub version: &'static str,
    pub hashes: Hashes,
    pub visitors: Limiter,
}

fn data(service: &Arc<Service>) -> Router<Arc<Service>> {
    let limit = from_fn_with_state(Arc::clone(service), visitors::limit);
    Router::new()
        .route("/api", get(api::status))
        .route("/api/service", get(api::service))
        .route("/api/cli", get(api::cli))
        .route("/api/examples", get(examples::every))
        .route("/api/images", get(api::images))
        .route("/api/hash/{sha256}", get(api::hash))
        .route("/api/changes", get(api::changes))
        .route("/api/incidents", get(api::incidents))
        .route("/api/", any(answer::missing))
        .route("/api/{*unknown}", any(answer::missing))
        .layer(limit)
        .route("/ping", get(state::ping))
        .layer(from_fn(answer::open))
}

fn files() -> Router<Arc<Service>> {
    Router::new()
        .route("/badge.svg", get(badge::state))
        .route("/badge/commands.svg", get(badge::commands))
        .route("/badge/servers.svg", get(badge::servers))
        .route("/catalog.atom", get(feeds::catalog))
        .route("/incidents.atom", get(feeds::incidents))
        .route("/robots.txt", get(robots))
}

fn webhooks() -> Router<Arc<Service>> {
    let discord = post(interactions::receive);
    let github = post(github::receive);
    Router::new()
        .route(
            "/interactions",
            discord.layer(DefaultBodyLimit::max(interactions::LARGEST)),
        )
        .route(
            "/github",
            github.layer(DefaultBodyLimit::max(github::LARGEST)),
        )
}

pub fn router(service: Arc<Service>) -> Router {
    data(&service)
        .merge(files())
        .merge(webhooks())
        .merge(moved::pages())
        .fallback(answer::missing)
        .layer(map_response(protect))
        .with_state(service)
}

async fn robots() -> impl IntoResponse {
    let hour = [(header::CACHE_CONTROL, "public, max-age=3600")];
    (hour, NOT_INDEXED)
}

async fn protect(mut response: Response) -> Response {
    let headers = response.headers_mut();
    for (name, value) in [
        (header::CONTENT_SECURITY_POLICY, POLICY),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, "no-referrer"),
        (header::HeaderName::from_static("x-robots-tag"), "noindex"),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    response
}
