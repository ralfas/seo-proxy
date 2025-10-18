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

    let config_file_path =
        env::var("CONFIG_FILE_PATH").expect("CONFIG_FILE_PATH is not set");
    let config_str = fs::read_to_string(config_file_path).expect("Failed to read config file");
    let rules: Vec<config::Rule> = serde_json::from_str(&config_str).expect("Failed to parse config file");
    let config = Config { rules };
    let router = RuleRouter::new(config);

    let router_arc_swap = Arc::new(ArcSwap::new(Arc::new(router)));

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