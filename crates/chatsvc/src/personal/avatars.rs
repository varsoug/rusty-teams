//! Profile photos for personal Teams Free.
//!
//! The consumer client loads every face as a plain image request:
//! `GET teams.live.com/api/mt/beta/users/{mri}/profilepicturev2?displayname={name}`
//! answers `image/jpeg` (64×64 in the capture) or 404 when the person has no photo.
//! The middle-tier route needs the mtsvc bearer, which the personal page script attaches;
//! `displayname` is required — a bare URL answers 404.

use session::{Request, Session};

use super::cookie_fetch::PersonalCookieTransport;
use super::presence::mri_for_user_id;
use super::protocol::{PersonalOperation, PersonalProtocol};
use crate::error::Result;

pub const PROFILE_PICTURE_PATH: &str = "https://teams.live.com/api/mt/beta/users/";
/// What the capture answered with; the route has no other representation.
pub const DEFAULT_CONTENT_TYPE: &str = "image/jpeg";

/// A photo as stored: the bytes and the type to decode them with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfilePhoto {
    pub content_type: String,
    pub bytes: Vec<u8>,
}

pub fn profile_picture_url(user_id: &str, display_name: &str) -> String {
    format!(
        "{PROFILE_PICTURE_PATH}{}/profilepicturev2?displayname={}",
        mri_for_user_id(user_id),
        encode_query_value(display_name)
    )
}

/// Reads the photo of one person. `None` means Teams has no photo for them, which is not an
/// error: the face keeps its initials.
pub async fn fetch(
    session: &Session,
    user_id: &str,
    display_name: &str,
) -> Result<Option<ProfilePhoto>> {
    PersonalProtocol::new().ensure_researched(PersonalOperation::ProfilePhoto)?;
    let request = Request::get(&profile_picture_url(user_id, display_name));
    let answer = PersonalCookieTransport::new(session)
        .send_binary(&request)
        .await?;
    if answer.status == 404 {
        return Ok(None);
    }
    if !(200..300).contains(&answer.status) {
        return Err(crate::error::Error::UnexpectedAnswer(format!(
            "profile photo answered {}",
            answer.status
        )));
    }
    if answer.bytes.is_empty() {
        return Ok(None);
    }
    Ok(Some(ProfilePhoto {
        content_type: answer
            .content_type
            .filter(|value| value.starts_with("image/"))
            .unwrap_or_else(|| DEFAULT_CONTENT_TYPE.to_owned()),
        bytes: answer.bytes,
    }))
}

fn encode_query_value(value: &str) -> String {
    percent_encoding::utf8_percent_encode(value, percent_encoding::NON_ALPHANUMERIC).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_url_carries_the_live_mri_and_the_display_name() {
        let url = profile_picture_url("abc", "Ada Example");
        assert_eq!(
            url,
            "https://teams.live.com/api/mt/beta/users/8:live:abc/profilepicturev2?displayname=Ada%20Example"
        );
    }

    #[test]
    fn an_mri_user_id_is_not_prefixed_twice() {
        let url = profile_picture_url("8:orgid:abc", "Ada");
        assert!(url.contains("/users/8:orgid:abc/profilepicturev2"));
    }

    #[test]
    fn a_name_with_a_slash_stays_inside_the_query() {
        let url = profile_picture_url("abc", "a/b?c#d");
        assert!(url.contains("?displayname=a%2Fb%3Fc%23d"), "{url}");
    }
}
