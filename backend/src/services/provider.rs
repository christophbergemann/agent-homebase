use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Context;
use reqwest::Url;
use sqlx::SqlitePool;

use crate::error::{AppError, AppResult};
use crate::models::{ProviderSettingsDto, ProviderUpdateInput, TestResultDto};
use crate::repo;
use crate::secret::{mask_key, SecretBox};

#[derive(Clone)]
pub struct ProviderService {
    pool: SqlitePool,
    secret: Arc<SecretBox>,
    client: reqwest::Client,
}

#[derive(Debug, Clone)]
pub struct ResolvedProvider {
    pub base_url: String,
    pub model: String,
    pub api_key: String,
}

impl ProviderService {
    pub fn new(pool: SqlitePool, secret: Arc<SecretBox>) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .expect("valid reqwest client configuration");
        Self {
            pool,
            secret,
            client,
        }
    }

    pub async fn get_dto(&self) -> AppResult<ProviderSettingsDto> {
        let row = repo::get_provider_settings(&self.pool).await?;
        Ok(row
            .as_ref()
            .map(ProviderSettingsDto::from_row)
            .unwrap_or_else(ProviderSettingsDto::empty))
    }

    pub async fn upsert(&self, input: ProviderUpdateInput) -> AppResult<ProviderSettingsDto> {
        let base_url = input.base_url.trim().to_string();
        let model = input.model.trim().to_string();

        let parsed = Url::parse(&base_url)
            .map_err(|_| AppError::bad_request("base URL must be an absolute http(s) URL"))?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err(AppError::bad_request(
                "base URL must use the http or https scheme",
            ));
        }
        if model.is_empty() {
            return Err(AppError::bad_request("model must not be empty"));
        }

        let existing = repo::get_provider_settings(&self.pool).await?;
        let new_key = input
            .api_key
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty());

        if existing.is_none() && new_key.is_none() {
            return Err(AppError::bad_request(
                "an API key is required the first time provider settings are saved",
            ));
        }

        let (ciphertext, nonce, hint) = if let Some(key) = new_key {
            let (ciphertext, nonce) = self.secret.encrypt(key)?;
            (ciphertext, nonce, mask_key(key))
        } else {
            let row = existing.expect("checked above");
            (row.api_key_ciphertext, row.api_key_nonce, row.api_key_hint)
        };

        let stored = repo::upsert_provider_settings(
            &self.pool,
            &base_url,
            &model,
            &ciphertext,
            &nonce,
            &hint,
        )
        .await?;

        Ok(ProviderSettingsDto::from_row(&stored))
    }

    pub async fn resolved(&self) -> AppResult<ResolvedProvider> {
        let row = repo::get_provider_settings(&self.pool)
            .await?
            .ok_or_else(|| {
                AppError::conflict("provider settings are not configured; open Settings first")
            })?;
        let api_key = self
            .secret
            .decrypt(&row.api_key_ciphertext, &row.api_key_nonce)
            .context("decrypting provider API key")?;
        if api_key.trim().is_empty() {
            return Err(AppError::conflict(
                "the stored provider API key is empty; update provider settings",
            ));
        }
        Ok(ResolvedProvider {
            base_url: row.base_url,
            model: row.model,
            api_key,
        })
    }

    /// Asks the configured model for a short session title.
    ///
    /// Returns `None` when the provider is unavailable, the request fails, or
    /// the response has no usable title. Callers fall back to a derived title.
    pub async fn suggest_session_title(&self, prompt: &str) -> Option<String> {
        let provider = match self.resolved().await {
            Ok(provider) => provider,
            Err(error) => {
                tracing::warn!(%error, "session title generation skipped; provider unavailable");
                return None;
            }
        };
        let url = format!(
            "{}/chat/completions",
            provider.base_url.trim_end_matches('/')
        );
        let excerpt: String = prompt.chars().take(4_000).collect();
        let body = serde_json::json!({
            "model": provider.model,
            "messages": [
                {
                    "role": "system",
                    "content": "You name agent sessions. Reply with only a title of 3 to 8 words that captures the user's task. Use title case. No quotes, no markdown, no trailing punctuation."
                },
                { "role": "user", "content": format!("First message:\n{excerpt}") }
            ],
            "max_tokens": 300,
            "temperature": 0.2,
            "stream": false
        });

        let request = self
            .client
            .post(&url)
            .bearer_auth(&provider.api_key)
            .json(&body)
            .send();

        let response = match tokio::time::timeout(Duration::from_secs(8), request).await {
            Ok(Ok(response)) => response,
            Ok(Err(error)) => {
                tracing::warn!(%error, "session title request failed");
                return None;
            }
            Err(_) => {
                tracing::warn!("session title request timed out");
                return None;
            }
        };

        if !response.status().is_success() {
            tracing::warn!(status = %response.status(), "session title request returned an error");
            return None;
        }

        let value: serde_json::Value = match response.json().await {
            Ok(value) => value,
            Err(error) => {
                tracing::warn!(%error, "session title response was not JSON");
                return None;
            }
        };

        value
            .pointer("/choices/0/message/content")
            .and_then(|content| content.as_str())
            .and_then(crate::title::clean_generated_title)
    }

    pub async fn list_models(&self) -> AppResult<Vec<String>> {
        let provider = self.resolved().await?;
        let url = format!("{}/models", provider.base_url.trim_end_matches('/'));
        let response = self
            .client
            .get(&url)
            .bearer_auth(&provider.api_key)
            .send()
            .await
            .map_err(|error| {
                AppError::internal(format!("requesting provider models failed: {error}"))
            })?;
        let status = response.status();
        let text = response.text().await.unwrap_or_default();
        if !status.is_success() {
            let snippet = sanitize_body(&text, 200).replace(&provider.api_key, "[redacted]");
            return Err(AppError::bad_request(format!(
                "provider returned HTTP {} when listing models: {snippet}",
                status.as_u16()
            )));
        }
        Ok(parse_model_ids(&text))
    }

    pub async fn test_connection(&self) -> AppResult<TestResultDto> {
        let provider = self.resolved().await?;
        let url = format!(
            "{}/chat/completions",
            provider.base_url.trim_end_matches('/')
        );
        let body = serde_json::json!({
            "model": provider.model,
            "messages": [{ "role": "user", "content": "ping" }],
            "max_tokens": 1,
            "stream": false
        });

        let started = Instant::now();
        let response = self
            .client
            .post(&url)
            .bearer_auth(&provider.api_key)
            .json(&body)
            .send()
            .await;

        let latency_ms = started.elapsed().as_millis() as u64;

        match response {
            Ok(response) => {
                let status = response.status();
                if status.is_success() {
                    Ok(TestResultDto {
                        ok: true,
                        latency_ms,
                        status: Some(status.as_u16()),
                        error: None,
                    })
                } else {
                    let text = response.text().await.unwrap_or_default();
                    let snippet = sanitize_body(&text, 300);
                    Ok(TestResultDto {
                        ok: false,
                        latency_ms,
                        status: Some(status.as_u16()),
                        error: Some(format!("HTTP {}: {snippet}", status.as_u16())),
                    })
                }
            }
            Err(error) => Ok(TestResultDto {
                ok: false,
                latency_ms,
                status: None,
                error: Some(format!("request failed: {error}")),
            }),
        }
    }
}

fn parse_model_ids(body: &str) -> Vec<String> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(body) else {
        return Vec::new();
    };
    let items = value
        .get("data")
        .and_then(|value| value.as_array())
        .or_else(|| value.get("models").and_then(|value| value.as_array()))
        .or_else(|| value.as_array());
    let mut ids = Vec::new();
    if let Some(items) = items {
        for item in items {
            let id = item.as_str().map(str::to_string).or_else(|| {
                item.get("id")
                    .and_then(|value| value.as_str())
                    .map(str::to_string)
            });
            if let Some(id) = id {
                let id = id.trim().to_string();
                if !id.is_empty() && !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
    }
    ids.sort();
    ids
}

fn sanitize_body(body: &str, limit: usize) -> String {
    let compact = body.split_whitespace().collect::<Vec<_>>().join(" ");
    if compact.is_empty() {
        return "(empty response body)".to_string();
    }
    compact.chars().take(limit).collect()
}

#[cfg(test)]
mod tests {
    use crate::db::test_pool;
    use crate::models::ProviderUpdateInput;

    use super::*;

    fn service(pool: SqlitePool) -> ProviderService {
        ProviderService::new(pool, Arc::new(SecretBox::from_key([3u8; 32])))
    }

    #[tokio::test]
    async fn validates_and_preserves_key() {
        let provider = service(test_pool().await);

        let missing_key = provider
            .upsert(ProviderUpdateInput {
                base_url: "https://api.example.test/v1".into(),
                model: "model-a".into(),
                api_key: None,
            })
            .await;
        assert!(missing_key.is_err());

        let saved = provider
            .upsert(ProviderUpdateInput {
                base_url: "https://api.example.test/v1".into(),
                model: "model-a".into(),
                api_key: Some("sk-12345678".into()),
            })
            .await
            .unwrap();
        assert!(saved.has_api_key);
        assert_eq!(saved.api_key_hint.as_deref(), Some("sk-1…5678"));

        let updated = provider
            .upsert(ProviderUpdateInput {
                base_url: "https://api.example.test/v2".into(),
                model: "model-b".into(),
                api_key: None,
            })
            .await
            .unwrap();
        assert_eq!(
            updated.base_url.as_deref(),
            Some("https://api.example.test/v2")
        );
        assert!(updated.has_api_key);

        let resolved = provider.resolved().await.unwrap();
        assert_eq!(resolved.api_key, "sk-12345678");
        assert_eq!(resolved.base_url, "https://api.example.test/v2");
    }

    #[test]
    fn parses_provider_model_lists() {
        let body = r#"{"data":[{"id":"z-model"},{"id":"a-model"},{"id":"z-model"}]}"#;
        assert_eq!(parse_model_ids(body), vec!["a-model", "z-model"]);
        assert_eq!(
            parse_model_ids(r#"{"models":["one","two"]}"#),
            vec!["one", "two"]
        );
        assert!(parse_model_ids("not json").is_empty());
    }

    #[tokio::test]
    async fn rejects_invalid_urls() {
        let provider = service(test_pool().await);
        let result = provider
            .upsert(ProviderUpdateInput {
                base_url: "not a url".into(),
                model: "m".into(),
                api_key: Some("key".into()),
            })
            .await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn normalizes_trailing_slash_in_test_url() {
        assert_eq!(
            format!(
                "{}/chat/completions",
                "https://x.test/v1/".trim_end_matches('/')
            ),
            "https://x.test/v1/chat/completions"
        );
    }
}
