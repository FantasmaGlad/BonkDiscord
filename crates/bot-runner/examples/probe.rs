// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

const PAUSE: Duration = Duration::from_secs(10);

fn main() {
    let last = std::env::args().next_back().unwrap_or_default();
    match last.parse::<SocketAddr>().map(TcpStream::connect) {
        Ok(Ok(_)) => println!("reached"),
        Ok(Err(error)) => println!("not reached: {error}"),
        Err(_) => std::thread::sleep(PAUSE),
    }
}
