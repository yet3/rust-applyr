use std::fs;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Default)]
pub struct Config {
    db_path: Option<String>,
    obscura_binary: Option<String>,
}

impl Config {
    pub fn path() -> Option<std::path::PathBuf> {
        dirs_next::home_dir().map(|d| d.join(".config/applyr.json"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::path().filter(|p| p.exists()) else {
            return Self::default();
        };

        let Ok(content) = fs::read_to_string(&path) else {
            eprintln!("warning: could not read config at {}", path.display());
            return Self::default();
        };

        match serde_json::from_str(&content) {
            Ok(config) => config,
            Err(e) => {
                eprintln!("warning: failed to parse config at {}: {e}", path.display());
                Self::default()
            }
        }
    }

    pub fn save(&self) -> Result<(), std::io::Error> {
        let path = Self::path().expect("could not determine config path");
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let content = serde_json::to_string_pretty(self).expect("failed to serialize config");
        fs::write(path, content)
    }

    pub fn db_path(&self) -> String {
        if let Some(ref path) = self.db_path {
            return path.clone();
        }

        let Ok(exe) = std::env::current_exe() else {
            return "./applyr.db".into();
        };

        let Some(dir) = exe.parent() else {
            return "./applyr.db".into();
        };

        dir.join("applyr.db")
            .to_string_lossy()
            .into_owned()
    }

    pub fn obscura_binary(&self) -> String {
        if let Some(ref path) = self.obscura_binary {
            return path.clone();
        }

        let Ok(exe) = std::env::current_exe() else {
            eprintln!("warning: could not determine executable path, falling back to ./obscura");
            return "./obscura".into();
        };

        let Some(dir) = exe.parent() else {
            return "./obscura".into();
        };

        let path = dir.join("obscura");
        if !path.exists() {
            eprintln!(
                "warning: obscura binary not found at {}.\n\
                 Set the correct path in the config file: {}",
                path.display(),
                Config::path().map(|p| p.display().to_string()).unwrap_or_default(),
            );
        }

        path.to_string_lossy().into_owned()
    }
}
