mod api;
mod catalog;
mod charts;
mod pages;
mod uaid;

use axum::{
    Router,
    extract::Path,
    http::{
        HeaderValue, StatusCode, Uri,
        header::{CACHE_CONTROL, CONTENT_TYPE},
    },
    middleware::map_response,
    response::{Html, IntoResponse, Redirect, Response},
    routing::get,
};
use catalog::{CATALOG, Field};
use std::sync::LazyLock;

const CACHE: &str = "public, max-age=3600, s-maxage=86400, stale-while-revalidate=86400";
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
        .route("/sitemap.xml", get(sitemap))
        .merge(slash_redirects())
        .layer(map_response(add_cache))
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
    ([(CONTENT_TYPE, "application/xml")], SITEMAP.as_str()).into_response()
}

fn slash_redirects() -> Router {
    let add_slash =
        get(|uri: Uri| async move { Redirect::permanent(&format!("{}/", uri.path())) });
    let paths = [
        "/crawlers",
        "/crawlers/{slug}",
        "/tags/{tag}",
        "/robots",
        "/browsers",
        "/browsers/{slug}",
        "/os/{slug}",
    ];
    paths.into_iter().fold(Router::new(), |router, path| {
        router.route(path, add_slash.clone())
    })
}

fn page(html: Option<String>) -> Response {
    match html {
        Some(html) => Html(html).into_response(),
        None => (
            StatusCode::NOT_FOUND,
            Html(include_str!("../static/404.html")),
        )
            .into_response(),
    }
}

async fn add_cache(mut response: Response) -> Response {
    if response.status().is_success() {
        response
            .headers_mut()
            .insert(CACHE_CONTROL, HeaderValue::from_static(CACHE));
    }
    response
}

#[cfg(test)]
mod tests;
