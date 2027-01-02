// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::time::Duration;

use twilight_model::application::interaction::application_command::CommandData;

use crate::ask::Ask;
use crate::cause::cause;
use crate::reply::Reply;
use crate::text;

const HOSTS: [&str; 2] = [
    "https://cdn.discordapp.com/",
    "https://media.discordapp.net/",
];

pub(super) async fn read(
    ask: &Ask,
    data: &CommandData,
    limit: u64,
) -> Result<Option<String>, Box<Reply>> {
    let refuse = |key: &str| Box::new(ask.refuse(key));
    let attachment = data
        .resolved
        .as_ref()
        .and_then(|resolved| resolved.attachments.values().next());
    let Some(attachment) = attachment else {
        return Ok(None);
    };
    if attachment.size > limit {
        let size = text::size(limit, ask.language);
        let text = ask.fill("file.large", &[("size", &size)]);
        return Err(Box::new(Reply::private(text)));
    }
    let url = attachment.url.clone();
    if !HOSTS.iter().any(|host| url.starts_with(host)) {
        return Err(refuse("file.foreign"));
    }
    if let Some(refusal) = ask.refusal() {
        return Err(Box::new(refusal));
    }
    match tokio::task::spawn_blocking(move || download(&url, limit)).await {
        Ok(Ok(content)) => Ok(Some(content)),
        Ok(Err(error)) => {
            tracing::warn!(error = cause(&error), "a file is not downloaded");
            Err(refuse("file.lost"))
        }
        Err(error) => {
            tracing::error!(error = cause(&error), "a download failed");
            Err(refuse("file.unread"))
        }
    }
}

fn download(url: &str, limit: u64) -> Result<String, ureq::Error> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .https_only(true)
        .max_redirects(0)
        .build()
        .into();
    agent
        .get(url)
        .call()?
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_string()
}
