//! Personal Teams Free avatars (#169). Live capture: avatar images are plain `<img>` requests
//! on the same origin, so cookies in the page are enough; no MSAL or SkypeToken is needed.
//!
//! `GET https://teams.live.com/api/mt/beta/users/{mri}/profilepicturev2?displayname={name}`
//! returns `image/jpeg` (200) and JSON 404 when the user has no photo. Query keys seen in the
//! web client: `displayname` (required, non-empty), `size`, `ts`, `imageUri` (optional).

use base64::Engine;
use session::{App, Session};

use crate::error::{Error, Result};

const AVATAR_FETCH: &str = r#"(async (args) => {
  try {
    const response = await fetch(args.url, { credentials: 'include' });
    if (!response.ok) return { status: response.status, body: null };
    const bytes = new Uint8Array(await response.arrayBuffer());
    let binary = '';
    for (let i = 0; i < bytes.length; i++) binary += String.fromCharCode(bytes[i]);
    return { status: response.status, body: btoa(binary) };
  } catch (error) {
    return { status: 0, body: String(error) };
  }
})"#;

pub fn user_avatar_url(user_id: &str, display_name: &str) -> String {
    let name = if display_name.trim().is_empty() {
        "unknown"
    } else {
        display_name.trim()
    };
    let encoded = percent_encoding::utf8_percent_encode(
        name,
        percent_encoding::NON_ALPHANUMERIC,
    )
    .to_string();
    format!(
        "https://teams.live.com/api/mt/beta/users/{}/profilepicturev2?displayname={encoded}",
        percent_encoding::utf8_percent_encode(user_id, percent_encoding::NON_ALPHANUMERIC)
    )
}

/// Fetches one avatar through the personal browser tab. `Some(bytes)` is a JPEG, `None` means
/// the user has no photo (HTTP 404). The caller caches the result.
pub async fn fetch(session: &Session, user_id: &str, name: &str) -> Result<Option<Vec<u8>>> {
    let url = user_avatar_url(user_id, name);
    if !session::trusted_url::may_carry_credentials(&url) || !url.starts_with("https://teams.live.com/") {
        return Err(Error::UnexpectedAnswer(format!("refusing personal avatar fetch to {url}")));
    }
    let answer = session
        .run_page_script(App::Personal, AVATAR_FETCH, &serde_json::json!({ "url": url }))
        .await
        .map_err(|error| Error::UnexpectedAnswer(error.to_string()))?;
    let status = answer
        .get("status")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0);
    Ok(answer
        .get("body")
        .and_then(serde_json::Value::as_str)
        .and_then(|base64_text| base64::engine::general_purpose::STANDARD.decode(base64_text).ok())
        .filter(|bytes| !bytes.is_empty() && status == 200))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_avatar_url_needs_a_nonempty_display_name() {
        let url = user_avatar_url("8:live:ann", "Ann");
        assert_eq!(
            url,
            "https://teams.live.com/api/mt/beta/users/8%3Alive%3Aann/profilepicturev2?displayname=Ann"
        );
        assert!(user_avatar_url("8:live:ann", " ").contains("displayname=unknown"));
    }
}
