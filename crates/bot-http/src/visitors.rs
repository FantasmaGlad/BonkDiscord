// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::hash::{DefaultHasher, Hash, Hasher};
use std::net::IpAddr;
use std::time::{Duration, Instant};

use axum::extract::{Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use bot_core::Limiter;

use crate::Shared;
use crate::answer::refuse;

pub(crate) const BURST: u32 = 60;
pub(crate) const PER_MINUTE: u32 = 60;

#[must_use]
pub fn visitors() -> Limiter {
    Limiter::new(BURST, Duration::from_secs(60) / PER_MINUTE)
}

fn network(address: IpAddr) -> u64 {
    let mut hasher = DefaultHasher::new();
    match address {
        IpAddr::V4(address) => address.octets().hash(&mut hasher),
        IpAddr::V6(address) => address.segments()[..4].hash(&mut hasher),
    }
    hasher.finish()
}

fn visitor(headers: &HeaderMap) -> Option<u64> {
    let address = headers.get("cf-connecting-ip")?.to_str().ok()?;
    address.parse().ok().map(network)
}

pub(crate) async fn limit(State(service): Shared, request: Request, next: Next) -> Response {
    let admitted = visitor(request.headers()).map_or(Ok(()), |visitor| {
        service.visitors.admit(visitor, Instant::now())
    });
    let Err(wait) = admitted else {
        return next.run(request).await;
    };
    let seconds = (wait.as_secs() + 1).to_string();
    let retry = [
        (header::RETRY_AFTER, seconds),
        (header::CACHE_CONTROL, "no-store".to_owned()),
    ];
    let refusal = refuse(StatusCode::TOO_MANY_REQUESTS, "too many requests");
    (retry, refusal).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_network_of_ipv6_is_one_visitor() -> Result<(), std::net::AddrParseError> {
        let read = |text: &str| text.parse().map(network);
        assert_eq!(read("2001:db8:1:2::1")?, read("2001:db8:1:2:ffff::9")?);
        assert_ne!(read("2001:db8:1:2::1")?, read("2001:db8:1:3::1")?);
        assert_ne!(read("192.0.2.1")?, read("192.0.2.2")?);
        Ok(())
    }
}
