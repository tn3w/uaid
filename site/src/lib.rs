mod api;
mod catalog;
mod charts;
mod pages;
mod uaid;

use axum::{
    Router,
    extract::{ConnectInfo, Path, Request},
    http::{
        HeaderValue, StatusCode, Uri,
        header::{CACHE_CONTROL, CONTENT_TYPE},
    },
    middleware::map_response,
    response::{Html, IntoResponse, Redirect, Response},
    routing::get,
};
use catalog::{CATALOG, Field};
use std::{
    fs,
    net::SocketAddr,
    path::{Path as FilePath, PathBuf},
    sync::LazyLock,
    time::{Duration, SystemTime},
};
use tokio::time::sleep;

const CHECK_INTERVAL: Duration = Duration::from_secs(60);
const CACHE: &str = "public, max-age=3600, s-maxage=86400, stale-while-revalidate=86400";

pub fn load(directory: impl Into<PathBuf>) {
    uaid::DIRECTORY.get_or_init(|| directory.into());
    LazyLock::force(&CATALOG);
    LazyLock::force(&uaid::RULES);
    LazyLock::force(&uaid::BOUNDS);
}

pub async fn changed(directory: impl AsRef<FilePath>, loaded: SystemTime) {
    while modified(&directory) == loaded {
        sleep(CHECK_INTERVAL).await;
    }
}

pub fn modified(directory: impl AsRef<FilePath>) -> SystemTime {
    let metadata = fs::metadata(directory).expect("the data directory exists");
    metadata.modified().expect("directories have a time")
}

pub async fn trust_local_proxy(
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    mut request: Request,
) -> Request {
    let address = request.headers().get("x-real-ip");
    let address = address.and_then(|address| address.to_str().ok()?.parse().ok());
    if let Some(address) = address
        && peer.ip().is_loopback()
    {
        let visitor = SocketAddr::new(address, 0);
        request.extensions_mut().insert(ConnectInfo(visitor));
    }
    request
}

pub fn router() -> Router {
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
