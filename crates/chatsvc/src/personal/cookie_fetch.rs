//! Page-fetch transport for personal chatsvc/CSA on `teams.live.com`.
//!
//! Runs inside the Personal tab via [`session::Session::run_page_script`] (no Graph acquire
//! gate). The page script calls consumer authz with an in-page MSAL bearer, then attaches
//! `X-Skypetoken` for chatsvc/CSA. SkypeToken and bearers stay in the page; Rust only sees
//! status, JSON bodies and profile-photo bytes (ADR 0031).

use base64::Engine as _;
use session::{ApiResponse, App, Request, Session};

use crate::error::{Error, Result};
use crate::messages::MessageTransport;
use crate::pins::transport::{skype_fetch_answer, skype_fetch_args};

const PERSONAL_COOKIE_FETCH: &str = include_str!("../../assets/personal_cookie_fetch.js");
const PERSONAL_ORIGIN: &str = "https://teams.live.com/";

/// A page-fetch answer that carries bytes instead of JSON: profile photos.
pub struct BinaryAnswer {
    pub status: u16,
    pub content_type: Option<String>,
    pub bytes: Vec<u8>,
}

pub struct PersonalCookieTransport {
    session: Session,
}

impl PersonalCookieTransport {
    pub fn new(session: &Session) -> Self {
        PersonalCookieTransport {
            session: session.clone(),
        }
    }

    /// Fetches `request` as raw bytes. The page script base64-encodes the response body so it
    /// survives the JSON bridge; an error status comes back with an empty body.
    pub async fn send_binary(&self, request: &Request) -> Result<BinaryAnswer> {
        check_url(&request.url)?;
        let mut args = skype_fetch_args(request);
        args["binary"] = serde_json::Value::Bool(true);
        let answer = self
            .session
            .run_page_script(App::Personal, PERSONAL_COOKIE_FETCH, &args)
            .await
            .map_err(|error| Error::UnexpectedAnswer(error.to_string()))?;
        Ok(binary_answer(&answer))
    }
}

impl MessageTransport for PersonalCookieTransport {
    async fn send(&self, request: Request) -> Result<ApiResponse> {
        check_url(&request.url)?;
        let answer = self
            .session
            .run_page_script(
                App::Personal,
                PERSONAL_COOKIE_FETCH,
                &skype_fetch_args(&request),
            )
            .await
            .map_err(|error| Error::UnexpectedAnswer(error.to_string()))?;
        Ok(skype_fetch_answer(answer))
    }
}

fn check_url(url: &str) -> Result<()> {
    if !session::trusted_url::may_carry_credentials(url) {
        return Err(Error::UnexpectedAnswer(format!(
            "refusing personal page-fetch to {url}"
        )));
    }
    if !url.starts_with(PERSONAL_ORIGIN) {
        return Err(Error::UnexpectedAnswer(format!(
            "personal page-fetch is limited to teams.live.com, got {url}"
        )));
    }
    Ok(())
}

fn binary_answer(answer: &serde_json::Value) -> BinaryAnswer {
    let status = answer
        .get("status")
        .and_then(serde_json::Value::as_u64)
        .and_then(|status| u16::try_from(status).ok())
        .unwrap_or(0);
    let bytes = answer
        .get("body")
        .and_then(serde_json::Value::as_str)
        .and_then(|body| base64::engine::general_purpose::STANDARD.decode(body).ok())
        .unwrap_or_default();
    BinaryAnswer {
        status,
        content_type: answer
            .get("contentType")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned),
        bytes,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn skype_fetch_args_shape_is_reused() {
        let request = Request::get("https://teams.live.com/api/csa/api/v3/teams/users/me/updates");
        let args = skype_fetch_args(&request);
        assert_eq!(args["method"], json!("GET"));
        assert!(args["url"].as_str().unwrap().contains("/api/csa/"));
    }

    #[test]
    fn binary_answers_decode_the_page_base64() {
        let answer = binary_answer(&json!({
            "status": 200,
            "contentType": "image/jpeg",
            "body": "//79AA==",
        }));
        assert_eq!(answer.status, 200);
        assert_eq!(answer.content_type.as_deref(), Some("image/jpeg"));
        assert_eq!(answer.bytes, vec![0xFF, 0xFE, 0xFD, 0x00]);
    }

    #[test]
    fn a_failed_binary_answer_has_no_bytes() {
        let answer = binary_answer(&json!({ "status": 404, "contentType": null, "body": null }));
        assert_eq!(answer.status, 404);
        assert!(answer.bytes.is_empty());
    }

    #[test]
    fn page_fetch_stays_on_the_personal_origin() {
        assert!(check_url("https://teams.live.com/api/mt/beta/users/x").is_ok());
        assert!(check_url("https://graph.microsoft.com/v1.0/me").is_err());
    }
}
