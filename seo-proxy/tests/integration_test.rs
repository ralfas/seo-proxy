use arc_swap::ArcSwap;
use hyper::{Body, Request, StatusCode};
use mockito;
use seo_proxy::{
    config::{Config, Rule},
    handle,
    router::RuleRouter,
};
use std::sync::Arc;

#[tokio::test]
async fn test_proxy_handler_rewrites_and_proxies() {
    let mut server = mockito::Server::new_async().await;

    let rules = vec![Rule {
        uri_pattern: "/uri2".to_string(),
        selector: "h1".to_string(),
        new_content: "REWRITTEN URI 2".to_string(),
    }];
    let config = Config { rules };
    let router = Arc::new(RuleRouter::new(config));
    let router_arc_swap = Arc::new(ArcSwap::new(router));

    // Mock for the rewritten route
    let mock_uri2 = server
        .mock("GET", "/uri2")
        .with_status(200)
        .with_header("content-type", "text/html")
        .with_body("<html><body><h1>Original URI 2</h1></body></html>")
        .create_async()
        .await;

    // Mock for the proxied route
    let mock_uri1 = server
        .mock("GET", "/uri1")
        .with_status(200)
        .with_header("content-type", "text/html")
        .with_body("<html><body><h1>Hello URI 1</h1></body></html>")
        .create_async()
        .await;

    // Test rewritten route
    let req_uri2 = Request::builder()
        .uri("/uri2")
        .body(Body::empty())
        .unwrap();
    let res_uri2 = handle(
        "127.0.0.1".parse().unwrap(),
        req_uri2,
        server.url(),
        router_arc_swap.clone(),
    )
    .await
    .unwrap();

    assert_eq!(res_uri2.status(), StatusCode::OK);
    let body_bytes = hyper::body::to_bytes(res_uri2.into_body()).await.unwrap();
    let body_str = String::from_utf8(body_bytes.to_vec()).unwrap();
    assert!(body_str.contains("REWRITTEN URI 2"));

    // Test proxied route
    let req_uri1 = Request::builder()
        .uri("/uri1")
        .body(Body::empty())
        .unwrap();
    let res_uri1 = handle(
        "127.0.0.1".parse().unwrap(),
        req_uri1,
        server.url(),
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

#[tokio::test]
async fn test_hot_swap_safety() {
    let rules_v1 = vec![Rule {
        uri_pattern: "/".to_string(),
        selector: "h1".to_string(),
        new_content: "VERSION 1".to_string(),
    }];
    let config_v1 = Config { rules: rules_v1 };
    let router_v1 = Arc::new(RuleRouter::new(config_v1));
    let router_arc_swap = Arc::new(ArcSwap::new(router_v1));

    let rules_v2 = vec![Rule {
        uri_pattern: "/".to_string(),
        selector: "h1".to_string(),
        new_content: "VERSION 2".to_string(),
    }];
    let config_v2 = Config { rules: rules_v2 };
    let router_v2 = Arc::new(RuleRouter::new(config_v2));

    let (tx, mut rx) = tokio::sync::mpsc::channel(100);

    let swap_task = {
        let router_arc_swap = router_arc_swap.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            router_arc_swap.store(router_v2);
        })
    };

    let mut request_tasks = Vec::new();
    for _ in 0..100 {
        let router_arc_swap = router_arc_swap.clone();
        let tx = tx.clone();
        request_tasks.push(tokio::spawn(async move {
            let router = router_arc_swap.load();
            let rule = router.match_rule("/").unwrap();
            tx.send(rule.new_content.clone()).await.unwrap();
        }));
    }

    drop(tx);
    swap_task.await.unwrap();
    for task in request_tasks {
        task.await.unwrap();
    }

    let mut results = Vec::new();
    while let Some(result) = rx.recv().await {
        results.push(result);
    }

    assert_eq!(results.len(), 100);
    for result in results {
        assert!(result == "VERSION 1" || result == "VERSION 2");
    }
}