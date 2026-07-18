use std::{collections::HashMap, time::Duration};

use anyhow::{Result, anyhow, bail};
use futures_util::{
    SinkExt, StreamExt,
    stream::{Fuse, SplitSink, SplitStream},
};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::{
    net::TcpStream,
    select,
    sync::{mpsc::Receiver, oneshot::Sender},
    time,
};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{self, Error, Message},
};

use super::obscura::Obscura;

#[derive(Serialize, Deserialize, Debug)]
struct CdpRequest {
    id: u64,
    #[serde(rename = "sessionId", skip_serializing_if = "Option::is_none")]
    session_id: Option<String>,
    method: String,
    params: serde_json::Value,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct CdpResp {
    pub result: Option<Value>,
    id: Option<u64>,
    method: Option<String>,
    params: Option<Value>,
}

struct PendingReq {
    reply: Sender<Result<CdpResp>>,
}

pub enum DriverCmd {
    LaunchObscura {
        reply: Sender<Result<()>>,
        obscura_path: String,
    },
    WaitForIdle(Sender<()>),
    SendCdp {
        reply: Sender<Result<CdpResp>>,
        method: String,
        params: serde_json::Value,
    },
    SetSessionId {
        reply: Sender<Result<()>>,
        session_id: Option<String>,
    },
    Quit(Sender<()>),
}

pub struct DriverState {
    obscura: Obscura,
    ws_write: Option<SplitSink<WebSocketStream<MaybeTlsStream<TcpStream>>, Message>>,
    ws_read: Option<Fuse<SplitStream<WebSocketStream<MaybeTlsStream<TcpStream>>>>>,

    network_idle_tx: Option<Sender<()>>,

    next_id: u64,
    pending: HashMap<u64, PendingReq>,

    session_id: Option<String>,
}

enum CmdResult {
    Continue,
    Break,
}

impl DriverState {
    pub fn new() -> Self {
        Self {
            obscura: Obscura::default(),
            network_idle_tx: None,
            ws_write: None,
            ws_read: None,
            next_id: 0,
            pending: HashMap::default(),
            session_id: None,
        }
    }

    pub async fn run(mut self, mut rx: Receiver<DriverCmd>) {
        loop {
            select! {
                cmd = rx.recv() => {
                    match self.handle_cmd(cmd).await {
                        Ok(CmdResult::Continue) => {}
                        Ok(CmdResult::Break) => {
                            break;
                        }
                        Err(e) => {
                            panic!("driver command error: {e}");
                        }
                    };
                }

                msg = async {
                        match self.ws_read.as_mut() {
                            Some(r) => r.next().await,
                            None => std::future::pending().await,
                        }
                } => {
                    if let Err(e) = self.handle_cdp_msg(&msg).await {
                        panic!("cdp message error: {e}");
                    }
                }
            }
        }

        for (_, pending) in self.pending.drain() {
            let _ = pending.reply.send(Err(anyhow!(
                "driver shut down before a response was received"
            )));
        }
    }

    async fn handle_cdp_msg(
        &mut self,
        msg: &Option<tungstenite::Result<Message, Error>>,
    ) -> Result<()> {
        match msg {
            None => {
                bail!("cdp websocket stream ended unexpectedly");
            }
            Some(Err(e)) => {
                bail!("cdp websocket error: {e}");
            }
            Some(Ok(Message::Close(frame))) => {
                bail!("cdp websocket closed by remote: {frame:?}");
            }
            Some(Ok(Message::Text(text))) => {
                let js: CdpResp = serde_json::from_str(&text)?;

                if let Some(method) = &js.method {
                    if method == "Page.lifecycleEvent"
                        && let Some(params) = &js.params
                    {
                        let name = params["name"].to_string();
                        if name == "\"networkIdle\""
                            && let Some(reply) = self.network_idle_tx.take()
                        {
                            let _ = reply.send(());
                        }
                    }
                }

                if let Some(id) = js.id
                    && let Some(req) = self.pending.remove(&id)
                {
                    let _ = req.reply.send(Ok(js));
                }
            }
            Some(Ok(_)) => {}
        }

        Ok(())
    }

    async fn handle_cmd(&mut self, cmd: Option<DriverCmd>) -> Result<CmdResult> {
        let Some(cmd) = cmd else {
            return Ok(CmdResult::Break);
        };

        match cmd {
            DriverCmd::LaunchObscura {
                reply,
                obscura_path,
            } => {
                self.obscura.spawn(&obscura_path).await
                    .map_err(|e| anyhow!("failed to launch obscura from {obscura_path}: {e}"))?;
                time::sleep(Duration::from_millis(250)).await;

                self.obscura.fetch_websocket_url().await
                    .map_err(|e| anyhow!("failed to get obscura websocket URL: {e}"))?;

                let ws_url = self
                    .obscura
                    .websocket_url
                    .clone()
                    .ok_or_else(|| anyhow!("obscura websocket URL not set"))?;
                let (ws, _) = connect_async(&ws_url).await
                    .map_err(|e| anyhow!("failed to connect to obscura websocket at {ws_url}: {e}"))?;

                let (write, read) = ws.split();

                self.ws_write = Some(write);
                self.ws_read = Some(read.fuse());

                let _ = reply.send(Ok(()));
            }
            DriverCmd::SendCdp {
                reply,
                method,
                params,
            } => {
                let Some(ws_write) = &mut self.ws_write else {
                    let _ = reply.send(Err(anyhow!(
                        "cannot send CDP command: websocket not connected (LaunchObscura not called yet)"
                    )));
                    return Ok(CmdResult::Continue);
                };

                let req = CdpRequest {
                    id: self.next_id,
                    session_id: self.session_id.clone(),
                    method,
                    params,
                };

                self.pending.insert(self.next_id, PendingReq { reply });
                self.next_id += 1;

                let msg = serde_json::to_string(&req)?;
                ws_write.send(Message::Text(msg.into())).await
                    .map_err(|e| anyhow!("failed to send CDP command over websocket: {e}"))?;
            }
            DriverCmd::SetSessionId { reply, session_id } => {
                self.session_id = session_id;
                let _ = reply.send(Ok(()));
            }
            DriverCmd::WaitForIdle(reply) => {
                self.network_idle_tx = Some(reply);
            }
            DriverCmd::Quit(reply) => {
                self.obscura.kill();
                let _ = reply.send(());
                return Ok(CmdResult::Break);
            }
        }

        Ok(CmdResult::Continue)
    }
}
