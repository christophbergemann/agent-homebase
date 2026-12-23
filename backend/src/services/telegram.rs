use std::sync::Arc;
use std::time::Duration;

use sqlx::SqlitePool;

use crate::error::{AppError, AppResult};
use crate::models::{TelegramSettingsDto, TelegramTestResultDto, TelegramUpdateInput};
use crate::repo;
use crate::secret::{mask_key, SecretBox};

const TELEGRAM_MAX_CHARS: usize = 3_900;

#[derive(Clone)]
pub struct TelegramService {
    pool: SqlitePool,
    secret: Arc<SecretBox>,
    client: reqwest::Client,
}

#[derive(Debug, Clone)]
pub struct ResolvedTelegram {
    pub bot_token: String,
    pub chat_id: String,
}

impl TelegramService {
    pub fn new(pool: SqlitePool, secret: Arc<SecretBox>) -> Arc<Self> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .expect("valid reqwest client configuration");
        Arc::new(Self {
            pool,
            secret,
            client,
        })
    }

    pub async fn get_dto(&self) -> AppResult<TelegramSettingsDto> {
        let row = repo::get_telegram_settings(&self.pool).await?;
        Ok(row
            .as_ref()
            .map(|row| TelegramSettingsDto {
                chat_id: row.chat_id.clone(),
                has_bot_token: !row.bot_token_ciphertext.is_empty(),
                bot_token_hint: Some(row.bot_token_hint.clone()).filter(|hint| !hint.is_empty()),
                configured: !row.bot_token_ciphertext.is_empty() && !row.chat_id.trim().is_empty(),
                updated_at: Some(row.updated_at.clone()),
            })
            .unwrap_or_else(|| TelegramSettingsDto {
                chat_id: String::new(),
                has_bot_token: false,
                bot_token_hint: None,
                configured: false,
                updated_at: None,
            }))
    }

    pub async fn upsert(&self, input: TelegramUpdateInput) -> AppResult<TelegramSettingsDto> {
        let chat_id = input.chat_id.trim().to_string();
        if chat_id.is_empty() {
            return Err(AppError::bad_request("Telegram chat id must not be empty"));
        }
        if chat_id.chars().count() > 200 || chat_id.chars().any(char::is_whitespace) {
            return Err(AppError::bad_request(
                "Telegram chat id must be a single id or @channel name",
            ));
        }
        let new_token = input
            .bot_token
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty());
        let existing = repo::get_telegram_settings(&self.pool).await?;

        let (ciphertext, nonce, hint) = if let Some(token) = new_token {
            let (ciphertext, nonce) = self.secret.encrypt(token)?;
            (ciphertext, nonce, mask_key(token))
        } else if let Some(row) = existing {
            (
                row.bot_token_ciphertext,
                row.bot_token_nonce,
                row.bot_token_hint,
            )
        } else {
            return Err(AppError::bad_request(
                "a Telegram bot token is required the first time settings are saved",
            ));
        };

        repo::upsert_telegram_settings(&self.pool, &ciphertext, &nonce, &hint, &chat_id).await?;
        self.get_dto().await
    }

    pub async fn resolved(&self) -> AppResult<ResolvedTelegram> {
        let row = repo::get_telegram_settings(&self.pool)
            .await?
            .ok_or_else(|| {
                AppError::conflict(
                    "Telegram is not configured; add a bot token and chat id in Settings",
                )
            })?;
        let bot_token = self
            .secret
            .decrypt(&row.bot_token_ciphertext, &row.bot_token_nonce)
            .map_err(|error| {
                AppError::internal(format!("decrypting Telegram bot token: {error}"))
            })?;
        if bot_token.trim().is_empty() || row.chat_id.trim().is_empty() {
            return Err(AppError::conflict(
                "Telegram is not configured; add a bot token and chat id in Settings",
            ));
        }
        Ok(ResolvedTelegram {
            bot_token,
            chat_id: row.chat_id,
        })
    }

    pub async fn send_text(&self, text: &str) -> AppResult<()> {
        let telegram = self.resolved().await?;
        let url = format!(
            "https://api.telegram.org/bot{}/sendMessage",
            telegram.bot_token
        );
        let body = serde_json::json!({
            "chat_id": telegram.chat_id,
            "text": truncate(text, TELEGRAM_MAX_CHARS),
            "disable_web_page_preview": true,
        });
        let response = self
            .client
            .post(&url)
            .json(&body)
            .send()
            .await
            .map_err(|error| {
                AppError::internal(format!(
                    "Telegram request failed: {}",
                    redact(&error.to_string(), &telegram.bot_token)
                ))
            })?;
        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            let snippet = body.chars().take(300).collect::<String>();
            return Err(AppError::internal(format!(
                "Telegram returned HTTP {}: {}",
                status.as_u16(),
                redact(&snippet, &telegram.bot_token)
            )));
        }
        Ok(())
    }

    pub async fn send_test(&self) -> AppResult<TelegramTestResultDto> {
        match self
            .send_text("Agent Homebase Telegram test message.")
            .await
        {
            Ok(()) => Ok(TelegramTestResultDto {
                ok: true,
                error: None,
            }),
            Err(error) => Ok(TelegramTestResultDto {
                ok: false,
                error: Some(error.to_string()),
            }),
        }
    }
}

fn truncate(text: &str, max: usize) -> String {
    let mut chars = text.trim().chars();
    let truncated: String = chars.by_ref().take(max).collect();
    if chars.next().is_some() {
        format!("{truncated}…")
    } else {
        truncated
    }
}

fn redact(text: &str, token: &str) -> String {
    if token.is_empty() {
        text.to_string()
    } else {
        text.replace(token, "[redacted]")
    }
}
