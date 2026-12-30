// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_core::moment;
use serde_json::{Value, json};

pub fn image(id: usize, family: &str, version: &str, arch: &str) -> Value {
    json!({"id": format!("{family}-{version}-{arch}"), "family": family, "name": family, "version": version,
        "arch": arch, "channel": "stable", "homepage": "https://example.org/", "kind": "live", "status": "online",
        "url": format!("https://example.org/{family}-{version}-{arch}.iso"), "sha256": format!("{id:064x}"), "size_bytes": 2_000_000_000u64})
}

pub fn catalog(sequence: u64, images: &[Value]) -> String {
    json!({"sequence": sequence, "expires_unix": sequence + 1000, "images": images,
        "families": [{"id": "debian", "name": "Debian", "uses": ["server"]}, {"id": "fedora", "name": "Fedora", "uses": ["server", "beginner"]}],
        "taxonomy": {"uses": [{"id": "server", "en": "Servers", "fr": "Serveurs"}]}})
    .to_string()
}

pub fn two_publications() -> (String, String) {
    let now = moment::now();
    let kept = image(1, "debian", "13", "aarch64");
    let first = catalog(
        now - 60,
        &[kept.clone(), image(2, "fedora", "43", "x86_64")],
    );
    let second = catalog(now + 1, &[kept, image(3, "fedora", "44", "x86_64")]);
    (first, second)
}
