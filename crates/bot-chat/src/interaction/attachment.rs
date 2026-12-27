// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::time::Duration;

use twilight_model::application::interaction::application_command::CommandData;

use crate::bot::Bot;
use crate::reply::Reply;
use crate::text;

const HOSTS: [&str; 2] = [
    "https://cdn.discordapp.com/",
    "https://media.discordapp.net/",
];

pub(super) async fn read(
    bot: &Bot,
    author: u64,
    data: &CommandData,
    limit: u64,
) -> Result<Option<String>, Box<Reply>> {
    let refuse = |text: &str| Box::new(Reply::private(text));
    let attachment = data
        .resolved
        .as_ref()
        .and_then(|resolved| resolved.attachments.values().next());
    let Some(attachment) = attachment else {
        return Ok(None);
    };
    if attachment.size > limit {
        return Err(refuse(&format!(
            "The file is larger than {}.",
            text::size(limit)
        )));
    }
    let url = attachment.url.clone();
    if !HOSTS.iter().any(|host| url.starts_with(host)) {
        return Err(refuse(
            "The file is not hosted by Discord. Attach it to the command.",
        ));
    }
    if let Some(refusal) = bot.refusal(author) {
        return Err(Box::new(refusal));
    }
    match tokio::task::spawn_blocking(move || download(&url, limit)).await {
        Ok(Ok(content)) => Ok(Some(content)),
        Ok(Err(error)) => {
            tracing::warn!(%error, "a file is not downloaded");
            Err(refuse("Discord did not return the file. Send it again."))
        }
        Err(error) => {
            tracing::error!(%error, "a download failed");
            Err(refuse("The file could not be read. Send it again."))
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
