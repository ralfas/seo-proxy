use arc_swap::ArcSwap;
use hyper::{Body, Request, StatusCode};
use mockito;
use seo_proxy::config::{Config, Rule};
use seo_proxy::router::RuleRouter;
use seo_proxy::handle;
use std::sync::Arc;
use tokio;

#[tokio::test]
async fn test_proxy_handler_rewrites_and_proxies() {
    let mut server = mockito::Server::new_async().await;
    let upstream_target = server.url();

    let rules = vec![Rule {
        uri_pattern: "/uri2".to_string(),
        selector: "h1".to_string(),
        new_content: "REWRITTEN URI 2".to_string(),
    }];
    let config = Config { rules };
    let router = Arc::new(RuleRouter::new(config));
    let router_arc_swap: Arc<ArcSwap<RuleRouter>> = Arc::new(ArcSwap::new(router));

    // Mock for the route that should be rewritten
    let mock_uri2 = server
        .mock("GET", "/uri2")
        .with_status(200)
        .with_header("content-type", "text/html")
        .with_body("<html><head></head><body><h1>Original URI 2</h1></body></html>")
        .create_async()
        .await;

    // Mock for the route that should be proxied without rewrite
    let mock_uri1 = server
        .mock("GET", "/uri1")
        .with_status(200)
        .with_header("content-type", "text/html")
        .with_body("<html><head></head><body><h1>Hello URI 1</h1></body></html>")
        .create_async()
        .await;

    // Test the rewritten route
    let req_uri2 = Request::builder()
        .uri(format!("{}/uri2", upstream_target))
        .body(Body::empty())
        .unwrap();
    let res_uri2 = handle(
        "127.0.0.1".parse().unwrap(),
        req_uri2,
        upstream_target.clone(),
        router_arc_swap.clone(),
    )
    .await
    .unwrap();
    assert_eq!(res_uri2.status(), StatusCode::OK);
    let body_bytes_uri2 = hyper::body::to_bytes(res_uri2.into_body()).await.unwrap();
    let body_str_uri2 = String::from_utf8(body_bytes_uri2.to_vec()).unwrap();
    assert!(body_str_uri2.contains("REWRITTEN URI 2"));

    // Test the proxied route
    let req_uri1 = Request::builder()
        .uri(format!("{}/uri1", upstream_target))
        .body(Body::empty())
        .unwrap();
    let res_uri1 = handle(
        "127.0.0.1".parse().unwrap(),
        req_uri1,
        upstream_target.clone(),
        router_arc_swap.clone(),
    )
    .await
    .unwrap();
    assert_eq!(res_uri1.status(), StatusCode::OK);
    let body_bytes_uri1 = hyper::body::to_bytes(res_uri1.into_body()).await.unwrap();
    let body_str_uri1 = String::from_utf8(body_bytes_uri1.to_vec()).unwrap();
    assert!(body_str_uri1.contains("Hello URI 1"));

    mock_uri1.assert_async().await;
    mock_uri2.assert_async().await;
}
