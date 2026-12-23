use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use serde_json::Value;

use crate::config::Config;

const SUPPORTED_STATE_VERSION: i64 = 1;

pub fn copy_state_to_turn(config: &Config, session_id: &str, run_id: &str) -> Result<bool> {
    let source = config.session_state_path(session_id);
    let target = config.session_turn_state(session_id, run_id);

    if !source.exists() {
        return Ok(false);
    }
    let metadata = fs::metadata(&source)?;
    if metadata.len() == 0 {
        return Ok(false);
    }

    validate_state_file(&source, config.session_state_limit_bytes)?;
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(&source, &target)
        .with_context(|| format!("copying session state to {}", target.display()))?;
    Ok(true)
}

pub fn promote_state(config: &Config, session_id: &str, run_id: &str) -> Result<()> {
    let source = config.session_turn_state_out(session_id, run_id);
    let target = config.session_state_path(session_id);

    validate_state_file(&source, config.session_state_limit_bytes)?;

    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = target.with_extension("json.tmp");
    fs::copy(&source, &temporary)
        .with_context(|| format!("staging session state at {}", temporary.display()))?;
    fs::rename(&temporary, &target)
        .with_context(|| format!("promoting session state to {}", target.display()))?;
    Ok(())
}

pub fn validate_state_file(path: &Path, limit_bytes: u64) -> Result<Value> {
    let metadata = fs::metadata(path)
        .with_context(|| format!("reading session state metadata {}", path.display()))?;
    if metadata.len() == 0 {
        anyhow::bail!("session state is empty");
    }
    if metadata.len() > limit_bytes {
        anyhow::bail!("session state exceeds the {} byte limit", limit_bytes);
    }

    let raw = fs::read_to_string(path)
        .with_context(|| format!("reading session state {}", path.display()))?;
    let value: Value = serde_json::from_str(&raw).context("session state is not valid JSON")?;
    let object = value
        .as_object()
        .ok_or_else(|| anyhow::anyhow!("session state must be a JSON object"))?;

    if object.get("version").and_then(Value::as_i64) != Some(SUPPORTED_STATE_VERSION) {
        anyhow::bail!("unsupported session state version (expected {SUPPORTED_STATE_VERSION})");
    }
    if !object.get("messages").map(Value::is_array).unwrap_or(false) {
        anyhow::bail!("session state is missing a messages array");
    }

    Ok(value)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::*;

    fn config(root: &Path) -> Config {
        let mut config = Config::from_env().expect("config");
        config.data_dir = root.to_path_buf();
        config.session_state_limit_bytes = 1_024;
        config
    }

    fn valid_state() -> &'static str {
        r#"{"version":1,"messages":[{"role":"user","content":"hello"}]}"#
    }

    #[test]
    fn copies_and_promotes_state() {
        let temp = TempDir::new().unwrap();
        let config = config(temp.path());
        let session_id = "session-1";
        let run_id = "run-1";

        fs::create_dir_all(config.session_dir(session_id)).unwrap();
        fs::write(config.session_state_path(session_id), valid_state()).unwrap();

        assert!(copy_state_to_turn(&config, session_id, run_id).unwrap());
        assert!(config.session_turn_state(session_id, run_id).exists());

        fs::create_dir_all(config.session_turn_dir(session_id, run_id)).unwrap();
        fs::write(
            config.session_turn_state_out(session_id, run_id),
            r#"{"version":1,"messages":[{"role":"user","content":"next"}]}"#,
        )
        .unwrap();
        promote_state(&config, session_id, run_id).unwrap();

        let promoted = fs::read_to_string(config.session_state_path(session_id)).unwrap();
        assert!(promoted.contains("next"));
    }

    #[test]
    fn rejects_invalid_state_and_preserves_previous() {
        let temp = TempDir::new().unwrap();
        let config = config(temp.path());
        fs::create_dir_all(config.session_dir("s")).unwrap();
        fs::write(config.session_state_path("s"), valid_state()).unwrap();
        fs::create_dir_all(config.session_turn_dir("s", "r")).unwrap();
        fs::write(
            config.session_turn_state_out("s", "r"),
            r#"{"version":999,"messages":[]}"#,
        )
        .unwrap();

        assert!(promote_state(&config, "s", "r").is_err());
        assert_eq!(
            fs::read_to_string(config.session_state_path("s")).unwrap(),
            valid_state()
        );
    }

    #[test]
    fn rejects_oversized_state() {
        let temp = TempDir::new().unwrap();
        let mut config = config(temp.path());
        config.session_state_limit_bytes = 10;
        fs::create_dir_all(config.session_dir("s")).unwrap();
        let path = config.session_state_path("s");
        fs::write(&path, valid_state()).unwrap();

        assert!(validate_state_file(&path, config.session_state_limit_bytes).is_err());
    }
}
