use serde::Deserialize;
use std::path::PathBuf;

/// Configuration for a custom Anthropic-compatible endpoint, read from a
/// Claude Code-compatible `settings.json` file.
#[derive(Debug, Clone)]
pub struct AnthropicConfig {
    pub base_url: String,
    pub api_key: String,
    pub model: Option<String>,
    pub thinking_intensity: Option<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SettingsFile {
    #[serde(default)]
    env: EnvSection,
    model: Option<String>,
    thinking_intensity: Option<u32>,
}

#[derive(Debug, Default, Deserialize)]
struct EnvSection {
    #[serde(alias = "ANTHROPIC_BASE_URL")]
    anthropic_base_url: Option<String>,
    #[serde(alias = "ANTHROPIC_API_KEY")]
    anthropic_api_key: Option<String>,
    #[serde(alias = "ANTHROPIC_AUTH_TOKEN")]
    anthropic_auth_token: Option<String>,
}

impl AnthropicConfig {
    /// Load config from `<install_dir>/settings.json` (priority 1),
    /// falling back to `~/.claude/settings.json` (priority 2).
    ///
    /// Returns `None` if no config file is found or if required fields are missing.
    pub fn load() -> Option<Self> {
        let paths = Self::config_paths();
        log::info!(
            "[AnthropicConfig] checking {} config paths: {:?}",
            paths.len(),
            paths
        );
        for path in &paths {
            log::info!("[AnthropicConfig] trying: {}", path.display());
            match std::fs::read_to_string(path) {
                Ok(contents) => {
                    log::info!(
                        "[AnthropicConfig] file read OK, {} bytes",
                        contents.len()
                    );
                    match serde_json::from_str::<SettingsFile>(&contents) {
                        Ok(settings) => {
                            log::info!(
                                "[AnthropicConfig] JSON parsed OK. base_url={:?}, api_key={:?}, auth_token={:?}",
                                settings.env.anthropic_base_url,
                                settings.env.anthropic_api_key.is_some(),
                                settings.env.anthropic_auth_token.is_some()
                            );
                            let base_url = settings.env.anthropic_base_url?;
                            let api_key = settings
                                .env
                                .anthropic_api_key
                                .or(settings.env.anthropic_auth_token)?;
                            log::info!(
                                "[AnthropicConfig] config loaded: base_url={base_url}, api_key=***{}, model={:?}",
                                &api_key[api_key.len().saturating_sub(8)..],
                                settings.model
                            );
                            return Some(AnthropicConfig {
                                base_url,
                                api_key,
                                model: settings.model,
                                thinking_intensity: settings.thinking_intensity,
                            });
                        }
                        Err(e) => {
                            log::warn!(
                                "[AnthropicConfig] JSON parse failed for {}: {e}",
                                path.display()
                            );
                        }
                    }
                }
                Err(e) => {
                    log::info!(
                        "[AnthropicConfig] cannot read {}: {e}",
                        path.display()
                    );
                }
            }
        }
        log::warn!("[AnthropicConfig] no valid config found, will use server path");
        None
    }

    fn config_paths() -> Vec<PathBuf> {
        let mut paths = Vec::new();
        if let Some(dir) = warp_core::paths::install_dir() {
            log::info!("[AnthropicConfig] install_dir = {}", dir.display());
            paths.push(dir.join("settings.json"));
        } else {
            log::warn!("[AnthropicConfig] install_dir() returned None");
        }
        if let Some(home) = dirs::home_dir() {
            let p = home.join(".claude").join("settings.json");
            log::info!("[AnthropicConfig] home config path = {}", p.display());
            paths.push(p);
        } else {
            log::warn!("[AnthropicConfig] home_dir() returned None");
        }
        paths
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
