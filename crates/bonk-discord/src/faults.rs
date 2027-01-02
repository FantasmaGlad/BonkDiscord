// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_core::ended;
use tokio::task::{JoinError, JoinHandle, JoinSet};

use crate::Fault;

pub(crate) async fn first_fault<T>(
    server: &mut JoinHandle<T>,
    gateway: &mut JoinHandle<()>,
    loops: &mut JoinSet<&'static str>,
) -> Fault {
    tokio::select! {
        _ = server => "the web server stopped".into(),
        error = failure(gateway) => format!("the gateway failed: {}", ended(&error)).into(),
        end = loops.join_next() => match end {
            Some(Ok(name)) => format!("a loop stopped: {name}").into(),
            Some(Err(error)) => format!("a loop failed: {}", ended(&error)).into(),
            None => "no loop runs".into(),
        },
    }
}

async fn failure(task: &mut JoinHandle<()>) -> JoinError {
    match task.await {
        Ok(()) => std::future::pending().await,
        Err(error) => error,
    }
}

#[cfg(test)]
mod tests {
    use std::future::pending;
    use std::time::Duration;

    use super::*;

    const PATIENCE: Duration = Duration::from_millis(100);

    struct Parts {
        server: JoinHandle<()>,
        gateway: JoinHandle<()>,
        loops: JoinSet<&'static str>,
    }

    impl Parts {
        fn running() -> Self {
            let mut loops = JoinSet::new();
            loops.spawn(pending());
            Self {
                server: tokio::spawn(pending()),
                gateway: tokio::spawn(pending()),
                loops,
            }
        }

        async fn fault(&mut self) -> Option<String> {
            let fault = first_fault(&mut self.server, &mut self.gateway, &mut self.loops);
            let fault = tokio::time::timeout(PATIENCE, fault).await;
            fault.ok().map(|fault| fault.to_string())
        }
    }

    #[tokio::test]
    async fn a_gateway_closed_for_good_leaves_the_service_up() {
        let mut parts = Parts::running();
        parts.gateway = tokio::spawn(async {});
        assert_eq!(parts.fault().await, None);
        let mut parts = Parts::running();
        parts.gateway = tokio::spawn(async {});
        parts.server.abort();
        let fault = parts.fault().await;
        assert_eq!(fault.as_deref(), Some("the web server stopped"));
    }

    #[tokio::test]
    async fn a_part_that_fails_ends_the_service() {
        let mut parts = Parts::running();
        assert_eq!(parts.fault().await, None);
        parts.gateway.abort();
        let fault = parts.fault().await.unwrap_or_default();
        assert!(fault.starts_with("the gateway failed"), "{fault}");
        let mut parts = Parts::running();
        parts.loops.spawn(async { "catalog" });
        let fault = parts.fault().await.unwrap_or_default();
        assert!(fault.contains("catalog"), "{fault}");
    }
}
