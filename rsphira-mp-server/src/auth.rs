use anyhow::{Result, Context};
use serde::{Deserialize, Serialize};
use reqwest::Client;
use std::time::Duration;

/// User information from Phira API
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhiraUser {
    pub id: String,
    pub name: String,
}

/// Authentication service
pub struct AuthService {
    client: Client,
    api_url: String,
}

impl AuthService {
    /// Create a new authentication service
    pub fn new(api_url: String) -> Result<Self> {
        let client = Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .context("Failed to create HTTP client")?;

        Ok(Self { client, api_url })
    }

    /// Verify a token and get user information
    pub async fn verify_token(&self, token: &str) -> Result<PhiraUser> {
        let url = format!("{}/me", self.api_url);

        let response = self
            .client
            .get(&url)
            .bearer_auth(token)
            .send()
            .await
            .context("Failed to send authentication request")?;

        if !response.status().is_success() {
            anyhow::bail!(
                "Authentication failed: HTTP {}",
                response.status()
            );
        }

        // Debug: log raw response
        let response_text = response
            .text()
            .await
            .context("Failed to read response body")?;

        tracing::debug!("Phira API response: {}", response_text);

        let user: PhiraUser = serde_json::from_str(&response_text)
            .context("Failed to parse user response")?;

        Ok(user)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_auth_service_creation() {
        let service = AuthService::new("https://phira.5wyxi.com".to_string());
        assert!(service.is_ok());
    }

    // Note: Real API tests require a valid token
    // This is just a structure test
    #[tokio::test]
    #[ignore] // Ignored by default, run with --ignored flag
    async fn test_verify_token_invalid() {
        let service = AuthService::new("https://phira.5wyxi.com".to_string()).unwrap();
        let result = service.verify_token("invalid-token").await;
        assert!(result.is_err());
    }
}
