mod driver_state;
mod obscura;

use std::time::Duration;

use anyhow::{Result, anyhow};
use scraper::Html;
use serde_json::json;
use tokio::{
    sync::{mpsc, oneshot},
    time,
};

use driver_state::{CdpResp, DriverCmd, DriverState};

pub struct WebDriver {
    cmd: mpsc::Sender<DriverCmd>,
    loop_handle: tokio::task::JoinHandle<()>,
    obscura_path: String,
}

impl WebDriver {
    pub fn new(obscura_path: impl Into<String>) -> Self {
        let (cmd, cmd_rx) = mpsc::channel::<DriverCmd>(32);
        let state = DriverState::new();

        let handle = tokio::spawn(state.run(cmd_rx));

        let driver = Self {
            cmd,
            loop_handle: handle,
            obscura_path: obscura_path.into(),
        };

        driver
    }

    async fn send_cdp(
        &self,
        method: impl Into<String>,
        params: serde_json::Value,
    ) -> anyhow::Result<CdpResp> {
        let (reply, cmd_rx) = oneshot::channel();
        self.cmd
            .send(DriverCmd::SendCdp {
                reply,
                method: method.into(),
                params,
            })
            .await?;

        cmd_rx.await?
    }

    async fn launch_obscura(&self) -> anyhow::Result<()> {
        let (reply, cmd_rx) = oneshot::channel();
        self.cmd
            .send(DriverCmd::LaunchObscura {
                reply,
                obscura_path: self.obscura_path.clone(),
            })
            .await?;

        cmd_rx.await?
    }

    pub async fn launch(&self, url: Option<String>) -> Result<()> {
        self.launch_obscura().await?;

        let resp = self.send_cdp("Target.createTarget", json!({})).await?;

        let target_id = resp
            .result
            .ok_or_else(|| anyhow!("CDP createTarget response missing result"))?["targetId"]
            .as_str()
            .ok_or_else(|| anyhow!("target_id is not a string"))?
            .to_string();

        let resp = self
            .send_cdp("Target.attachToTarget", json!({ "targetId": target_id  }))
            .await?;

        let session_id = resp
            .result
            .ok_or_else(|| anyhow!("CDP attachToTarget response missing result"))?["sessionId"]
            .as_str()
            .ok_or_else(|| anyhow!("session_id is not a string"))?
            .to_string();

        let (reply, cmd_rx) = oneshot::channel();
        self.cmd
            .send(DriverCmd::SetSessionId {
                reply,
                session_id: Some(session_id.clone()),
            })
            .await?;

        cmd_rx.await??;

        self.send_cdp("Page.setLifecycleEventsEnabled", json!({"enabled": true}))
            .await?;

        if let Some(url) = url {
            let (reply, cmd_rx) = oneshot::channel();
            self.cmd.send(DriverCmd::WaitForIdle(reply)).await?;

            self.send_cdp("Page.navigate", json!({"url": url})).await?;

            time::timeout(Duration::from_secs(10), cmd_rx).await??;
        }
        Ok(())
    }

    pub async fn evaluate_expression(
        &self,
        expression: impl Into<String>,
    ) -> Result<Option<String>> {
        let resp = self
            .send_cdp(
                "Runtime.evaluate",
                json!({
                    "expression": expression.into(),
                    "returnByValue": true
                }),
            )
            .await?;

        let Some(result) = resp.result else {
            return Ok(None);
        };

        let value = result["result"]["value"].as_str();
        Ok(value.map(|v| v.to_string()))
    }

    pub async fn query_element(&self, selector: impl Into<String>) -> Result<Option<Html>> {
        let value = self
            .evaluate_expression(format!(
                "document.querySelector(\"{}\").outerHTML",
                selector.into()
            ))
            .await?;
        Ok(value.map(|v| Html::parse_fragment(&v)))
    }

    pub async fn query_element_text(&self, selector: impl Into<String>) -> Result<Option<String>> {
        self.evaluate_expression(format!(
            "document.querySelector(\"{}\").innerText",
            selector.into()
        ))
        .await
    }

    pub async fn get_parent_by_text(&self, label: &str) -> Result<Option<Html>> {
        let value = self.evaluate_expression(format!(
            "[...document.querySelectorAll('*')].find(el => el.textContent.trim() === '{}' && el.children.length === 0).parentElement?.outerHTML",
            label
        )).await?;
        Ok(value.map(|v| Html::parse_fragment(&v)))
    }

    pub async fn title(&self) -> Result<Option<String>> {
        self.evaluate_expression("document.title").await
    }

    pub async fn quit(self) -> Result<()> {
        let (cmd_tx, cmd_rx) = oneshot::channel();

        self.cmd.send(DriverCmd::Quit(cmd_tx)).await?;

        self.loop_handle.await?;

        cmd_rx.await?;
        Ok(())
    }
}
