use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Claro,
    Oscuro,
    Dracula,
    Catppuccin,
}

impl Theme {
    pub const ALL: [Theme; 4] = [
        Theme::Claro,
        Theme::Oscuro,
        Theme::Dracula,
        Theme::Catppuccin,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Theme::Claro => "Claro",
            Theme::Oscuro => "Oscuro",
            Theme::Dracula => "Dracula",
            Theme::Catppuccin => "Catppuccin",
        }
    }

    pub fn to_index(self) -> u32 {
        match self {
            Theme::Claro => 0,
            Theme::Oscuro => 1,
            Theme::Dracula => 2,
            Theme::Catppuccin => 3,
        }
    }

    pub fn from_index(index: u32) -> Self {
        match index {
            0 => Theme::Claro,
            1 => Theme::Oscuro,
            2 => Theme::Dracula,
            3 => Theme::Catppuccin,
            _ => Theme::Oscuro,
        }
    }
}

impl Default for Theme {
    fn default() -> Self {
        Theme::Oscuro
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub theme: Theme,
    pub font_family: String,
    pub font_size: u32,
    pub zoom_percent: u32,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: Theme::Oscuro,
            font_family: "Sans".to_string(),
            font_size: 14,
            zoom_percent: 100,
        }
    }
}

impl AppConfig {
    pub fn config_path() -> PathBuf {
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("notas").join("config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(contents) = fs::read_to_string(&path) {
            if let Ok(mut cfg) = serde_json::from_str::<Self>(&contents) {
                cfg.font_size = cfg.font_size.clamp(8, 72);
                cfg.zoom_percent = cfg.zoom_percent.clamp(50, 300);
                return cfg;
            }
        }
        Self::default()
    }

    pub fn save(&self) {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
        }
    }
}
