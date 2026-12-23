use std::{
    env,
    net::SocketAddr,
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::{Context, Result};

#[derive(Clone)]
pub struct Config {
    pub bind: SocketAddr,
    pub expose: bool,
    pub auth_username: String,
    pub auth_password: Option<String>,
    pub data_dir: PathBuf,
    pub runtime_image: String,
    pub max_concurrent_runs: usize,
    pub max_parallelism_ceiling: usize,
    pub agent_max_steps: u64,
    pub run_timeout: Duration,
    pub capture_file_limit_bytes: u64,
    pub capture_total_limit_bytes: u64,
    pub log_limit_bytes: u64,
    pub session_state_limit_bytes: u64,
    pub session_file_limit_bytes: u64,
    pub session_files_total_limit_bytes: u64,
    pub session_files_max_count: usize,
    pub container_memory_bytes: i64,
    pub container_nano_cpus: i64,
    pub container_pids_limit: i64,
    pub static_dir: PathBuf,
    pub skills_dir: PathBuf,
    pub cors_origin: Option<String>,
    pub keep_containers: bool,
    pub secret_key: Option<String>,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        dotenvy::dotenv().ok();

        let expose = env_parse_bool("HOMEBASE_EXPOSE", false)?;
        let default_bind = if expose {
            "0.0.0.0:8080"
        } else {
            "127.0.0.1:8080"
        };
        let mut bind: SocketAddr = env_string("HOMEBASE_BIND", default_bind)
            .parse()
            .context("HOMEBASE_BIND must be a socket address such as 127.0.0.1:8080")?;
        if expose && bind.ip().is_loopback() {
            // An explicit loopback HOMEBASE_BIND should not silently defeat --expose.
            bind = format!("0.0.0.0:{}", bind.port())
                .parse()
                .context("building the exposed bind address")?;
        }

        let auth_username = env_string("HOMEBASE_AUTH_USERNAME", "admin")
            .trim()
            .to_string();
        let auth_password = env::var("HOMEBASE_AUTH_PASSWORD")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());
        let auth_required = expose || !bind.ip().is_loopback();
        if auth_required && auth_password.is_none() {
            anyhow::bail!(
                "HOMEBASE_AUTH_PASSWORD is required when exposing the service; set a strong password or keep HOMEBASE_BIND loopback"
            );
        }
        if let Some(password) = &auth_password {
            if auth_username.is_empty() {
                anyhow::bail!("HOMEBASE_AUTH_USERNAME must not be empty when auth is enabled");
            }
            if auth_username.contains(':') {
                anyhow::bail!("HOMEBASE_AUTH_USERNAME must not contain ':'");
            }
            if password.chars().count() < 12 {
                anyhow::bail!("HOMEBASE_AUTH_PASSWORD must be at least 12 characters");
            }
        }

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
            expose,
            auth_username,
            auth_password,
            data_dir,
            runtime_image: env_string("HOMEBASE_RUNTIME_IMAGE", "homebase/agent-runtime:0.1.0"),
            max_concurrent_runs: env_parse::<usize>("HOMEBASE_MAX_CONCURRENT_RUNS", 2)?.max(1),
            max_parallelism_ceiling: env_parse::<usize>("HOMEBASE_MAX_PARALLELISM_CEILING", 16)?
                .max(1),
            agent_max_steps: env_parse("HOMEBASE_AGENT_MAX_STEPS", 160)?.max(1),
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
            session_state_limit_bytes: env_parse(
                "HOMEBASE_SESSION_STATE_LIMIT_BYTES",
                20 * 1024 * 1024,
            )?,
            session_file_limit_bytes: env_parse(
                "HOMEBASE_SESSION_FILE_LIMIT_BYTES",
                25 * 1024 * 1024,
            )?,
            session_files_total_limit_bytes: env_parse(
                "HOMEBASE_SESSION_FILES_TOTAL_LIMIT_BYTES",
                100 * 1024 * 1024,
            )?,
            session_files_max_count: env_parse("HOMEBASE_SESSION_FILES_MAX_COUNT", 50)?,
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
            skills_dir: env_path("HOMEBASE_SKILLS_DIR", project_root().join("skills")),
            cors_origin: env::var("HOMEBASE_CORS_ORIGIN")
                .ok()
                .filter(|value| !value.trim().is_empty()),
            keep_containers: env_parse_bool("HOMEBASE_KEEP_CONTAINERS", false)?,
            secret_key,
        })
    }

    pub fn sessions_dir(&self) -> PathBuf {
        self.data_dir.join("sessions")
    }

    pub fn session_dir(&self, session_id: &str) -> PathBuf {
        self.sessions_dir().join(session_id)
    }

    pub fn session_workspace(&self, session_id: &str) -> PathBuf {
        self.session_dir(session_id).join("workspace")
    }

    pub fn session_state_path(&self, session_id: &str) -> PathBuf {
        self.session_dir(session_id).join("state.json")
    }

    pub fn session_logs_dir(&self, session_id: &str) -> PathBuf {
        self.session_dir(session_id).join("logs")
    }

    pub fn session_turn_dir(&self, session_id: &str, run_id: &str) -> PathBuf {
        self.session_workspace(session_id)
            .join(".homebase")
            .join("turns")
            .join(run_id)
    }

    pub fn session_turn_input(&self, session_id: &str, run_id: &str) -> PathBuf {
        self.session_turn_dir(session_id, run_id).join("input.json")
    }

    pub fn session_turn_state(&self, session_id: &str, run_id: &str) -> PathBuf {
        self.session_turn_dir(session_id, run_id).join("state.json")
    }

    pub fn session_turn_state_out(&self, session_id: &str, run_id: &str) -> PathBuf {
        self.session_turn_dir(session_id, run_id)
            .join("state-out.json")
    }

    pub fn session_turn_output(&self, session_id: &str, run_id: &str) -> PathBuf {
        self.session_turn_dir(session_id, run_id).join("output")
    }

    pub fn session_turn_log(&self, session_id: &str, run_id: &str) -> PathBuf {
        self.session_logs_dir(session_id)
            .join(format!("{run_id}.txt"))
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
        assert!(!config.expose);
        assert!(config.max_concurrent_runs >= 1);
        assert!(config.max_parallelism_ceiling >= 1);
        assert!(config.agent_max_steps >= 1);
        assert!(config.run_timeout.as_secs() > 0);
        assert!(config.container_nano_cpus > 0);
    }
}
