// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::sync::Arc;

use axum::Router;
use axum::extract::State;
use axum::http::{HeaderMap, Uri, header};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::get;

use crate::answer::missing;
use crate::period::PERIODS;
use crate::{Service, Shared};

const PAGES: [&str; 18] = [
    "/",
    "/usage",
    "/versions",
    "/incidents",
    "/catalog",
    "/catalog/{sequence}",
    "/cli",
    "/cli/{name}",
    "/errors",
    "/errors/{name}",
    "/machines",
    "/machines/{id}",
    "/discord",
    "/developers",
    "/terms",
    "/privacy",
    "/join",
    "/map",
];

pub(crate) fn pages() -> Router<Arc<Service>> {
    PAGES.into_iter().fold(Router::new(), |pages, former| {
        pages.route(former, get(page))
    })
}

fn is_a_later_page(number: &str) -> bool {
    number.parse::<u32>().is_ok_and(|number| number > 1)
}

fn is_a_later_period(id: &str) -> bool {
    PERIODS[1..].iter().any(|period| period.id == id)
}

fn address(former: &Uri) -> String {
    let path = former.path().trim_end_matches('/');
    let mut asked = former.query().unwrap_or_default().split('&');
    let part = asked.find_map(|asked| match asked.split_once('=')? {
        ("page", number) if is_a_later_page(number) => Some(format!("page/{number}/")),
        ("period", id) if path.is_empty() && is_a_later_period(id) => Some(format!("period/{id}/")),
        _ => None,
    });
    format!("{path}/{}", part.unwrap_or_default())
}

async fn page(State(service): Shared, headers: HeaderMap, former: Uri) -> Response {
    let site = &service.bot.settings.site;
    let host = headers
        .get(header::HOST)
        .and_then(|host| host.to_str().ok());
    if host.is_some() && host == site.strip_prefix("https://") {
        return missing().await;
    }
    Redirect::permanent(&format!("{site}{}", address(&former))).into_response()
}
