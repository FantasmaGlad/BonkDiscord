// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use tokio::task::JoinSet;

#[derive(Default)]
pub struct Work(Mutex<JoinSet<()>>);

impl Work {
    pub fn start(&self, task: impl Future<Output = ()> + Send + 'static) {
        let mut tasks = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        while let Some(ended) = tasks.try_join_next() {
            if let Err(error) = ended {
                tracing::error!(%error, "a task failed");
            }
        }
        tasks.spawn(task);
    }

    pub async fn finish(&self, patience: Duration) {
        let mut tasks = std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner));
        let all = async { while tasks.join_next().await.is_some() {} };
        if tokio::time::timeout(patience, all).await.is_err() {
            tracing::warn!("tasks are cut by the stop");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    #[tokio::test]
    async fn a_stop_waits_for_what_is_started() {
        let (work, done) = (Work::default(), Arc::new(AtomicU32::new(0)));
        for _ in 0..3 {
            let done = Arc::clone(&done);
            work.start(async move {
                tokio::time::sleep(Duration::from_millis(30)).await;
                done.fetch_add(1, Ordering::Relaxed);
            });
        }
        work.finish(Duration::from_secs(5)).await;
        assert_eq!(done.load(Ordering::Relaxed), 3);
    }
}
