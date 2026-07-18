use anyhow::{Result, anyhow};
use serde::Deserialize;
use tokio::process::{Child, Command};

pub struct Obscura {
    child: Option<Child>,
    pub websocket_url: Option<String>,
}

impl Default for Obscura {
    fn default() -> Self {
        Self {
            child: None,
            websocket_url: None,
        }
    }
}

#[derive(Deserialize, Debug)]
struct ObscuraTarget {
    #[serde(rename = "webSocketDebuggerUrl")]
    websocket_url: String,
}

impl Obscura {
    pub async fn spawn(&mut self, path: &str) -> Result<()> {
        let child = Command::new(path)
            .args(["serve", "--stealth", "--port", "9222"])
            .spawn()?;

        println!("\nStarting Obscura on port 9222\n");

        self.child = Some(child);
        Ok(())
    }

    pub async fn fetch_websocket_url(&mut self) -> Result<()> {
        let req = reqwest::get("http://127.0.0.1:9222/devtools/browser/json/list").await?;

        let text = &req.text().await?;

        let json: Vec<ObscuraTarget> = serde_json::from_str(text)?;
        self.websocket_url = Some(
            json.into_iter()
                .next()
                .map(|t| t.websocket_url)
                .ok_or_else(|| anyhow!("obscura returned no targets"))?,
        );
        Ok(())
    }

    pub fn kill(&mut self) {
        let Some(child) = &mut self.child else {
            return;
        };
        let _ = child.start_kill();
        self.child = None;
    }
}
