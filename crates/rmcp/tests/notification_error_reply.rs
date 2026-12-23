#![cfg(all(feature = "server", feature = "client"))]

use std::time::Duration;

use rmcp::{ServerHandler, ServiceExt};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

struct Server;
impl ServerHandler for Server {}

/// Sends `line` to a running server after the handshake, then a ping, and
/// returns everything the server wrote before the ping's reply.
async fn replies_to(line: &str) -> Vec<Value> {
    tokio::task::LocalSet::new().run_until(exchange(line)).await
}

async fn exchange(line: &str) -> Vec<Value> {
    let (server_io, client_io) = tokio::io::duplex(65536);
    let server = tokio::task::spawn_local(async move {
        let running = Server.serve(server_io).await.unwrap();
        let _ = running.waiting().await;
    });
    let (read, mut write) = tokio::io::split(client_io);
    let mut lines = BufReader::new(read).lines();
    let init = json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
        "protocolVersion":"2025-11-25","capabilities":{},
        "clientInfo":{"name":"probe","version":"0"}}});
    write.write_all(format!("{init}\n").as_bytes()).await.unwrap();
    let first: Value = serde_json::from_str(&lines.next_line().await.unwrap().unwrap()).unwrap();
    assert_eq!(first["id"], 1, "{first}");
    assert!(first.get("result").is_some(), "{first}");
    write
        .write_all(b"{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n")
        .await
        .unwrap();
    write.write_all(format!("{line}\n").as_bytes()).await.unwrap();
    write
        .write_all(b"{\"jsonrpc\":\"2.0\",\"id\":99,\"method\":\"ping\"}\n")
        .await
        .unwrap();
    let mut replies = Vec::new();
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let value: Value =
                serde_json::from_str(&lines.next_line().await.unwrap().unwrap()).unwrap();
            if value["id"] == 99 {
                break;
            }
            replies.push(value);
        }
    })
    .await
    .unwrap();
    server.abort();
    println!("PROBE rust | {line} | {replies:?}");
    replies
}

#[tokio::test]
async fn valid_notification_gets_no_reply() {
    let line = r#"{"jsonrpc":"2.0","method":"notifications/roots/list_changed"}"#;
    assert_eq!(replies_to(line).await, Vec::<Value>::new());
}

#[tokio::test]
async fn custom_notification_with_array_params_gets_no_reply() {
    let line = r#"{"jsonrpc":"2.0","method":"notifications/custom","params":[]}"#;
    assert_eq!(replies_to(line).await, Vec::<Value>::new());
}

#[tokio::test]
async fn cancelled_with_wrong_field_type_gets_no_reply() {
    let line = r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":{}}}"#;
    assert_eq!(replies_to(line).await, Vec::<Value>::new());
}

#[tokio::test]
async fn cancelled_with_array_params_gets_no_reply() {
    let line = r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":[]}"#;
    assert_eq!(replies_to(line).await, Vec::<Value>::new());
}

#[tokio::test]
async fn progress_with_number_params_gets_no_reply() {
    let line = r#"{"jsonrpc":"2.0","method":"notifications/progress","params":5}"#;
    assert_eq!(replies_to(line).await, Vec::<Value>::new());
}
