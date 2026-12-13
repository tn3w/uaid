use crate::{catalog::CATALOG, uaid};
use axum::{
    Json, Router,
    extract::{ConnectInfo, Query},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware::map_response,
    response::{IntoResponse, Response},
    routing::get,
};
use serde_json::{Map, Value, json};
use std::net::SocketAddr;

type Parameters = Query<Vec<(String, String)>>;

pub fn router() -> Router {
    Router::new()
        .route("/api", get(api))
        .route("/api/robots", get(robots))
        .layer(map_response(add_headers))
}

fn first<'a>(query: &'a [(String, String)], name: &str) -> Option<&'a str> {
    query
        .iter()
        .find(|(key, value)| key == name && !value.is_empty())
        .map(|(_, value)| value.as_str())
}

fn owners(keys: &[&str]) -> Vec<Value> {
    let crawlers = CATALOG.crawlers_in(keys);
    crawlers
        .iter()
        .map(|crawler| json!({"name": crawler.name, "page": crawler.page()}))
        .collect()
}

fn describe(user_agent: &str, ip: &str) -> Map<String, Value> {
    let mut result = Map::new();
    result.insert("user_agent".into(), user_agent.into());
    result.extend(uaid::identify(user_agent));
    let found = uaid::find(user_agent);
    if let Some(crawler) = found.and_then(|(pattern, _)| CATALOG.by_pattern(pattern)) {
        result.insert("page".into(), crawler.page().into());
    }
    if ip.is_empty() {
        return result;
    }

    result.insert("ip".into(), ip.into());
    let (Ok(keys), Ok(verified)) = (uaid::networks(ip), uaid::verify(user_agent, ip))
    else {
        result.insert("error".into(), "not an IP address".into());
        return result;
    };
    let owners = owners(&keys);
    result.insert("networks".into(), keys.into());
    result.insert("owners".into(), owners.into());
    if result.contains_key("rdns") || result.contains_key("ranges") {
        result.insert("verified".into(), verified.into());
    }
    result
}

async fn api(
    headers: HeaderMap,
    ConnectInfo(visitor): ConnectInfo<SocketAddr>,
    Query(query): Parameters,
) -> Json<Map<String, Value>> {
    let own_agent = headers.get(header::USER_AGENT);
    let own_agent = own_agent.map(HeaderValue::as_bytes).unwrap_or_default();
    let own_agent = String::from_utf8_lossy(own_agent);
    let own_ip = visitor.ip().to_string();

    let user_agent = first(&query, "ua").unwrap_or(&own_agent);
    let ip = first(&query, "ip").unwrap_or(&own_ip);
    Json(describe(user_agent, ip.trim()))
}

async fn robots(Query(query): Parameters) -> Response {
    let tags: Vec<&str> = query
        .iter()
        .filter(|(key, _)| key == "tag")
        .map(|(_, value)| value.as_str())
        .collect();
    match uaid::robots_txt(&tags, first(&query, "path").unwrap_or("/")) {
        Err(error) => (StatusCode::BAD_REQUEST, format!("{error}\n")).into_response(),
        Ok(body) if body.is_empty() => "# no category chosen\n".into_response(),
        Ok(body) => body.into_response(),
    }
}

async fn add_headers(mut response: Response) -> Response {
    let headers = response.headers_mut();
    for (name, value) in [
        (header::CACHE_CONTROL, "no-store"),
        (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    response
}
