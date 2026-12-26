// Copyright the uaid contributors
// SPDX-License-Identifier: Apache-2.0

use axum::{
    body::to_bytes,
    extract::Request,
    http::{
        HeaderValue,
        header::{ACCEPT, CONTENT_LENGTH, CONTENT_TYPE, VARY},
    },
    middleware::Next,
    response::{IntoResponse, Response},
};
use htmd::HtmlToMarkdown;

const SITE: &str = "https://ua.tn3w.dev";
const MARKDOWN: &str = "text/markdown; charset=utf-8";
const SKIPPED: [&str; 8] = [
    "button", "footer", "form", "head", "img", "noscript", "script", "svg",
];

pub async fn answer(request: Request, next: Next) -> Response {
    let accepted = request.headers().get(ACCEPT);
    let accepted = accepted.and_then(|value| value.to_str().ok());
    let is_wanted = accepted.is_some_and(|kinds| kinds.contains("text/markdown"));
    let mut response = next.run(request).await;
    let kind = response.headers().get(CONTENT_TYPE);
    if !kind.is_some_and(|kind| kind.as_bytes().starts_with(b"text/html")) {
        return response;
    }
    if is_wanted {
        let (mut parts, body) = response.into_parts();
        let page = to_bytes(body, usize::MAX).await.expect("page is in memory");
        let page = from_html(&String::from_utf8_lossy(&page));
        parts.headers.remove(CONTENT_LENGTH);
        parts
            .headers
            .insert(CONTENT_TYPE, HeaderValue::from_static(MARKDOWN));
        response = (parts, page).into_response();
    }
    response
        .headers_mut()
        .insert(VARY, HeaderValue::from_static("Accept"));
    response
}

fn from_html(page: &str) -> String {
    let page = page
        .replace("<header class=\"top\"><nav>", "<head>")
        .replace("</nav></header>", "</head>")
        .replace(
            "<span class=\"icon blank\" aria-hidden=\"true\"></span>",
            "",
        )
        .replace("</span><strong>", ": </span><strong>")
        .replace("</span><b>", ": </span><b>")
        .replace(
            "</span><span class=\"key\">",
            "</span>, <span class=\"key\">",
        )
        .replace("</a><a ", "</a>, <a ")
        .replace("</a> <span>", "</a> – <span>")
        .replace("</code><small>", "</code> – <small>");
    let converter = HtmlToMarkdown::builder()
        .skip_tags(SKIPPED.to_vec())
        .build();
    let markdown = converter.convert(&page).expect("page is HTML");
    markdown.replace("](/", &format!("]({SITE}/"))
}
