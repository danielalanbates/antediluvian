//! WebSocket connection handling. Each accepted socket becomes one async task
//! that (a) forwards decoded `ClientMsg`s into the game loop and (b) drains an
//! mpsc of `ServerMsg`s back out to the socket. The game loop never touches a
//! socket directly — it only sees channels.

use crate::GameCmd;
use antediluvia_protocol::{ClientMsg, ServerMsg};
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;

/// The writer pings an idle socket this often; browsers and tungstenite
/// answer pings by themselves, so no client change is needed.
const PING_EVERY: Duration = Duration::from_secs(15);
/// A socket that sends nothing at all (not even a pong) for this long is dead
/// (Wi-Fi gone, laptop asleep). Without this the character stayed "online" and
/// the player's reconnect was refused.
const READ_TIMEOUT: Duration = Duration::from_secs(45);

pub async fn handle_connection(id: u64, stream: TcpStream, game: mpsc::UnboundedSender<GameCmd>) {
    let peer = stream.peer_addr().ok();
    let ws = match tokio_tungstenite::accept_async(stream).await {
        Ok(ws) => ws,
        Err(e) => {
            tracing::warn!(?peer, "websocket handshake failed: {e}");
            return;
        }
    };
    tracing::info!(conn = id, ?peer, "client connected");
    let (mut write, mut read) = ws.split();

    // Channel the game loop uses to push messages to this client.
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<crate::Out>();
    if game.send(GameCmd::Connect { id, out: out_tx }).is_err() {
        return;
    }

    // Writer task: serialize ServerMsgs to the socket.
    let writer = tokio::spawn(async move {
        let mut ping = tokio::time::interval(PING_EVERY);
        ping.tick().await; // the first tick fires at once
        loop {
            let out = tokio::select! {
                o = out_rx.recv() => match o {
                    Some(o) => o,
                    None => break,
                },
                _ = ping.tick() => {
                    if write.send(Message::Ping(Vec::new().into())).await.is_err() {
                        break;
                    }
                    continue;
                }
            };
            let frame = match out {
                crate::Out::Msg(msg) => match serde_json::to_string(&msg) {
                    Ok(t) => Message::Text(t.into()),
                    Err(e) => {
                        tracing::error!("serialize ServerMsg: {e}");
                        continue;
                    }
                },
                // Pre-assembled JSON snapshot frame (C15).
                crate::Out::Raw(t) => Message::Text(t.into()),
                // Binary delta snapshot frame (B11).
                crate::Out::Bin(b) => Message::Binary(b.into()),
            };
            if write.send(frame).await.is_err() {
                break;
            }
        }
        let _ = write.close().await;
    });

    // Reader loop: decode ClientMsgs and forward to the game loop.
    loop {
        let frame = match tokio::time::timeout(READ_TIMEOUT, read.next()).await {
            Ok(Some(f)) => f,
            Ok(None) => break,
            Err(_) => {
                tracing::info!(conn = id, "no traffic for {}s: dropping", READ_TIMEOUT.as_secs());
                break;
            }
        };
        match frame {
            Ok(Message::Text(txt)) => match serde_json::from_str::<ClientMsg>(&txt) {
                Ok(msg) => {
                    if game.send(GameCmd::Client { id, msg }).is_err() {
                        break;
                    }
                }
                Err(e) => tracing::debug!(conn = id, "bad client frame: {e}"),
            },
            Ok(Message::Close(_)) => break,
            Ok(Message::Ping(_)) | Ok(Message::Pong(_)) => {}
            Ok(_) => {}
            Err(e) => {
                tracing::debug!(conn = id, "read error: {e}");
                break;
            }
        }
    }

    let _ = game.send(GameCmd::Disconnect { id });
    writer.abort();
    tracing::info!(conn = id, "client disconnected");
}
