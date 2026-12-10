//! The personal profile-photo fetch, driven through the real page-fetch transport with a
//! scripted app tab. No account, no browser: the answers below are what the capture saw.

use base64::Engine as _;
use chatsvc::personal::avatars;
use serde_json::json;
use session::{ScriptedTab, Session, SessionConfig};

const PHOTO: [u8; 6] = [0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];

fn encoded(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

async fn session_answering(
    answers: Vec<serde_json::Value>,
) -> (Session, std::sync::Arc<ScriptedTab>) {
    let tab = ScriptedTab::answering(answers);
    let config = SessionConfig {
        apps: &session::App::PERSONAL,
        ..SessionConfig::default()
    };
    let session = Session::with_transport(tab.clone(), config)
        .await
        .expect("scripted session");
    (session, tab)
}

#[tokio::test]
async fn a_photo_answer_becomes_bytes_and_its_type() {
    let (session, tab) = session_answering(vec![json!({
        "status": 200,
        "contentType": "image/jpeg",
        "body": encoded(&PHOTO),
    })])
    .await;
    let photo = avatars::fetch(&session, "abc", "Ada Example")
        .await
        .expect("fetch runs")
        .expect("a photo");
    assert_eq!(photo.content_type, "image/jpeg");
    assert_eq!(photo.bytes, PHOTO);
    let expression = tab.expressions().join("\n");
    assert!(expression.contains("\"binary\":true"), "{expression}");
    assert!(
        expression.contains("profilepicturev2?displayname=Ada%20Example"),
        "{expression}"
    );
}

#[tokio::test]
async fn a_person_without_a_photo_is_not_an_error() {
    let (session, _tab) = session_answering(vec![json!({
        "status": 404,
        "contentType": null,
        "body": null,
    })])
    .await;
    assert!(
        avatars::fetch(&session, "abc", "Ada")
            .await
            .expect("fetch runs")
            .is_none()
    );
}

#[tokio::test]
async fn an_empty_body_counts_as_no_photo() {
    let (session, _tab) = session_answering(vec![json!({
        "status": 200,
        "contentType": "image/jpeg",
        "body": "",
    })])
    .await;
    assert!(
        avatars::fetch(&session, "abc", "Ada")
            .await
            .expect("fetch runs")
            .is_none()
    );
}

#[tokio::test]
async fn a_refused_answer_is_reported() {
    let (session, _tab) = session_answering(vec![json!({
        "status": 401,
        "contentType": null,
        "body": null,
    })])
    .await;
    assert!(avatars::fetch(&session, "abc", "Ada").await.is_err());
}

#[tokio::test]
async fn a_non_image_type_falls_back_to_jpeg() {
    let (session, _tab) = session_answering(vec![json!({
        "status": 200,
        "contentType": "application/octet-stream",
        "body": encoded(&PHOTO),
    })])
    .await;
    let photo = avatars::fetch(&session, "abc", "Ada")
        .await
        .expect("fetch runs")
        .expect("a photo");
    assert_eq!(photo.content_type, avatars::DEFAULT_CONTENT_TYPE);
}
