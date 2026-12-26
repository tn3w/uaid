// Copyright the uaid contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;
use axum::{body::Body, http::Request};
use std::net::SocketAddr;

async fn content(path: &str) -> (StatusCode, String) {
    load("data");
    let visitor = axum::extract::ConnectInfo(SocketAddr::from(([66, 249, 66, 1], 0)));
    let request = Request::get(path)
        .header("user-agent", "Googlebot/2.1")
        .extension(visitor)
        .body(Body::empty())
        .unwrap();
    let response = tower::ServiceExt::oneshot(router(), request).await.unwrap();
    let status = response.status();
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    (status, String::from_utf8(body.into()).unwrap())
}

#[tokio::test]
async fn every_page_in_the_sitemap_exists() {
    load("data");
    for path in pages::paths() {
        let (status, body) = content(&path).await;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert!(body.contains("</html>"), "{path}");
    }
}

#[tokio::test]
async fn other_paths_are_redirected_or_not_found() {
    assert_eq!(content("/crawlers").await.0, StatusCode::PERMANENT_REDIRECT);
    assert_eq!(
        content("/crawlers/googlebot").await.0,
        StatusCode::PERMANENT_REDIRECT
    );
    assert_eq!(content("/crawlers/unknown/").await.0, StatusCode::NOT_FOUND);
    assert_eq!(content("/wp-login.php").await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn api_analyzes_the_visitor_or_the_query() {
    let (_, own) = content("/api").await;
    let own: serde_json::Value = serde_json::from_str(&own).unwrap();
    assert_eq!(
        (&own["name"], &own["verified"]),
        (&"Googlebot".into(), &true.into())
    );
    assert_eq!(own["page"], "/crawlers/googlebot/");

    let (_, other) = content("/api?ua=curl/8.4.0&ip=192.0.2.1").await;
    let other: serde_json::Value = serde_json::from_str(&other).unwrap();
    assert_eq!(
        (&other["name"], &other["ip"]),
        (&"curl".into(), &"192.0.2.1".into())
    );

    let (_, robots) = content("/api/robots?tag=ai-crawler&path=/private").await;
    assert!(robots.ends_with("Disallow: /private\n"));
}

#[tokio::test]
async fn only_a_local_proxy_names_the_visitor() {
    for (peer, expected) in [("127.0.0.1", "192.0.2.7"), ("192.0.2.1", "192.0.2.1")] {
        let peer = ConnectInfo(SocketAddr::new(peer.parse().unwrap(), 0));
        let request = Request::get("/api").header("x-real-ip", "192.0.2.7");
        let request = request.body(Body::empty()).unwrap();
        let request = trust_local_proxy(peer, request).await;
        let visitor = request.extensions().get::<ConnectInfo<SocketAddr>>();
        let address = visitor.map_or(peer.0.ip(), |visitor| visitor.0.ip());
        assert_eq!(address.to_string(), expected);
    }
}

#[tokio::test]
async fn pages_are_markdown_if_asked_for() {
    load("data");
    for path in [
        "/",
        "/crawlers/",
        "/crawlers/googlebot/",
        "/tags/ai-crawler/",
        "/robots/",
    ] {
        let request = Request::get(path).header("accept", "text/markdown, text/html");
        let request = request.body(Body::empty()).unwrap();
        let response = tower::ServiceExt::oneshot(router(), request).await.unwrap();
        assert_eq!(response.headers()["vary"], "Accept");
        assert_eq!(
            response.headers()["content-type"],
            "text/markdown; charset=utf-8"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let body = String::from_utf8(body.into()).unwrap();
        assert!(
            body.starts_with("# ") || body.contains("\n# "),
            "{path}: {body}"
        );
        assert!(!body.contains("</") && !body.contains("](/"), "{path}");
    }
}
