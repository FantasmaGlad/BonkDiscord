// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;

use crate::support::Fault;

const KEY: &str = "sec-websocket-key:";
const SUFFIX: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const TEXT: u8 = 1;
const CLOSE: u8 = 8;

fn sha1(text: &str) -> [u8; 20] {
    let mut state: [u32; 5] = [
        0x6745_2301,
        0xEFCD_AB89,
        0x98BA_DCFE,
        0x1032_5476,
        0xC3D2_E1F0,
    ];
    let mut padded = text.as_bytes().to_vec();
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend((text.len() as u64 * 8).to_be_bytes());
    for block in padded.as_chunks::<64>().0 {
        let words = block.as_chunks::<4>().0.iter().copied();
        let mut words: Vec<u32> = words.map(u32::from_be_bytes).collect();
        for at in 16..80 {
            let mixed = words[at - 3] ^ words[at - 8] ^ words[at - 14] ^ words[at - 16];
            words.push(mixed.rotate_left(1));
        }
        let [mut a, mut b, mut c, mut d, mut e] = state;
        for (at, word) in words.into_iter().enumerate() {
            let (mixed, constant) = match at {
                0..20 => ((b & c) | (!b & d), 0x5A82_7999),
                20..40 => (b ^ c ^ d, 0x6ED9_EBA1),
                40..60 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6_u32),
            };
            let next = a.rotate_left(5).wrapping_add(mixed).wrapping_add(e);
            let next = next.wrapping_add(constant).wrapping_add(word);
            (a, b, c, d, e) = (next, a, b.rotate_left(30), c, d);
        }
        for (kept, new) in state.iter_mut().zip([a, b, c, d, e]) {
            *kept = kept.wrapping_add(new);
        }
    }
    let mut digest = [0; 20];
    for (at, word) in state.into_iter().enumerate() {
        digest[at * 4..at * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    digest
}

fn base64(bytes: &[u8]) -> String {
    let mut shown = String::new();
    for part in bytes.chunks(3) {
        let all = part
            .iter()
            .fold(0, |all, byte| all << 8 | usize::from(*byte));
        let all = all << (8 * (3 - part.len()));
        for at in 0..4 {
            let letter = LETTERS[all >> (18 - 6 * at) & 63];
            shown.push(if at <= part.len() {
                char::from(letter)
            } else {
                '='
            });
        }
    }
    shown
}

pub struct Line(BufReader<TcpStream>);

impl Line {
    pub async fn accept(stream: TcpStream) -> Result<Self, Fault> {
        let mut stream = BufReader::new(stream);
        let mut key = String::new();
        loop {
            let mut header = String::new();
            stream.read_line(&mut header).await?;
            if header.trim().is_empty() {
                break;
            }
            if header.to_ascii_lowercase().starts_with(KEY) {
                key = header[KEY.len()..].trim().to_owned();
            }
        }
        let accepted = base64(&sha1(&format!("{key}{SUFFIX}")));
        let answer = format!(
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accepted}\r\n\r\n"
        );
        stream.write_all(answer.as_bytes()).await?;
        Ok(Self(stream))
    }

    async fn send(&mut self, kind: u8, body: &[u8]) -> Result<(), Fault> {
        let mut frame = vec![0x80 | kind];
        match u8::try_from(body.len()) {
            Ok(length) if length < 126 => frame.push(length),
            _ => {
                frame.push(126);
                frame.extend(u16::try_from(body.len())?.to_be_bytes());
            }
        }
        frame.extend(body);
        Ok(self.0.write_all(&frame).await?)
    }

    pub async fn say(&mut self, event: &Value) -> Result<(), Fault> {
        self.send(TEXT, event.to_string().as_bytes()).await
    }

    pub async fn close(&mut self, code: u16) -> Result<(), Fault> {
        self.send(CLOSE, &code.to_be_bytes()).await
    }

    pub async fn hear(&mut self) -> Result<Option<Value>, Fault> {
        let mut start = [0; 2];
        self.0.read_exact(&mut start).await?;
        let length = match start[1] & 0x7f {
            126 => usize::from(self.0.read_u16().await?),
            short => usize::from(short),
        };
        let mut mask = [0; 4];
        self.0.read_exact(&mut mask).await?;
        let mut body = vec![0; length];
        self.0.read_exact(&mut body).await?;
        for (at, byte) in body.iter_mut().enumerate() {
            *byte ^= mask[at % 4];
        }
        Ok(match start[0] & 0x0f {
            TEXT => Some(serde_json::from_slice(&body)?),
            _ => None,
        })
    }
}

#[test]
fn the_key_of_the_standard_is_accepted() {
    let accepted = base64(&sha1(&format!("dGhlIHNhbXBsZSBub25jZQ=={SUFFIX}")));
    assert_eq!(accepted, "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
}
