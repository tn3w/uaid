mod api;
mod catalog;
mod charts;
mod pages;
mod uaid;

use axum::{
    Router,
    extract::Path,
    http::{HeaderName, HeaderValue, StatusCode, Uri, header},
    middleware::map_response,
    response::{IntoResponse, Redirect, Response},
    routing::get,
};
use catalog::{CATALOG, Field};
use std::sync::LazyLock;

const CACHE: &str = "public, max-age=3600, s-maxage=86400, stale-while-revalidate=86400";
const HEADERS: [(&str, &str); 6] = [
    ("x-content-type-options", "nosniff"),
    ("referrer-policy", "strict-origin-when-cross-origin"),
    (
        "permissions-policy",
        "camera=(), microphone=(), geolocation=(), browsing-topics=()",
    ),
    ("cross-origin-opener-policy", "same-origin"),
    ("cross-origin-resource-policy", "same-site"),
    (
        "content-security-policy",
        "default-src 'none'; script-src 'self'; style-src 'self'; \
         img-src 'self' https://icons.duckduckgo.com; connect-src 'self'; \
         form-action 'self'; base-uri 'none'; frame-ancestors 'none'",
    ),
];

pub fn router() -> Router {
    LazyLock::force(&CATALOG);

    Router::new()
        .route("/", get(|| async { page(Some(pages::home())) }))
        .route(
            "/crawlers/",
            get(|| async { page(Some(pages::crawlers())) }),
        )
        .route("/crawlers/{slug}/", get(crawler))
        .route("/tags/{tag}/", get(tag))
        .route("/robots/", get(|| async { page(Some(pages::robots())) }))
        .route(
            "/browsers/",
            get(|| async { page(Some(pages::browsers())) }),
        )
        .route(
            "/browsers/{slug}/",
            get(|slug| family(Field::Browser, slug)),
        )
        .route("/os/{slug}/", get(|slug| family(Field::Os, slug)))
        .route(
            "/robots.txt",
            file("text/plain; charset=utf-8", pages::ROBOTS_TXT),
        )
        .route("/sitemap.xml", get(sitemap))
        .route(
            "/app.js",
            file("text/javascript", include_str!("../static/app.js")),
        )
        .route(
            "/style.css",
            file("text/css", include_str!("../static/style.css")),
        )
        .route(
            "/favicon.svg",
            file("image/svg+xml", include_str!("../static/favicon.svg")),
        )
        .fallback(fallback)
        .layer(map_response(add_headers))
        .merge(api::router())
}

async fn crawler(Path(slug): Path<String>) -> Response {
    page(pages::crawler(&slug))
}

async fn tag(Path(tag): Path<String>) -> Response {
    page(pages::tag(&tag))
}

async fn family(field: Field, Path(slug): Path<String>) -> Response {
    page(pages::family(field, &slug))
}

async fn sitemap() -> Response {
    static SITEMAP: LazyLock<String> = LazyLock::new(pages::sitemap);
    (
        [(header::CONTENT_TYPE, "application/xml")],
        SITEMAP.as_str(),
    )
        .into_response()
}

async fn fallback(uri: Uri) -> Response {
    let path = uri.path();
    let folders = ["/crawlers", "/tags", "/robots", "/browsers", "/os"];
    let is_page = folders.iter().any(|folder| {
        path.strip_prefix(folder)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    });
    if is_page && !path.ends_with('/') {
        return Redirect::permanent(&format!("{path}/")).into_response();
    }
    page(None)
}

fn file<S: Clone + Send + Sync + 'static>(
    content_type: &'static str,
    content: &'static str,
) -> axum::routing::MethodRouter<S> {
    get(move || async move { ([(header::CONTENT_TYPE, content_type)], content) })
}

fn page(html: Option<String>) -> Response {
    let html_type = [(header::CONTENT_TYPE, "text/html; charset=utf-8")];
    match html {
        Some(html) => (html_type, html).into_response(),
        None => (StatusCode::NOT_FOUND, html_type, pages::not_found()).into_response(),
    }
}

async fn add_headers(mut response: Response) -> Response {
    let is_success = response.status().is_success();
    let headers = response.headers_mut();
    for (name, value) in HEADERS {
        headers.insert(
            HeaderName::from_static(name),
            HeaderValue::from_static(value),
        );
    }
    if is_success {
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(CACHE));
    }
    response
}

#[cfg(test)]
mod tests;
