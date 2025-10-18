mod config;
mod router;

use arc_swap::ArcSwap;
use hyper::server::conn::AddrStream;
use hyper::service::{make_service_fn, service_fn};
use hyper::{Body, Request, Response, Server, StatusCode};
use std::convert::Infallible;
use std::env;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

// New imports
use hyper::body::to_bytes;
use scraper::{Html, Selector};

use crate::config::Config;
use crate::router::RuleRouter;
use std::fs;
use gcloud_storage::client::{Client, ClientConfig};
use gcloud_storage::http::objects::get::GetObjectRequest;
use gcloud_storage::http::objects::download::Range;
use crate::config::Rule;

async fn poll_gcs_config(
    gcs_bucket: String,
    gcs_object_path: String,
    router_arc_swap: Arc<ArcSwap<RuleRouter>>,
) {
    let mut interval = tokio::time::interval(std::time::Duration::from_secs(60));
    let config = match ClientConfig::default().with_auth().await {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Failed to create GCS client config: {}", e);
            return;
        }
    };
    let client = Client::new(config);

    loop {
        interval.tick().await;
        println!("Polling GCS for config updates...");

        let config_bytes = match client.download_object(&GetObjectRequest {
            bucket: gcs_bucket.clone(),
            object: gcs_object_path.clone(),
            ..Default::default()
        }, &Range::default()).await {
            Ok(s) => s,
            Err(e) => {
                eprintln!("Failed to get object stream: {}", e);
                continue;
            }
        };

        if config_bytes.is_empty() {
            eprintln!("Downloaded config file is empty");
            continue;
        }

        match serde_json::from_slice::<Vec<Rule>>(&config_bytes) {
            Ok(rules) => {
                let config = Config { rules };
                let new_router = Arc::new(RuleRouter::new(config));
                router_arc_swap.store(new_router);
                println!("Successfully updated router config from GCS.");
            }
            Err(e) => {
                eprintln!("Failed to parse config from GCS: {}", e);
            }
        }
    }
}

async fn handle(
    client_ip: IpAddr,
    req: Request<Body>,
    upstream_target: String,
    router_arc_swap: Arc<ArcSwap<RuleRouter>>,
) -> Result<Response<Body>, Infallible> {
    let path = req.uri().path().to_owned();
    let router = router_arc_swap.load(); // Load the current router for this request

    // The hyper_reverse_proxy::call function creates its own client, so we don't need one here.
    let response = match hyper_reverse_proxy::call(client_ip, &upstream_target, req).await {
        Ok(response) => response,
        Err(_error) => {
            return Ok(Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .body(Body::empty())
                .unwrap());
        }
    };

    let content_type = response
        .headers()
        .get(hyper::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok());

    if let Some(content_type) = content_type {
        if content_type.starts_with("text/html") {
            let (mut parts, body) = response.into_parts();
            let body_bytes = match to_bytes(body).await {
                Ok(bytes) => bytes,
                Err(_) => {
                    return Ok(Response::builder()
                        .status(StatusCode::INTERNAL_SERVER_ERROR)
                        .body(Body::from("Error buffering response body"))
                        .unwrap());
                }
            };

            let html_body = String::from_utf8_lossy(&body_bytes);
            let new_html: String;

            if let Some(rule) = router.match_rule(&path) {
                let document = Html::parse_document(&html_body);
                let selector = match Selector::parse(&rule.selector) {
                    Ok(selector) => selector,
                    Err(_) => {
                        // In a real application, you'd want to log this error.
                        // For now, we'll just return the original HTML.
                        return Ok(Response::from_parts(parts, Body::from(html_body.into_owned())));
                    }
                };

                new_html = if let Some(element) = document.select(&selector).next() {
                    let old_outer_html = element.html();
                    let old_inner_html = element.inner_html();
                    let new_outer_html =
                        old_outer_html.replacen(&old_inner_html, &rule.new_content, 1);
                    html_body.replacen(&old_outer_html, &new_outer_html, 1)
                } else {
                    html_body.to_string()
                };
            } else {
                new_html = html_body.to_string();
            }

            parts.headers.remove(hyper::header::CONTENT_LENGTH);
            parts.headers.remove(hyper::header::TRANSFER_ENCODING);

            return Ok(Response::from_parts(parts, Body::from(new_html)));
        }
    }

    Ok(response)
}

#[tokio::main]
async fn main() {
    let upstream_target = env::var("UPSTREAM_TARGET").expect("UPSTREAM_TARGET is not set");
    let listen_addr = "0.0.0.0:8080";
    let socket_addr: SocketAddr = listen_addr.parse().unwrap();

    let router_arc_swap;

    if let (Ok(gcs_bucket), Ok(gcs_object_path)) =
        (env::var("GCS_BUCKET"), env::var("GCS_OBJECT_PATH"))
    {
        println!("GCS config detected. Polling for config updates.");
        let initial_config = Config { rules: vec![] }; // Start with an empty config
        let router = RuleRouter::new(initial_config);
        router_arc_swap = Arc::new(ArcSwap::new(Arc::new(router)));

        let router_clone = router_arc_swap.clone();
        tokio::spawn(async move {
            poll_gcs_config(gcs_bucket, gcs_object_path, router_clone).await;
        });
    } else if let Ok(config_file_path) = env::var("CONFIG_FILE_PATH") {
        println!("Loading config from file: {}", config_file_path);
        let config_str = fs::read_to_string(config_file_path).expect("Failed to read config file");
        let rules: Vec<config::Rule> =
            serde_json::from_str(&config_str).expect("Failed to parse config file");
        let config = Config { rules };
        let router = RuleRouter::new(config);
        router_arc_swap = Arc::new(ArcSwap::new(Arc::new(router)));
    } else {
        panic!("Either CONFIG_FILE_PATH or GCS_BUCKET and GCS_OBJECT_PATH must be set.");
    }

    println!("Listening on {}", listen_addr);
    println!("Proxying to {}", upstream_target);

    let make_svc = make_service_fn(move |conn: &AddrStream| {
        let remote_addr = conn.remote_addr().ip();
        let upstream_target = upstream_target.clone();
        let router_arc_swap = router_arc_swap.clone();
        async move {
            Ok::<_, Infallible>(service_fn(move |req| {
                handle(remote_addr, req, upstream_target.clone(), router_arc_swap.clone())
            }))
        }
    });

    let server = Server::bind(&socket_addr).serve(make_svc);

    if let Err(e) = server.await {
        eprintln!("server error: {}", e);
    }
}