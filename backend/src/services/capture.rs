use std::fs;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use walkdir::WalkDir;

use crate::config::Config;
use crate::models::{Artifact, Run};

#[derive(Debug, Default)]
pub struct CaptureOutcome {
    pub artifacts: Vec<Artifact>,
    pub response_exists: bool,
    pub result_status: Option<String>,
    pub result_error: Option<String>,
}

pub fn capture(config: &Config, run: &Run) -> anyhow::Result<CaptureOutcome> {
    let root = PathBuf::from(&run.output_path);
    let mut outcome = CaptureOutcome::default();

    if !root.exists() {
        return Ok(outcome);
    }

    let root_canonical = root.canonicalize().unwrap_or_else(|_| root.clone());
    outcome.response_exists = root.join("response.md").is_file();

    let mut total_bytes: u64 = 0;

    for entry in WalkDir::new(&root)
        .min_depth(1)
        .follow_links(false)
        .sort_by_file_name()
    {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                tracing::warn!(%error, "skipping unreadable output entry");
                continue;
            }
        };

        let file_type = entry.file_type();
        if !file_type.is_file() {
            // Directories are traversed; symlinks are never followed.
            continue;
        }

        let relative = match entry.path().strip_prefix(&root) {
            Ok(path) => path,
            Err(_) => continue,
        };
        let relative_path = relative
            .components()
            .map(|component| component.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        if relative_path.is_empty() {
            continue;
        }

        let canonical = match entry.path().canonicalize() {
            Ok(path) => path,
            Err(_) => continue,
        };
        if !canonical.starts_with(&root_canonical) {
            tracing::warn!(path = %entry.path().display(), "skipping output path outside root");
            continue;
        }

        let size = entry.metadata().map(|metadata| metadata.len()).unwrap_or(0);

        if size > config.capture_file_limit_bytes {
            outcome.artifacts.push(skipped(&relative_path, size));
            continue;
        }
        if total_bytes.saturating_add(size) > config.capture_total_limit_bytes {
            outcome.artifacts.push(skipped(&relative_path, size));
            continue;
        }

        let bytes = match fs::read(entry.path()) {
            Ok(bytes) => bytes,
            Err(error) => {
                tracing::warn!(path = %entry.path().display(), %error, "failed to read output file");
                continue;
            }
        };

        total_bytes = total_bytes.saturating_add(bytes.len() as u64);
        outcome.artifacts.push(Artifact {
            relative_path,
            size_bytes: bytes.len() as i64,
            sha256: sha256_hex(&bytes),
            skipped: false,
        });
    }

    if let Ok(result) = read_result(&root.join("result.json")) {
        outcome.result_status = result.0;
        outcome.result_error = result.1;
    }

    Ok(outcome)
}

fn skipped(relative_path: &str, size: u64) -> Artifact {
    Artifact {
        relative_path: relative_path.to_string(),
        size_bytes: size as i64,
        sha256: String::new(),
        skipped: true,
    }
}

fn read_result(path: &Path) -> anyhow::Result<(Option<String>, Option<String>)> {
    if !path.is_file() {
        return Ok((None, None));
    }
    let raw = fs::read_to_string(path)?;
    let value: serde_json::Value = serde_json::from_str(&raw)?;
    let status = value
        .get("status")
        .and_then(|value| value.as_str())
        .map(str::to_string);
    let error = value
        .get("error")
        .and_then(|value| value.as_str())
        .map(str::to_string);
    Ok((status, error))
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::*;
    use crate::models::RunStatus;
    use crate::repo::now;

    fn test_config(root: &Path) -> Config {
        let mut config = Config::from_env().expect("config");
        config.capture_file_limit_bytes = 10;
        config.capture_total_limit_bytes = 15;
        config.data_dir = root.to_path_buf();
        config
    }

    fn test_run(root: &Path) -> Run {
        Run {
            id: "run-capture".into(),
            prompt: "p".into(),
            model: "m".into(),
            status: RunStatus::Running,
            container_id: None,
            exit_code: None,
            error: None,
            workspace_path: root.join("workspace").display().to_string(),
            output_path: root.join("workspace/output").display().to_string(),
            log_path: root.join("logs.txt").display().to_string(),
            created_at: now(),
            started_at: None,
            finished_at: None,
        }
    }

    #[test]
    fn captures_files_and_skips_oversized() {
        let temp = TempDir::new().unwrap();
        let output = temp.path().join("workspace/output");
        fs::create_dir_all(&output).unwrap();
        fs::write(output.join("response.md"), "hello").unwrap();
        fs::write(output.join("big.txt"), "0123456789ABCDEF").unwrap();
        fs::write(output.join("result.json"), r#"{"status":"succeeded"}"#).unwrap();

        let config = test_config(temp.path());
        let run = test_run(temp.path());
        let outcome = capture(&config, &run).unwrap();

        assert!(outcome.response_exists);
        assert_eq!(outcome.result_status.as_deref(), Some("succeeded"));
        assert!(outcome
            .artifacts
            .iter()
            .any(|artifact| artifact.relative_path == "response.md" && !artifact.skipped));
        assert!(outcome
            .artifacts
            .iter()
            .any(|artifact| artifact.relative_path == "big.txt" && artifact.skipped));
    }

    #[test]
    fn hashes_content() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn reports_missing_response() {
        let temp = TempDir::new().unwrap();
        fs::create_dir_all(temp.path().join("workspace/output")).unwrap();

        let config = test_config(temp.path());
        let run = test_run(temp.path());
        let outcome = capture(&config, &run).unwrap();

        assert!(!outcome.response_exists);
        assert!(outcome.artifacts.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn ignores_symlinks_that_escape_the_output_directory() {
        use std::os::unix::fs::symlink;

        let temp = TempDir::new().unwrap();
        let output = temp.path().join("workspace/output");
        fs::create_dir_all(&output).unwrap();
        fs::write(temp.path().join("secret.txt"), "do not capture").unwrap();
        symlink(temp.path().join("secret.txt"), output.join("escaped.txt")).unwrap();

        let config = test_config(temp.path());
        let run = test_run(temp.path());
        let outcome = capture(&config, &run).unwrap();

        assert!(!outcome
            .artifacts
            .iter()
            .any(|artifact| artifact.relative_path == "escaped.txt"));
    }
}
