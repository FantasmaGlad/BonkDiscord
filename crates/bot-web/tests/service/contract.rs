// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::time::Duration;

use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, Request, StatusCode};
use bot_core::moment;
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::support::{Fault, INVITE, Service, folder, service};

const EXAMPLES: usize = 20;
const MACHINES: usize = 6;

async fn read(service: &Service, path: &str) -> Result<(StatusCode, HeaderMap, Value), Fault> {
    let request = Request::get(path).body(Body::empty())?;
    let answer = service.router.clone().oneshot(request).await?;
    let (status, headers) = (answer.status(), answer.headers().clone());
    let body = to_bytes(answer.into_body(), 4 << 20).await?;
    let body = serde_json::from_slice(&body).map_err(|error| format!("{path}: {error}"))?;
    Ok((status, headers, body))
}

async fn answered(service: &Service, path: &str) -> Result<Value, Fault> {
    let (status, headers, body) = read(service, path).await?;
    assert_eq!(status, StatusCode::OK, "{path}: {body}");
    assert_eq!(headers["access-control-allow-origin"], "*");
    assert_eq!(headers["cache-control"], "public, max-age=60");
    Ok(body)
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn fields(value: &Value) -> Vec<&str> {
    let object = value.as_object().into_iter().flatten();
    object.map(|(name, _)| name.as_str()).collect()
}

#[tokio::test]
async fn the_state_gives_its_start_and_the_usage_of_every_period() -> Result<(), Fault> {
    let service = service("periods").await?;
    let silent = answered(&service, "/api").await?;
    assert_eq!(
        silent["usage"],
        json!([
            {"id": "24h", "hours": 1, "values": vec![0; 24]},
            {"id": "7d", "hours": 6, "values": vec![0; 28]},
            {"id": "30d", "hours": 24, "values": vec![0; 30]},
        ])
    );
    let (now, hour) = (moment::now(), moment::hour_now());
    let started = silent["started"].as_u64().ok_or("no start")?;
    assert!((now - 60..=now).contains(&started), "{started}, {now}");
    tokio::time::sleep(Duration::from_millis(1100)).await;
    service.bot.store.count("run", hour);
    service.bot.store.count("run", hour - 50);
    let state = answered(&service, "/api").await?;
    assert_eq!(state["schema_version"], 4);
    assert_eq!(state["started"], started, "the start moves");
    for (at, slots, hours, ages) in [
        (0, 24, 1, &[0][..]),
        (1, 28, 6, &[0, 50][..]),
        (2, 30, 24, &[0, 50][..]),
    ] {
        let mut values = vec![0; slots];
        for age in ages {
            let slot = usize::try_from(hour / hours - (hour - age) / hours)?;
            values[slots - 1 - slot] += 1;
        }
        assert_eq!(state["usage"][at]["values"], json!(values), "{at}");
    }
    assert_eq!(state["commands_last_day"], state["usage"][0]["values"]);
    Ok(())
}

#[tokio::test]
async fn the_service_gives_its_links_and_its_limits() -> Result<(), Fault> {
    let limits = json!({"burst": 60, "per_minute": 60});
    let closed = service("service-alone").await?;
    assert_eq!(
        answered(&closed, "/api/service").await?,
        json!({"schema_version": 1, "site": "https://example.org", "invite": null, "install": null,
            "limits": limits, "tolerated_minutes": 2})
    );
    let open = service("open-service").await?;
    assert_eq!(
        answered(&open, "/api/service").await?,
        json!({"schema_version": 1, "site": "https://example.org", "invite": INVITE,
            "install": "https://discord.com/oauth2/authorize?client_id=100",
            "limits": limits, "tolerated_minutes": 2})
    );
    Ok(())
}

#[tokio::test]
async fn the_reference_names_the_files_of_each_machine() -> Result<(), Fault> {
    let service = service("samples").await?;
    let reference = answered(&service, "/api/cli").await?;
    assert_eq!(reference["schema_version"], 1);
    assert_eq!(
        reference["samples"],
        json!([
            "SHA256SUMS",
            "disc-only.iso",
            "linux.iso",
            "linux.iso.xz",
            "notes.txt",
            "truncated.iso"
        ])
    );
    Ok(())
}

#[tokio::test]
async fn every_example_is_given_as_its_page_shows_it() -> Result<(), Fault> {
    let service = service("played").await?;
    let answer = answered(&service, "/api/examples").await?;
    assert_eq!(
        fields(&answer),
        ["bonk", "commands", "machines", "schema_version"]
    );
    assert_eq!(answer["schema_version"], 1);
    assert_eq!(answer["bonk"], service.bot.knowledge.version.as_str());
    let commands = answer["commands"].as_array().ok_or("no command")?;
    let machines = answer["machines"].as_array().ok_or("no machine")?;
    assert_eq!((commands.len(), machines.len()), (EXAMPLES, MACHINES));
    let mut shown = Vec::new();
    for (known, played) in service.bot.knowledge.examples.all().iter().zip(commands) {
        assert_eq!(fields(played).len(), 6, "{played}");
        assert_eq!(played["command"], known.command);
        assert_eq!(played["machine"], known.machine);
        assert_eq!(played["run"], known.run);
        shown.push((format!("/cli/{}", known.command.replace(' ', "-")), played));
    }
    let all = service.bot.simulator.machines().all();
    for (known, played) in all.iter().zip(machines) {
        assert_eq!(
            fields(played),
            ["ending", "exit_code", "machine", "run", "transcript"]
        );
        assert_eq!(played["machine"], known.id);
        assert_eq!(played["run"], "bonk list --all");
        shown.push((format!("/machines/{}", known.id), played));
    }
    let mut compared = 0;
    for (path, played) in shown {
        assert_eq!(played["exit_code"], 0, "{played}");
        assert_eq!(played["ending"], "exit", "{played}");
        let transcript = played["transcript"].as_str().ok_or("no transcript")?;
        assert!(transcript.starts_with("$ bonk "), "{transcript}");
        let (status, page) = service.get(&path).await?;
        if status == StatusCode::NOT_FOUND {
            continue;
        }
        let block = format!("<pre tabindex=\"0\">{}</pre>", escaped(transcript));
        assert!(page.contains(&block), "{path}: {transcript}");
        compared += 1;
    }
    assert_eq!(compared, MACHINES + 1, "every machine, and bonk list");
    let texts = answer.to_string();
    assert!(!texts.contains("&lt;") && !texts.contains("&#39;") && !texts.contains("&quot;"));
    Ok(())
}

#[tokio::test]
async fn one_example_that_does_not_answer_refuses_them_all() -> Result<(), Fault> {
    let name = "one-machine-down";
    let service = service(name).await?;
    let capture = folder(name).join("captures/windows-laptop.json");
    let kept = std::fs::read(&capture)?;
    std::fs::remove_file(&capture)?;
    let (status, headers, body) = read(&service, "/api/examples").await?;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(headers["cache-control"], "no-store");
    assert_eq!(headers["access-control-allow-origin"], "*");
    assert_eq!(body, json!({"error": "an example does not answer"}));
    let (status, page) = service.get("/machines/windows-laptop").await?;
    assert_eq!(status, StatusCode::OK);
    assert!(page.contains("The simulation does not answer. Try again in a moment."));
    std::fs::write(&capture, kept)?;
    let answer = answered(&service, "/api/examples").await?;
    let machines = answer["machines"].as_array().map(Vec::len);
    assert_eq!(machines, Some(MACHINES), "a failure is kept");
    Ok(())
}

#[tokio::test]
async fn the_examples_count_against_the_limit_of_a_visitor() -> Result<(), Fault> {
    let service = service("examples-limit").await?;
    let mut answers = Vec::new();
    for _ in 0..70 {
        let request = Request::get("/api/examples").header("cf-connecting-ip", "192.0.2.1");
        answers.push(service.send(request.body(Body::empty())?).await?.0);
    }
    assert_eq!(answers[0], StatusCode::OK);
    assert!(answers.contains(&StatusCode::TOO_MANY_REQUESTS));
    Ok(())
}
