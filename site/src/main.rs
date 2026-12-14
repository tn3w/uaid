use axum::middleware::map_request;
use std::{env, net::SocketAddr};
use tokio::net::TcpListener;
use uaid_site::{changed, load, modified, router, trust_local_proxy};

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let (directory, address) = match arguments[..] {
        ["--check", directory] => return load(directory),
        [directory] => (directory, "127.0.0.1:8000"),
        [directory, address] => (directory, address),
        _ => panic!("usage: uaid-site [--check] <data directory> [address]"),
    };
    let loaded = modified(directory);
    load(directory);
    let listener = TcpListener::bind(address).await.expect("address is free");
    println!("http://{address}");

    let static_files = memory_serve::load!()
        .enable_clean_url(true)
        .fallback(Some("/404.html"))
        .into_router();
    let router = router()
        .layer(map_request(trust_local_proxy))
        .merge(static_files);

    let service = router.into_make_service_with_connect_info::<SocketAddr>();
    axum::serve(listener, service)
        .with_graceful_shutdown(changed(directory.to_string(), loaded))
        .await
        .expect("server runs");
}
