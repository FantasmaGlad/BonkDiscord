// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::IntoResponse;
use bot_catalog::Catalog;
use bot_core::{Component, moment};
use bot_store::Incident;
use serde_json::json;

use crate::{Service, Shared};

impl Service {
    pub(crate) fn status(&self) -> &'static str {
        if self.bot.is_connected() {
            "ok"
        } else {
            "disconnected"
        }
    }

    pub(crate) fn running_since(&self) -> u64 {
        moment::before(self.started.elapsed())
    }

    pub(crate) fn catalog(&self) -> Option<Arc<Catalog>> {
        let catalog = self.bot.knowledge.catalog();
        catalog.is_loaded().then_some(catalog)
    }

    pub(crate) fn works(&self, component: Component) -> Option<bool> {
        let checks = self.bot.checks.read();
        checks.get(&component).map(|check| check.works)
    }

    pub(crate) fn latest_incidents(&self) -> Vec<Incident> {
        let mut incidents = self.bot.store.health().incidents().to_vec();
        incidents.sort_by_key(|incident| std::cmp::Reverse(incident.started));
        incidents
    }
}

pub(crate) async fn ping(State(service): Shared) -> impl IntoResponse {
    let status = service.status();
    let code = if status == "ok" {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (
        code,
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({"status": status, "version": service.version})),
    )
}
