#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ChallengeType {
    CloudflareTurnstile,
    CloudflareBlock403,
    RateLimit429,
    FunPayCaptcha,
    AccountSuspended,
}

pub struct WafInspector;

impl WafInspector {
    /// Inspects HTTP status code and response body for anti-bot challenges and blocks.
    pub fn inspect_raw(status_code: u16, body: &str) -> Option<ChallengeType> {
        if status_code == 429 {
            return Some(ChallengeType::RateLimit429);
        }

        if status_code == 403 {
            return Some(ChallengeType::CloudflareBlock403);
        }

        let lower = body.to_lowercase();

        // Cloudflare challenge signatures
        if lower.contains("challenges.cloudflare.com")
            || lower.contains("cf-turnstile")
            || (lower.contains("ray id:") && lower.contains("cloudflare"))
            || lower.contains("attention required! | cloudflare")
        {
            return Some(ChallengeType::CloudflareTurnstile);
        }

        // FunPay native verification / captcha signatures
        if lower.contains("подтвердите, что вы не робот")
            || lower.contains("g-recaptcha")
            || lower.contains("hcaptcha")
            || lower.contains("captcha-container")
            || lower.contains("recaptcha")
        {
            return Some(ChallengeType::FunPayCaptcha);
        }

        // Account suspended / banned redirect
        if lower.contains("аккаунт заблокирован") || lower.contains("доступ ограничен") {
            return Some(ChallengeType::AccountSuspended);
        }

        None
    }

    /// Inspects reqwest response status and text.
    pub fn inspect_response(status: reqwest::StatusCode, body: &str) -> Option<ChallengeType> {
        Self::inspect_raw(status.as_u16(), body)
    }
}
