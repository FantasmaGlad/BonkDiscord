// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::time::Duration;

use bot_knowledge::{Bonk, ReadError};
use serde::Deserialize;

pub const SOURCE: &str = "https://catalog.bonk-os.app/v2/catalog.json";
const VERIFIED: &str = ".cache/bonk/catalog/catalog.json";

#[derive(Deserialize)]
struct Listed {
    sequence: u64,
    #[serde(default)]
    saved_copy: bool,
}

pub struct Copy {
    pub text: String,
    pub is_saved: bool,
}

pub async fn read(bonk: &Bonk) -> Result<Copy, ReadError> {
    let listed = bonk
        .output(&["catalog", "list", "--json", "--quiet"])
        .await?;
    let listed: Listed = serde_json::from_str(&listed).map_err(ReadError::new)?;
    let path = bonk.home().join(VERIFIED);
    let text = tokio::fs::read_to_string(&path)
        .await
        .map_err(|error| ReadError::new(format!("{}: {error}", path.display())))?;
    let saved: Listed = serde_json::from_str(&text).map_err(ReadError::new)?;
    if saved.sequence != listed.sequence {
        return Err(ReadError::new(format!(
            "bonk lists the publication {}, and keeps the publication {}",
            listed.sequence, saved.sequence
        )));
    }
    Ok(Copy {
        text,
        is_saved: listed.saved_copy,
    })
}

pub async fn published(source: &str) -> Result<Option<String>, ReadError> {
    let source = source.to_owned();
    tokio::task::spawn_blocking(move || head(&source))
        .await
        .map_err(ReadError::new)?
        .map_err(ReadError::new)
}

fn head(source: &str) -> Result<Option<String>, ureq::Error> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .user_agent("bonk-discord")
        .build()
        .into();
    let response = agent.head(source).call()?;
    let tag = response.headers().get("etag");
    Ok(tag.and_then(|tag| tag.to_str().ok()).map(str::to_owned))
}
