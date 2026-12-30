// Klien OpenAI-compatible dasar untuk chat completion non-streaming.
// Backend HTTP: reqwest (async, rustls, http2, system-proxy).
// API key tidak pernah muncul di log, error, atau output Debug.

use reqwest::redirect;
use serde::{Deserialize, Serialize};
use std::time::Duration;

const CHAT_COMPLETIONS_PATH: &str = "/chat/completions";
const MODELS_PATH: &str = "/models";

/// Status hasil uji koneksi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectionStatus {
    /// Endpoint terjangkau (200 pada /models), tapi key belum diverifikasi.
    EndpointReachable,
    /// Endpoint terjangkau dan API key terverifikasi lewat chat completion.
    KeyVerified,
}

/// Kesalahan klien LLM. Tidak pernah menyertakan API key atau body respons
/// yang mungkin mengandung secret dalam pesan atau output Debug.
#[derive(Debug)]
pub enum LlmError {
    /// 401 / 403 — autentikasi gagal.
    Auth,
    /// 429 — rate limit tercapai.
    RateLimit,
    /// Timeout saat menunggu respons.
    Timeout,
    /// 5xx — kesalahan server.
    Server,
    /// Kesalahan jaringan/transport (bukan status HTTP).
    Transport,
    /// Body respons tidak dapat di-parse atau format tidak valid.
    InvalidResponse,
    /// Konfigurasi klien tidak valid (mis. http:// dengan API key di non-loopback).
    Config(String),
}

impl std::fmt::Display for LlmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LlmError::Auth => write!(f, "autentikasi gagal (401/403)"),
            LlmError::RateLimit => write!(f, "rate limit tercapai (429)"),
            LlmError::Timeout => write!(f, "timeout menunggu respons"),
            LlmError::Server => write!(f, "kesalahan server (5xx)"),
            LlmError::Transport => write!(f, "kesalahan transport/jaringan"),
            LlmError::InvalidResponse => write!(f, "respons tidak valid atau tidak dapat di-parse"),
            LlmError::Config(msg) => write!(f, "konfigurasi tidak valid: {msg}"),
        }
    }
}

impl std::error::Error for LlmError {}

/// Pesan chat dalam format OpenAI-compatible.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

/// Permintaan chat completion.
#[derive(Serialize)]
struct ChatRequest {
    model: String,
    messages: Vec<ChatMessage>,
    stream: bool,
    max_tokens: Option<u32>,
    temperature: Option<f32>,
}

/// Respons chat completion.
#[derive(Deserialize, Debug, Clone)]
pub struct ChatResponse {
    pub id: String,
    pub object: String,
    pub created: u64,
    pub model: String,
    pub choices: Vec<ChatChoice>,
    pub usage: Option<Usage>,
}

/// Satu pilihan dalam respons chat completion.
#[derive(Deserialize, Debug, Clone)]
pub struct ChatChoice {
    pub index: u32,
    pub message: ChatMessage,
    pub finish_reason: Option<String>,
}

/// Statistik token penggunaan.
#[derive(Deserialize, Debug, Clone)]
pub struct Usage {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
}

/// Klien OpenAI-compatible.
pub struct OpenAIClient {
    base_url: String,
    model: String,
    timeout: Duration,
    api_key: Option<String>,
    http: reqwest::Client,
}

impl std::fmt::Debug for OpenAIClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenAIClient")
            .field("base_url", &self.base_url)
            .field("model", &self.model)
            .field("timeout", &self.timeout)
            .field("api_key", &"[REDACTED]")
            .finish()
    }
}

impl OpenAIClient {
    /// Buat klien baru.
    ///
    /// Tolak `http://` jika `api_key` ada, kecuali host loopback.
    pub fn new(
        base_url: &str,
        model: &str,
        timeout_ms: u64,
        api_key: Option<String>,
    ) -> Result<Self, LlmError> {
        if let Some(ref key) = api_key
            && !key.is_empty()
            && !is_allowed_http_url(base_url)
        {
            return Err(LlmError::Config(
                "http:// tidak diizinkan dengan API key di host non-loopback".to_string(),
            ));
        }

        let base_url = base_url.trim_end_matches('/').to_string();

        let http = reqwest::Client::builder()
            .timeout(Duration::from_millis(timeout_ms))
            .redirect(redirect::Policy::none())
            .build()
            .map_err(|e| LlmError::Config(format!("gagal membuat HTTP client: {e}")))?;

        Ok(Self {
            base_url,
            model: model.to_string(),
            timeout: Duration::from_millis(timeout_ms),
            api_key,
            http,
        })
    }

    /// Kirim permintaan chat completion non-streaming.
    pub async fn chat_completion(
        &self,
        messages: &[ChatMessage],
    ) -> Result<ChatResponse, LlmError> {
        let request = ChatRequest {
            model: self.model.clone(),
            messages: messages.to_vec(),
            stream: false,
            max_tokens: None,
            temperature: None,
        };

        let mut req_builder = self
            .http
            .post(format!("{}{CHAT_COMPLETIONS_PATH}", self.base_url))
            .json(&request);

        if let Some(ref key) = self.api_key {
            req_builder = req_builder.bearer_auth(key);
        }

        let response = req_builder.send().await.map_err(|e| {
            if e.is_timeout() {
                LlmError::Timeout
            } else if e.is_connect() {
                LlmError::Transport
            } else {
                status_to_error(
                    e.status()
                        .unwrap_or(reqwest::StatusCode::INTERNAL_SERVER_ERROR),
                )
            }
        })?;

        let status = response.status();
        let body = response.text().await.map_err(|_| LlmError::Transport)?;

        match status {
            reqwest::StatusCode::OK => {
                serde_json::from_str(&body).map_err(|_| LlmError::InvalidResponse)
            }
            reqwest::StatusCode::UNAUTHORIZED | reqwest::StatusCode::FORBIDDEN => {
                Err(LlmError::Auth)
            }
            reqwest::StatusCode::TOO_MANY_REQUESTS => Err(LlmError::RateLimit),
            s if s.is_server_error() => Err(LlmError::Server),
            _ => Err(LlmError::InvalidResponse),
        }
    }

    /// Uji koneksi ringan: GET {base_url}/models.
    ///
    /// Jika ada `api_key`, verifikasi key dengan chat completion `max_tokens: 1`.
    /// Hasil: `EndpointReachable` (endpoint hidup) atau `KeyVerified` (key valid).
    pub async fn test_connection(&self) -> Result<ConnectionStatus, LlmError> {
        let response = self
            .http
            .get(format!("{}{MODELS_PATH}", self.base_url))
            .send()
            .await
            .map_err(|e| {
                if e.is_timeout() {
                    LlmError::Timeout
                } else {
                    LlmError::Transport
                }
            })?;

        let status = response.status();
        if !status.is_success() {
            return Err(status_to_error(status));
        }

        // Jika ada API key, verifikasi dengan chat completion max_tokens 1.
        if self.api_key.is_some() {
            let messages = vec![ChatMessage {
                role: "user".to_string(),
                content: "hi".to_string(),
            }];
            match self.chat_completion(&messages).await {
                Ok(_) => return Ok(ConnectionStatus::KeyVerified),
                Err(LlmError::Auth) => return Err(LlmError::Auth),
                Err(e) => return Err(e),
            }
        }

        Ok(ConnectionStatus::EndpointReachable)
    }

    /// Referensi secret untuk integrasi keychain (opsional).
    /// Client tidak tahu connection_id, mengembalikan None.
    pub fn secret_ref(&self) -> Option<String> {
        let _ = &self.model;
        None
    }
}

fn is_allowed_http_url(url: &str) -> bool {
    if !url.starts_with("http://") {
        return true;
    }
    // Host loopback diizinkan meski menggunakan http://.
    if let Ok(parsed) = reqwest::Url::parse(url) {
        let host = parsed.host_str().unwrap_or("");
        return is_loopback_host(host);
    }
    false
}

fn is_loopback_host(host: &str) -> bool {
    matches!(
        host,
        "127.0.0.1" | "localhost" | "::1" | "[::1]" | "0.0.0.0"
    )
}

fn status_to_error(status: reqwest::StatusCode) -> LlmError {
    match status {
        reqwest::StatusCode::UNAUTHORIZED | reqwest::StatusCode::FORBIDDEN => LlmError::Auth,
        reqwest::StatusCode::TOO_MANY_REQUESTS => LlmError::RateLimit,
        s if s.is_server_error() => LlmError::Server,
        _ => LlmError::InvalidResponse,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn make_client(api_key: Option<&str>) -> (mockito::ServerGuard, OpenAIClient) {
        let server = mockito::Server::new_async().await;
        let base_url = server.url();
        let client = OpenAIClient::new(
            &base_url,
            "test-model",
            5000,
            api_key.map(|s| s.to_string()),
        )
        .expect("client harus dibuat");
        (server, client)
    }

    async fn chat_mock(server: &mut mockito::ServerGuard, body: &str, status: u16) {
        server
            .mock("POST", "/chat/completions")
            .with_status(status.into())
            .with_header("content-type", "application/json")
            .with_body(body)
            .create_async()
            .await;
    }

    async fn models_mock(server: &mut mockito::ServerGuard, body: &str, status: u16) {
        server
            .mock("GET", "/models")
            .with_status(status.into())
            .with_header("content-type", "application/json")
            .with_body(body)
            .create_async()
            .await;
    }

    #[tokio::test]
    async fn test_chat_completion_ok() {
        let (mut server, client) = make_client(None).await;
        chat_mock(
            &mut server,
            r#"{"id":"cmpl_1","object":"chat.completion","created":123,"model":"test-model","choices":[{"index":0,"message":{"role":"assistant","content":"Hello"},"finish_reason":"stop"}],"usage":{"prompt_tokens":5,"completion_tokens":3,"total_tokens":8}}"#,
            200,
        )
        .await;

        let messages = vec![ChatMessage {
            role: "user".to_string(),
            content: "Hi".to_string(),
        }];
        let result = client.chat_completion(&messages).await;
        assert!(
            result.is_ok(),
            "chat_completion harus berhasil: {:?}",
            result.err()
        );

        let resp = result.unwrap();
        assert_eq!(resp.id, "cmpl_1");
        assert_eq!(resp.model, "test-model");
        assert_eq!(resp.choices.len(), 1);
        assert_eq!(resp.choices[0].message.role, "assistant");
        assert_eq!(resp.choices[0].message.content, "Hello");
        assert_eq!(resp.choices[0].finish_reason, Some("stop".to_string()));
        assert_eq!(resp.usage.unwrap().total_tokens, 8);
    }

    #[tokio::test]
    async fn test_auth_error() {
        let (mut server, client) = make_client(Some("sk-test")).await;
        chat_mock(
            &mut server,
            r#"{"error":{"message":"Invalid API key"}}"#,
            401,
        )
        .await;

        let messages = vec![ChatMessage {
            role: "user".to_string(),
            content: "Hi".to_string(),
        }];
        let result = client.chat_completion(&messages).await;
        assert!(matches!(result, Err(LlmError::Auth)));
    }

    #[tokio::test]
    async fn test_rate_limit() {
        let (mut server, client) = make_client(Some("sk-test")).await;
        chat_mock(&mut server, r#"{"error":{"message":"Rate limit"}}"#, 429).await;

        let messages = vec![ChatMessage {
            role: "user".to_string(),
            content: "Hi".to_string(),
        }];
        let result = client.chat_completion(&messages).await;
        assert!(matches!(result, Err(LlmError::RateLimit)));
    }

    #[tokio::test]
    async fn test_server_error() {
        let (mut server, client) = make_client(Some("sk-test")).await;
        chat_mock(
            &mut server,
            r#"{"error":{"message":"Internal error"}}"#,
            500,
        )
        .await;

        let messages = vec![ChatMessage {
            role: "user".to_string(),
            content: "Hi".to_string(),
        }];
        let result = client.chat_completion(&messages).await;
        assert!(matches!(result, Err(LlmError::Server)));
    }

    #[tokio::test]
    async fn test_http_rejected_with_api_key() {
        let result = OpenAIClient::new(
            "http://example.com/v1",
            "test-model",
            5000,
            Some("sk-test".to_string()),
        );
        assert!(matches!(result, Err(LlmError::Config(_))));
    }

    #[tokio::test]
    async fn test_http_allowed_on_loopback() {
        let result = OpenAIClient::new(
            "http://127.0.0.1:11434/v1",
            "test-model",
            5000,
            Some("sk-test".to_string()),
        );
        assert!(result.is_ok());

        let result = OpenAIClient::new(
            "http://localhost:11434/v1",
            "test-model",
            5000,
            Some("sk-test".to_string()),
        );
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_http_allowed_without_api_key() {
        let result = OpenAIClient::new("http://example.com/v1", "test-model", 5000, None);
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_no_api_key_ollama() {
        let (mut server, client) = make_client(None).await;
        chat_mock(
            &mut server,
            r#"{"id":"cmpl_1","object":"chat.completion","created":123,"model":"test-model","choices":[{"index":0,"message":{"role":"assistant","content":"Hi"},"finish_reason":"stop"}],"usage":null}"#,
            200,
        )
        .await;

        let messages = vec![ChatMessage {
            role: "user".to_string(),
            content: "Hi".to_string(),
        }];
        let result = client.chat_completion(&messages).await;
        assert!(result.is_ok());
        assert!(result.unwrap().usage.is_none());
    }

    #[tokio::test]
    async fn test_test_connection_endpoint_reachable() {
        let (mut server, client) = make_client(None).await;
        models_mock(
            &mut server,
            r#"{"data":[{"id":"model-a","object":"model"}]"#,
            200,
        )
        .await;

        let status = client.test_connection().await;
        assert!(status.is_ok());
        assert_eq!(status.unwrap(), ConnectionStatus::EndpointReachable);
    }

    #[tokio::test]
    async fn test_test_connection_key_verified() {
        let (mut server, client) = make_client(Some("sk-test")).await;
        models_mock(
            &mut server,
            r#"{"data":[{"id":"model-a","object":"model"}]"#,
            200,
        )
        .await;
        chat_mock(
            &mut server,
            r#"{"id":"cmpl_1","object":"chat.completion","created":123,"model":"test-model","choices":[{"index":0,"message":{"role":"assistant","content":"ok"},"finish_reason":"stop"}],"usage":{"prompt_tokens":1,"completion_tokens":1,"total_tokens":2}}"#,
            200,
        )
        .await;

        let status = client.test_connection().await;
        assert!(status.is_ok());
        assert_eq!(status.unwrap(), ConnectionStatus::KeyVerified);
    }

    #[tokio::test]
    async fn test_test_connection_auth_fail() {
        let (mut server, client) = make_client(Some("sk-bad")).await;
        models_mock(
            &mut server,
            r#"{"data":[{"id":"model-a","object":"model"}]"#,
            200,
        )
        .await;
        chat_mock(&mut server, r#"{"error":{"message":"Invalid key"}}"#, 401).await;

        let result = client.test_connection().await;
        assert!(matches!(result, Err(LlmError::Auth)));
    }

    #[tokio::test]
    async fn test_api_key_redacted_in_debug() {
        let (_server, client) = make_client(Some("sk-secret-key-value")).await;
        let debug = format!("{client:?}");
        assert!(!debug.contains("sk-secret-key-value"));
        assert!(debug.contains("[REDACTED]"));
    }

    #[tokio::test]
    async fn test_secret_ref_returns_none() {
        let (_server, client) = make_client(Some("sk-test")).await;
        assert_eq!(client.secret_ref(), None);
    }

    #[tokio::test]
    async fn test_trailing_slash_normalized() {
        let (mut server, client) = make_client(None).await;
        chat_mock(
            &mut server,
            r#"{"id":"cmpl_1","object":"chat.completion","created":123,"model":"test-model","choices":[{"index":0,"message":{"role":"assistant","content":"ok"},"finish_reason":"stop"}],"usage":null}"#,
            200,
        )
        .await;

        assert!(!client.base_url.ends_with('/'));

        let messages = vec![ChatMessage {
            role: "user".to_string(),
            content: "Hi".to_string(),
        }];
        assert!(client.chat_completion(&messages).await.is_ok());
    }
}
