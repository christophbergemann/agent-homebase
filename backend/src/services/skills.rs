use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Deserialize;
use sqlx::SqlitePool;

use crate::config::Config;
use crate::error::{AppError, AppResult};
use crate::models::{parse_skill_list, SkillDto, SkillSecretDto, SkillSecretsInput};
use crate::repo;
use crate::secret::{mask_key, SecretBox};

#[derive(Debug, Clone, Deserialize)]
pub struct SkillEnvRequirement {
    pub name: String,
    pub label: String,
    #[serde(default = "default_required")]
    pub required: bool,
}

fn default_required() -> bool {
    true
}

#[derive(Debug, Default, Deserialize)]
struct SkillConfig {
    #[serde(default)]
    env: Vec<SkillEnvRequirement>,
}

#[derive(Debug, Clone)]
pub struct SkillDefinition {
    pub name: String,
    pub description: String,
    pub dir: PathBuf,
    pub env: Vec<SkillEnvRequirement>,
}

pub struct SkillService {
    config: Arc<Config>,
    pool: SqlitePool,
    secret: Arc<SecretBox>,
    skills: Vec<SkillDefinition>,
}

impl SkillService {
    pub fn new(config: Arc<Config>, pool: SqlitePool, secret: Arc<SecretBox>) -> Self {
        let skills = scan_catalog(&config.skills_dir);
        Self {
            config,
            pool,
            secret,
            skills,
        }
    }

    pub async fn list(&self) -> AppResult<Vec<SkillDto>> {
        let mut result = Vec::with_capacity(self.skills.len());
        for skill in &self.skills {
            result.push(self.dto_for(skill).await?);
        }
        Ok(result)
    }

    pub async fn update_secrets(
        &self,
        skill_name: &str,
        input: SkillSecretsInput,
    ) -> AppResult<SkillDto> {
        let skill = self
            .get(skill_name)
            .ok_or_else(|| AppError::not_found(format!("skill {skill_name} not found")))?;

        let clear = input
            .clear
            .iter()
            .map(|name| name.trim().to_string())
            .filter(|name| !name.is_empty())
            .collect::<Vec<_>>();

        for key in input.secrets.keys().chain(clear.iter()) {
            if !skill.env.iter().any(|requirement| &requirement.name == key) {
                return Err(AppError::bad_request(format!(
                    "skill {skill_name} does not declare secret {key}"
                )));
            }
        }

        if clear.iter().any(|key| {
            input
                .secrets
                .get(key)
                .map(|value| !value.trim().is_empty())
                .unwrap_or(false)
        }) {
            return Err(AppError::bad_request(
                "a secret cannot be set and cleared in the same request",
            ));
        }

        for key in &clear {
            repo::delete_skill_secret(&self.pool, skill_name, key).await?;
        }

        for requirement in &skill.env {
            let Some(value) = input
                .secrets
                .get(&requirement.name)
                .map(|value| value.trim())
                .filter(|value| !value.is_empty())
            else {
                continue;
            };
            let (ciphertext, nonce) = self.secret.encrypt(value)?;
            repo::upsert_skill_secret(
                &self.pool,
                skill_name,
                &requirement.name,
                &ciphertext,
                &nonce,
                &mask_key(value),
            )
            .await?;
        }

        if let Some(use_key) = input.use_key {
            repo::set_skill_secrets_enabled(&self.pool, skill_name, use_key).await?;
        }

        self.dto_for(skill).await
    }

    pub fn validate_selection(&self, names: Option<Vec<String>>) -> AppResult<Vec<String>> {
        let Some(names) = names else {
            return Ok(Vec::new());
        };
        let mut selected = Vec::new();
        let mut seen = HashSet::new();
        for raw in names {
            let name = raw.trim();
            if name.is_empty() {
                return Err(AppError::bad_request("skill names must not be empty"));
            }
            if !seen.insert(name.to_string()) {
                continue;
            }
            if self.get(name).is_none() {
                return Err(AppError::bad_request(format!("unknown skill {name}")));
            }
            selected.push(name.to_string());
        }
        Ok(selected)
    }

    pub fn selected_from_json(&self, raw: &str) -> Vec<SkillDefinition> {
        parse_skill_list(raw)
            .into_iter()
            .filter_map(|name| self.get(&name).cloned())
            .collect()
    }

    pub async fn stage_and_resolve(
        &self,
        session_id: &str,
        selected: &[SkillDefinition],
    ) -> AppResult<Vec<(String, String)>> {
        if selected.is_empty() {
            return Ok(Vec::new());
        }

        let base = self
            .config
            .session_workspace(session_id)
            .join(".homebase")
            .join("skills");
        fs::create_dir_all(&base).map_err(|error| {
            AppError::internal(format!("creating skill staging directory: {error}"))
        })?;

        for skill in selected {
            let target = base.join(&skill.name);
            if target.exists() {
                fs::remove_dir_all(&target).map_err(|error| {
                    AppError::internal(format!("refreshing skill {}: {error}", skill.name))
                })?;
            }
            copy_dir(&skill.dir, &target).map_err(|error| {
                AppError::internal(format!("staging skill {}: {error}", skill.name))
            })?;
        }

        self.resolve_env(selected).await
    }

    async fn resolve_env(&self, selected: &[SkillDefinition]) -> AppResult<Vec<(String, String)>> {
        let mut values: Vec<(String, String)> = Vec::new();
        let mut seen = HashSet::new();

        for skill in selected {
            for requirement in &skill.env {
                if is_reserved_env(&requirement.name) {
                    return Err(AppError::internal(format!(
                        "skill {} declares reserved environment variable {}",
                        skill.name, requirement.name
                    )));
                }
                let row =
                    repo::get_skill_secret(&self.pool, &skill.name, &requirement.name).await?;
                let Some(row) = row else {
                    if requirement.required {
                        return Err(AppError::conflict(format!(
                            "skill {} requires {}; configure it in Settings before running a turn",
                            skill.name, requirement.label
                        )));
                    }
                    continue;
                };
                if row.enabled == 0 {
                    if requirement.required {
                        return Err(AppError::conflict(format!(
                            "skill {} requires {}; enable the stored key in Settings before running a turn",
                            skill.name, requirement.label
                        )));
                    }
                    continue;
                }
                let value = self
                    .secret
                    .decrypt(&row.ciphertext, &row.nonce)
                    .map_err(|error| {
                        AppError::internal(format!(
                            "decrypting {} for skill {}: {error}",
                            requirement.name, skill.name
                        ))
                    })?;
                if value.trim().is_empty() {
                    if requirement.required {
                        return Err(AppError::conflict(format!(
                            "skill {} requires {}; configure it in Settings before running a turn",
                            skill.name, requirement.label
                        )));
                    }
                    continue;
                }
                if seen.insert(requirement.name.clone()) {
                    values.push((requirement.name.clone(), value));
                } else if let Some(existing) = values
                    .iter_mut()
                    .find(|(name, _)| name == &requirement.name)
                {
                    existing.1 = value;
                }
            }
        }

        Ok(values)
    }

    async fn dto_for(&self, skill: &SkillDefinition) -> AppResult<SkillDto> {
        let rows = repo::list_skill_secrets(&self.pool, &skill.name).await?;
        let mut secrets = Vec::with_capacity(skill.env.len());
        let mut all_required_configured = true;
        let mut use_key = false;

        for requirement in &skill.env {
            let row = rows.iter().find(|row| row.env_name == requirement.name);
            let configured = row.is_some();
            let enabled = row.map(|row| row.enabled != 0).unwrap_or(false);
            if configured && enabled {
                use_key = true;
            }
            if requirement.required && (!configured || !enabled) {
                all_required_configured = false;
            }
            secrets.push(SkillSecretDto {
                name: requirement.name.clone(),
                label: requirement.label.clone(),
                required: requirement.required,
                configured,
                enabled,
                hint: row
                    .map(|row| row.hint.clone())
                    .filter(|hint| !hint.is_empty()),
            });
        }

        Ok(SkillDto {
            name: skill.name.clone(),
            description: skill.description.clone(),
            configured: all_required_configured,
            use_key,
            secrets,
        })
    }

    fn get(&self, name: &str) -> Option<&SkillDefinition> {
        self.skills.iter().find(|skill| skill.name == name)
    }
}

fn scan_catalog(dir: &Path) -> Vec<SkillDefinition> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            tracing::warn!(path = %dir.display(), %error, "skill catalog directory is unavailable");
            return Vec::new();
        }
    };

    let mut entries = entries.filter_map(Result::ok).collect::<Vec<_>>();
    entries.sort_by_key(|entry| entry.file_name());

    let mut skills = Vec::new();
    let mut seen = HashSet::new();
    for entry in entries {
        if !entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
            continue;
        }
        let skill_path = entry.path().join("SKILL.md");
        let raw = match fs::read_to_string(&skill_path) {
            Ok(raw) => raw,
            Err(_) => continue,
        };
        let Some((name, description)) = parse_frontmatter(&raw) else {
            tracing::warn!(path = %skill_path.display(), "skill is missing name/description frontmatter");
            continue;
        };
        if !valid_skill_name(&name) {
            tracing::warn!(path = %skill_path.display(), name = %name, "skill name is invalid");
            continue;
        }
        if !seen.insert(name.clone()) {
            tracing::warn!(path = %skill_path.display(), name = %name, "duplicate skill name skipped");
            continue;
        }

        let env = fs::read_to_string(entry.path().join("skill.json"))
            .ok()
            .and_then(|raw| match serde_json::from_str::<SkillConfig>(&raw) {
                Ok(config) => Some(config.env),
                Err(error) => {
                    tracing::warn!(path = %entry.path().display(), %error, "invalid skill.json; using no secrets");
                    None
                }
            })
            .unwrap_or_default();

        skills.push(SkillDefinition {
            name,
            description,
            dir: entry.path(),
            env,
        });
    }

    skills.sort_by(|left, right| left.name.cmp(&right.name));
    skills
}

fn parse_frontmatter(raw: &str) -> Option<(String, String)> {
    let raw = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let mut lines = raw.lines();
    if lines.next()?.trim() != "---" {
        return None;
    }

    let mut name = None;
    let mut description = None;
    for line in lines {
        if line.trim() == "---" {
            break;
        }
        if let Some(value) = line.strip_prefix("name:") {
            name = Some(value.trim().trim_matches(['"', '\'']).to_string());
        } else if let Some(value) = line.strip_prefix("description:") {
            description = Some(value.trim().trim_matches(['"', '\'']).to_string());
        }
    }

    let name = name.filter(|value| !value.is_empty())?;
    let description = description.unwrap_or_default();
    Some((name, description))
}

fn valid_skill_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
}

fn is_reserved_env(name: &str) -> bool {
    matches!(name, "PATH" | "HOME" | "NODE_ENV" | "DOCKER_HOST")
        || name.starts_with("HOMEBASE_")
        || name.starts_with("OPENAI_")
        || name.starts_with("AGENT_")
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let target = to.join(entry.file_name());
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else if file_type.is_file() {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::io::Write;

    use tempfile::TempDir;

    use super::*;
    use crate::db::test_pool;

    fn write_skill(root: &Path, name: &str, env: Option<&str>) {
        let dir = root.join(name);
        fs::create_dir_all(&dir).unwrap();
        let mut file = fs::File::create(dir.join("SKILL.md")).unwrap();
        writeln!(
            file,
            "---\nname: {name}\ndescription: Test skill\n---\n# {name}"
        )
        .unwrap();
        if let Some(env) = env {
            fs::write(dir.join("skill.json"), env).unwrap();
        }
    }

    fn service(root: &Path, pool: SqlitePool) -> SkillService {
        let mut config = Config::from_env().unwrap();
        config.skills_dir = root.to_path_buf();
        SkillService::new(
            Arc::new(config),
            pool,
            Arc::new(SecretBox::from_key([4u8; 32])),
        )
    }

    #[tokio::test]
    async fn scans_catalog_and_ignores_invalid_entries() {
        let temp = TempDir::new().unwrap();
        write_skill(temp.path(), "alpha", None);
        fs::create_dir_all(temp.path().join("missing-md")).unwrap();
        write_skill(temp.path(), "bad name", None);

        let service = service(temp.path(), test_pool().await);
        assert_eq!(service.skills.len(), 1);
        assert_eq!(service.skills[0].name, "alpha");
    }

    #[test]
    fn parses_frontmatter_name_and_description() {
        let (name, description) =
            parse_frontmatter("---\nname: firecrawl\ndescription: Web tools\n---\nbody").unwrap();
        assert_eq!(name, "firecrawl");
        assert_eq!(description, "Web tools");
    }

    #[tokio::test]
    async fn validates_selection_and_rejects_unknown() {
        let temp = TempDir::new().unwrap();
        write_skill(temp.path(), "alpha", None);
        let service = service(temp.path(), test_pool().await);
        assert_eq!(
            service
                .validate_selection(Some(vec!["alpha".into(), " alpha ".into()]))
                .unwrap(),
            vec!["alpha"]
        );
        assert!(service
            .validate_selection(Some(vec!["missing".into()]))
            .is_err());
    }

    #[tokio::test]
    async fn secrets_are_encrypted_masked_and_preserved() {
        let temp = TempDir::new().unwrap();
        write_skill(
            temp.path(),
            "alpha",
            Some(r#"{"env":[{"name":"ALPHA_KEY","label":"Alpha key","required":true}]}"#),
        );
        let service = service(temp.path(), test_pool().await);

        let saved = service
            .update_secrets(
                "alpha",
                SkillSecretsInput {
                    secrets: HashMap::from([("ALPHA_KEY".to_string(), "secret-value".to_string())]),
                    clear: Vec::new(),
                    use_key: None,
                },
            )
            .await
            .unwrap();
        assert!(saved.configured);
        assert_eq!(saved.secrets[0].hint.as_deref(), Some("secr…alue"));

        let stored = repo::get_skill_secret(&service.pool, "alpha", "ALPHA_KEY")
            .await
            .unwrap()
            .unwrap();
        assert_ne!(stored.ciphertext, b"secret-value");

        let preserved = service
            .update_secrets(
                "alpha",
                SkillSecretsInput {
                    secrets: HashMap::from([("ALPHA_KEY".to_string(), String::new())]),
                    clear: Vec::new(),
                    use_key: None,
                },
            )
            .await
            .unwrap();
        assert!(preserved.configured);

        let disabled = service
            .update_secrets(
                "alpha",
                SkillSecretsInput {
                    secrets: HashMap::new(),
                    clear: Vec::new(),
                    use_key: Some(false),
                },
            )
            .await
            .unwrap();
        assert!(!disabled.configured);
        assert!(!disabled.use_key);
        assert!(disabled.secrets[0].configured);
        assert!(!disabled.secrets[0].enabled);

        let enabled = service
            .update_secrets(
                "alpha",
                SkillSecretsInput {
                    secrets: HashMap::new(),
                    clear: Vec::new(),
                    use_key: Some(true),
                },
            )
            .await
            .unwrap();
        assert!(enabled.configured);
        assert!(enabled.use_key);

        let cleared = service
            .update_secrets(
                "alpha",
                SkillSecretsInput {
                    secrets: HashMap::new(),
                    clear: vec!["ALPHA_KEY".to_string()],
                    use_key: None,
                },
            )
            .await
            .unwrap();
        assert!(!cleared.configured);
        assert!(repo::get_skill_secret(&service.pool, "alpha", "ALPHA_KEY")
            .await
            .unwrap()
            .is_none());
    }
}
