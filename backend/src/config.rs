use std::{
    env,
    net::SocketAddr,
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::{Context, Result};

#[derive(Clone, Debug)]
pub struct Config {
    pub bind: SocketAddr,
    pub data_dir: PathBuf,
    pub runtime_image: String,
    pub max_concurrent_runs: usize,
    pub run_timeout: Duration,
    pub capture_file_limit_bytes: u64,
    pub capture_total_limit_bytes: u64,
    pub log_limit_bytes: u64,
    pub container_memory_bytes: i64,
    pub container_nano_cpus: i64,
    pub container_pids_limit: i64,
    pub static_dir: PathBuf,
    pub cors_origin: Option<String>,
    pub keep_containers: bool,
    pub secret_key: Option<String>,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        dotenvy::dotenv().ok();

        let bind: SocketAddr = env_string("HOMEBASE_BIND", "127.0.0.1:8080")
            .parse()
            .context("HOMEBASE_BIND must be a socket address such as 127.0.0.1:8080")?;

        let data_dir = env_path("HOMEBASE_DATA_DIR", project_root().join("data"));
        std::fs::create_dir_all(&data_dir)
            .with_context(|| format!("creating data directory {}", data_dir.display()))?;
        #[cfg(windows)]
        let data_dir = std::path::absolute(&data_dir).unwrap_or(data_dir);
        #[cfg(not(windows))]
        let data_dir = data_dir.canonicalize().unwrap_or(data_dir);

        let cpus = env_parse::<f64>("HOMEBASE_CONTAINER_CPUS", 2.0)?;
        if cpus <= 0.0 {
            anyhow::bail!("HOMEBASE_CONTAINER_CPUS must be positive");
        }

        let secret_key = env::var("HOMEBASE_SECRET_KEY")
            .ok()
            .filter(|value| !value.trim().is_empty());

        Ok(Self {
            bind,
            data_dir,
            runtime_image: env_string("HOMEBASE_RUNTIME_IMAGE", "homebase/agent-runtime:0.1.0"),
            max_concurrent_runs: env_parse::<usize>("HOMEBASE_MAX_CONCURRENT_RUNS", 2)?.max(1),
            run_timeout: Duration::from_secs(env_parse("HOMEBASE_RUN_TIMEOUT_SECS", 15 * 60)?),
            capture_file_limit_bytes: env_parse(
                "HOMEBASE_CAPTURE_FILE_LIMIT_BYTES",
                25 * 1024 * 1024,
            )?,
            capture_total_limit_bytes: env_parse(
                "HOMEBASE_CAPTURE_TOTAL_LIMIT_BYTES",
                100 * 1024 * 1024,
            )?,
            log_limit_bytes: env_parse("HOMEBASE_LOG_LIMIT_BYTES", 10 * 1024 * 1024)?,
            container_memory_bytes: env_parse(
                "HOMEBASE_CONTAINER_MEMORY_BYTES",
                2 * 1024 * 1024 * 1024,
            )?,
            container_nano_cpus: (cpus * 1_000_000_000.0) as i64,
            container_pids_limit: env_parse("HOMEBASE_CONTAINER_PIDS", 512)?,
            static_dir: env_path(
                "HOMEBASE_STATIC_DIR",
                project_root().join("frontend").join("dist"),
            ),
            cors_origin: env::var("HOMEBASE_CORS_ORIGIN")
                .ok()
                .filter(|value| !value.trim().is_empty()),
            keep_containers: env_parse_bool("HOMEBASE_KEEP_CONTAINERS", false)?,
            secret_key,
        })
    }

    pub fn runs_dir(&self) -> PathBuf {
        self.data_dir.join("runs")
    }

    pub fn run_dir(&self, run_id: &str) -> PathBuf {
        self.runs_dir().join(run_id)
    }

    pub fn workspace_dir(&self, run_id: &str) -> PathBuf {
        self.run_dir(run_id).join("workspace")
    }

    pub fn output_dir(&self, run_id: &str) -> PathBuf {
        self.workspace_dir(run_id).join("output")
    }

    pub fn log_path(&self, run_id: &str) -> PathBuf {
        self.run_dir(run_id).join("logs.txt")
    }

    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("homebase.db")
    }

    pub fn secret_key_path(&self) -> PathBuf {
        self.data_dir.join("secret.key")
    }

    pub fn static_index(&self) -> PathBuf {
        self.static_dir.join("index.html")
    }
}

fn env_string(key: &str, default: &str) -> String {
    env::var(key).unwrap_or_else(|_| default.to_string())
}

fn env_path(key: &str, default: PathBuf) -> PathBuf {
    env::var(key)
        .ok()
        .filter(|value| !value.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or(default)
}

fn project_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn env_parse<T>(key: &str, default: T) -> Result<T>
where
    T: std::str::FromStr,
    T::Err: std::fmt::Display,
{
    match env::var(key) {
        Ok(value) if !value.trim().is_empty() => value
            .trim()
            .parse::<T>()
            .map_err(|error| anyhow::anyhow!("{key} has invalid value {value:?}: {error}")),
        _ => Ok(default),
    }
}

fn env_parse_bool(key: &str, default: bool) -> Result<bool> {
    match env::var(key) {
        Ok(value) if value.trim().is_empty() => Ok(default),
        Ok(value) => match value.trim().to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" => Ok(true),
            "false" | "0" | "no" => Ok(false),
            other => anyhow::bail!("{key} must be true/false, got {other:?}"),
        },
        Err(_) => Ok(default),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_loopback_and_bounded() {
        let config = Config::from_env().expect("config");
        assert_eq!(config.bind.port(), 8080);
        assert!(config.max_concurrent_runs >= 1);
        assert!(config.run_timeout.as_secs() > 0);
        assert!(config.container_nano_cpus > 0);
    }
}
