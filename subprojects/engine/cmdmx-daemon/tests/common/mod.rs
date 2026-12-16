//! What the tests of the real binary share.

use std::net::TcpStream;
use std::time::{Duration, Instant};

use serde_json::Value;
use tungstenite::{Message, WebSocket};

/// FIX-95: waits until the daemon has indexed its library (LIB-13). Until then it refuses what needs
/// the library with "library is loading", so a test that asks once waits for an answer that never
/// comes. That takes no time without the QLC+ set, as in CI, and most of a second with it. Call it
/// after the snapshot: the messages that arrive meanwhile are dropped.
pub fn library_loaded(ws: &mut WebSocket<TcpStream>) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < deadline {
        let ask = r#"{"v":1,"cmd":"library.manufacturers"}"#;
        ws.send(Message::Text(ask.into())).unwrap();
        loop {
            let Message::Text(t) = ws.read().unwrap() else {
                continue;
            };
            let m: Value = serde_json::from_str(&t).unwrap();
            if m["type"] == "library.manufacturers" {
                return;
            }
            if m["type"] == "error" {
                let text = m["message"].as_str().unwrap_or_default();
                assert!(text.contains("library is loading"), "{m}");
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("the library never loaded");
}
