// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use bot_catalog::{Catalog, Image, Query as Filter, Sum, Verdict};
use bot_chat::{Bot, listing};
use bot_core::{Component, moment};
use bot_simulation::COMMANDS;
use bot_text::Language;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::Shared;
use crate::answer::{refuse, unavailable};
use crate::pager::{Pager, Turn};
use crate::period::PERIODS;
use crate::visitors::{BURST, PER_MINUTE};

const PAGE: usize = 50;
const PUBLICATIONS: usize = 10;
const LONGEST_TEXT: usize = 100;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Images {
    system: Option<String>,
    arch: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    desktop: Option<String>,
    #[serde(rename = "use")]
    usage: Option<String>,
    max_gb: Option<u64>,
    #[serde(default)]
    text: String,
    #[serde(default)]
    page: Option<usize>,
}

fn no_catalog() -> Response {
    unavailable("no catalog is loaded")
}

pub(crate) async fn status(State(service): Shared) -> Json<Value> {
    let usage = service.bot.store.usage();
    let health = service.bot.store.health();
    let hour = moment::hour_now();
    let catalog = service.catalog();
    let catalog = catalog.as_deref();
    let parts: serde_json::Map<String, Value> = Component::ALL
        .into_iter()
        .map(|part| (part.id().to_owned(), json!(service.works(part))))
        .collect();
    let periods = PERIODS.map(|period| {
        json!({"id": period.id, "hours": period.hours, "values": period.series(&usage, hour)})
    });
    let availability = health.availability(moment::now() / 60);
    Json(json!({
        "schema_version": 4,
        "status": service.status(),
        "version": service.version,
        "bonk": service.bot.knowledge.version,
        "sha256": {"bot": service.hashes.bot, "bonk": service.hashes.bonk},
        "started": service.running_since(),
        "uptime_seconds": service.started.elapsed().as_secs(),
        "parts": parts,
        "availability_hundredths_of_percent": availability,
        "answer_ms": {"median": health.latency(hour, 50), "p99": health.latency(hour, 99)},
        "catalog": {"sequence": catalog.map(Catalog::sequence), "expires": catalog.map(Catalog::expires),
            "images": catalog.map(|known| known.images().len()), "stale": catalog.map(Catalog::stale)},
        "machines": service.bot.simulator.machines().all().len(),
        "servers": service.bot.servers(),
        "commands_all_time": usage.all_time(),
        "commands_since": usage.since().map(|hour| moment::day(hour * 3600)),
        "commands_by_name": usage.totals(),
        "commands_last_day": usage.series(hour, 24, 1),
        "usage": periods,
    }))
}

pub(crate) async fn service(State(service): Shared) -> Json<Value> {
    let settings = &service.bot.settings;
    Json(json!({
        "schema_version": 1,
        "site": settings.site,
        "invite": settings.invite,
        "install": settings.install_link(),
        "limits": {"burst": BURST, "per_minute": PER_MINUTE},
        "tolerated_minutes": Bot::TOLERATED_MINUTES,
    }))
}

pub(crate) async fn cli(State(service): Shared) -> Json<Value> {
    let bot = &service.bot;
    let knowledge = &bot.knowledge;
    let machines = bot.simulator.machines();
    let discord = listing(machines, &knowledge.setup, &bot.settings);
    let refused = COMMANDS.iter().filter_map(|rule| {
        let why = rule.refused?;
        Some(json!({"command": rule.name, "reason": Language::ENGLISH.text(&format!("reason.{}", why.id()))}))
    });
    let machines = machines
        .all()
        .iter()
        .map(|m| json!({"id": m.id, "title": m.title, "summary": m.summary, "system": m.system}));
    Json(json!({
        "schema_version": 1,
        "bonk": knowledge.version,
        "discord": discord,
        "machines": machines.collect::<Vec<_>>(),
        "samples": bot.simulator.sandbox().sample_names().collect::<Vec<_>>(),
        "commands": knowledge.reference.pages,
        "refused": refused.collect::<Vec<_>>(),
        "errors": knowledge.codes.all(),
    }))
}

fn describe(image: &Image) -> Value {
    let download = image.download.as_ref();
    json!({
        "id": image.id, "system": image.family, "name": image.name, "version": image.version,
        "edition": image.edition, "arch": image.arch, "type": image.kind, "desktop": image.desktop,
        "channel": image.channel, "released": image.released, "usb_boot": image.usb_boot,
        "ram_mb": image.ram_mb, "stale": image.is_stale(), "page": image.page(),
        "url": download.map(|d| &d.url), "sha256": download.map(|d| &d.sha256), "size_bytes": download.map(|d| d.size_bytes),
    })
}

pub(crate) async fn images(
    State(service): Shared,
    asked: Result<Query<Images>, QueryRejection>,
) -> Response {
    let Ok(Query(asked)) = asked else {
        return refuse(
            StatusCode::BAD_REQUEST,
            "a parameter is unknown or not readable",
        );
    };
    if asked.text.chars().count() > LONGEST_TEXT {
        return refuse(StatusCode::BAD_REQUEST, "text: 100 characters at most");
    }
    let Some(catalog) = service.catalog() else {
        return no_catalog();
    };
    let filter = Filter {
        system: asked.system,
        arch: asked.arch,
        kind: asked.kind,
        desktop: asked.desktop,
        usage: asked.usage,
        max_gb: asked.max_gb,
        text: asked.text,
    };
    let found = catalog.select(&filter);
    let turn = Turn { page: asked.page };
    let Some(pager) = Pager::new(&turn, found.len(), PAGE) else {
        return refuse(StatusCode::NOT_FOUND, "no such page");
    };
    let shown = pager.cut(&found).iter();
    Json(json!({
        "schema_version": 1, "sequence": catalog.sequence(), "count": found.len(), "page": pager.number, "pages": pager.pages,
        "images": shown.map(|image| describe(image)).collect::<Vec<_>>(),
    }))
    .into_response()
}

pub(crate) async fn hash(State(service): Shared, Path(sha256): Path<String>) -> Response {
    if sha256.len() != 64 || !sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return refuse(
            StatusCode::BAD_REQUEST,
            "64 hexadecimal digits are expected",
        );
    }
    let Some(catalog) = service.catalog() else {
        return no_catalog();
    };
    let sum = Sum {
        sha256: sha256.to_ascii_lowercase(),
        name: None,
    };
    let verdict = match catalog.verify(&sum, &service.bot.knowledge.history(), moment::now()) {
        Verdict::Official(image) => json!({"verdict": "official", "image": describe(image)}),
        Verdict::Expired(image) => json!({"verdict": "expired", "image": describe(image)}),
        Verdict::Former { title, sequence } => {
            json!({"verdict": "former", "title": title, "replaced_in": sequence})
        }
        Verdict::Different(_) | Verdict::Unknown => json!({"verdict": "unknown"}),
    };
    let answer = json!({"schema_version": 1, "sequence": catalog.sequence(), "expires": catalog.expires(), "sha256": sum.sha256, "result": verdict});
    Json(answer).into_response()
}

pub(crate) async fn changes(
    State(service): Shared,
    turn: Result<Query<Turn>, QueryRejection>,
) -> Response {
    let Ok(Query(turn)) = turn else {
        return refuse(StatusCode::BAD_REQUEST, "page: a number is expected");
    };
    let history = service.bot.knowledge.history();
    let latest: Vec<_> = history.iter().rev().collect();
    let Some(pager) = Pager::new(&turn, latest.len(), PUBLICATIONS) else {
        return refuse(StatusCode::NOT_FOUND, "no such page");
    };
    Json(json!({"schema_version": 1, "page": pager.number, "pages": pager.pages, "publications": pager.cut(&latest)}))
        .into_response()
}

pub(crate) async fn incidents(State(service): Shared) -> Json<Value> {
    let known = service.latest_incidents();
    let shown = known.iter().map(|incident| {
        let ended = incident.ended.map(|minute| moment::iso(minute * 60));
        json!({"part": incident.component, "started": moment::iso(incident.started * 60), "ended": ended})
    });
    Json(json!({"schema_version": 1, "incidents": shown.collect::<Vec<_>>()}))
}
