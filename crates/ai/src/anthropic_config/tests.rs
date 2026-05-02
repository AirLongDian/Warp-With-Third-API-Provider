use super::*;
use serde_json::json;

#[test]
fn deserialize_full_settings_file() {
    let json = json!({
        "env": {
            "ANTHROPIC_BASE_URL": "https://api.example.com/anthropic",
            "ANTHROPIC_API_KEY": "sk-test-key-12345"
        },
        "model": "claude-sonnet-4-6",
        "thinkingIntensity": 80
    });
    let settings: SettingsFile = serde_json::from_value(json).unwrap();
    assert_eq!(
        settings.env.anthropic_base_url.as_deref(),
        Some("https://api.example.com/anthropic")
    );
    assert_eq!(
        settings.env.anthropic_api_key.as_deref(),
        Some("sk-test-key-12345")
    );
    assert_eq!(settings.model.as_deref(), Some("claude-sonnet-4-6"));
    assert_eq!(settings.thinking_intensity, Some(80));
}

#[test]
fn deserialize_auth_token_as_api_key() {
    let json = json!({
        "env": {
            "ANTHROPIC_BASE_URL": "https://api.example.com/anthropic",
            "ANTHROPIC_AUTH_TOKEN": "sk-auth-token-abc"
        }
    });
    let settings: SettingsFile = serde_json::from_value(json).unwrap();
    assert_eq!(
        settings.env.anthropic_auth_token.as_deref(),
        Some("sk-auth-token-abc")
    );
    assert!(settings.env.anthropic_api_key.is_none());
}

#[test]
fn deserialize_minimal_settings() {
    let json = json!({
        "env": {
            "ANTHROPIC_BASE_URL": "https://api.example.com/anthropic",
            "ANTHROPIC_API_KEY": "sk-minimal"
        }
    });
    let settings: SettingsFile = serde_json::from_value(json).unwrap();
    assert_eq!(settings.model, None);
    assert_eq!(settings.thinking_intensity, None);
}

#[test]
fn deserialize_missing_env_section() {
    let json = json!({});
    let settings: SettingsFile = serde_json::from_value(json).unwrap();
    assert!(settings.env.anthropic_base_url.is_none());
    assert!(settings.env.anthropic_api_key.is_none());
}

#[test]
fn deserialize_missing_required_fields() {
    let json = json!({
        "env": {
            "ANTHROPIC_API_KEY": "sk-key-only"
        }
    });
    let settings: SettingsFile = serde_json::from_value(json).unwrap();
    assert!(settings.env.anthropic_base_url.is_none());
    // base_url is required; api_key alone is not enough
}

#[test]
fn deserialize_malformed_json() {
    let result: Result<SettingsFile, _> = serde_json::from_str("{invalid json}");
    assert!(result.is_err());
}

#[test]
fn deserialize_empty_env_object() {
    let json = json!({
        "env": {}
    });
    let settings: SettingsFile = serde_json::from_value(json).unwrap();
    assert!(settings.env.anthropic_base_url.is_none());
    assert!(settings.env.anthropic_api_key.is_none());
    assert!(settings.env.anthropic_auth_token.is_none());
}

#[test]
fn deserialize_extra_fields_preserved() {
    // Extra fields should be silently ignored by serde
    let json = json!({
        "env": {
            "ANTHROPIC_BASE_URL": "https://api.example.com/anthropic",
            "ANTHROPIC_API_KEY": "sk-test",
            "SOME_OTHER_VAR": "ignored-value"
        },
        "model": "claude-sonnet-4-6",
        "unrecognizedField": "should-be-ignored"
    });
    let settings: SettingsFile = serde_json::from_value(json).unwrap();
    assert_eq!(
        settings.env.anthropic_base_url.as_deref(),
        Some("https://api.example.com/anthropic")
    );
    assert_eq!(settings.model.as_deref(), Some("claude-sonnet-4-6"));
}

#[test]
fn load_config_from_temp_file() {
    let dir = tempfile::tempdir().unwrap();
    let settings_path = dir.path().join("settings.json");
    let json = json!({
        "env": {
            "ANTHROPIC_BASE_URL": "https://api.temp.com",
            "ANTHROPIC_API_KEY": "sk-temp-key"
        }
    });
    std::fs::write(&settings_path, serde_json::to_string(&json).unwrap()).unwrap();
    let contents = std::fs::read_to_string(&settings_path).unwrap();
    let settings: SettingsFile = serde_json::from_str(&contents).unwrap();
    assert_eq!(
        settings.env.anthropic_base_url.as_deref(),
        Some("https://api.temp.com")
    );
}

#[test]
fn auth_token_fallback_for_api_key() {
    let json = json!({
        "env": {
            "ANTHROPIC_BASE_URL": "https://api.example.com",
            "ANTHROPIC_AUTH_TOKEN": "auth-token-value"
        }
    });
    let settings: SettingsFile = serde_json::from_value(json).unwrap();
    let base_url = settings.env.anthropic_base_url.unwrap();
    let api_key = settings
        .env
        .anthropic_api_key
        .or(settings.env.anthropic_auth_token)
        .unwrap();
    assert_eq!(base_url, "https://api.example.com");
    assert_eq!(api_key, "auth-token-value");
}

#[test]
fn deserialize_real_world_settings_json() {
    let json = r#"{
        "env": {
            "ANTHROPIC_BASE_URL": "https://api.deepseek.com/anthropic",
            "ANTHROPIC_AUTH_TOKEN": "sk-09790cc025644a74badc8d077119a376",
            "ANTHROPIC_MODEL": "deepseek-v4-pro[1m]"
        },
        "skipDangerousModePermissionPrompt": true,
        "theme": "light-daltonized"
    }"#;
    let settings: SettingsFile = serde_json::from_str(json).unwrap();
    assert_eq!(
        settings.env.anthropic_base_url.as_deref(),
        Some("https://api.deepseek.com/anthropic")
    );
    assert_eq!(
        settings.env.anthropic_auth_token.as_deref(),
        Some("sk-09790cc025644a74badc8d077119a376")
    );
    assert!(settings.env.anthropic_api_key.is_none());
}

#[test]
fn api_key_takes_priority_over_auth_token() {
    let json = json!({
        "env": {
            "ANTHROPIC_BASE_URL": "https://api.example.com",
            "ANTHROPIC_API_KEY": "primary-key",
            "ANTHROPIC_AUTH_TOKEN": "fallback-token"
        }
    });
    let settings: SettingsFile = serde_json::from_value(json).unwrap();
    let api_key = settings
        .env
        .anthropic_api_key
        .or(settings.env.anthropic_auth_token)
        .unwrap();
    // API_KEY takes priority over AUTH_TOKEN
    assert_eq!(api_key, "primary-key");
}
