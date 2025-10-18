use arc_swap::ArcSwap;
use hyper::body::to_bytes;
use hyper::{Body, Request, Response, StatusCode};
use scraper::{Html, Selector};
use std::net::IpAddr;
use std::sync::Arc;

use crate::config::Rule;
use crate::router::RuleRouter;

pub fn rewrite_html(html_body: &str, rule: &Rule) -> String {
    let document = Html::parse_document(html_body);
    let selector = match Selector::parse(&rule.selector) {
        Ok(selector) => selector,
        Err(e) => {
            eprintln!("Failed to parse selector: {}", e);
            return html_body.to_string();
        }
    };

    if let Some(element) = document.select(&selector).next() {
        let old_outer_html = element.html();
        let old_inner_html = element.inner_html();
        let new_outer_html = old_outer_html.replacen(&old_inner_html, &rule.new_content, 1);
        html_body.replacen(&old_outer_html, &new_outer_html, 1)
    } else {
        html_body.to_string()
    }
}

pub async fn handle(
    client_ip: IpAddr,
    req: Request<Body>,
    upstream_target: String,
    router_arc_swap: Arc<ArcSwap<RuleRouter>>,
) -> Result<Response<Body>, hyper::Error> {
    let path = req.uri().path().to_owned();
    let router = router_arc_swap.load();

    let response = match hyper_reverse_proxy::call(client_ip, &upstream_target, req).await {
        Ok(response) => response,
        Err(_error) => {
            return Ok(Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .body(Body::empty())
                .unwrap());
        }
    };

    let rule = match router.match_rule(&path) {
        Some(rule) => rule,
        None => return Ok(response),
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
            let new_html = rewrite_html(&html_body, rule);

            parts.headers.remove(hyper::header::CONTENT_LENGTH);
            parts.headers.remove(hyper::header::TRANSFER_ENCODING);

            return Ok(Response::from_parts(parts, Body::from(new_html)));
        }
    }

    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rewrite_html_simple() {
        let html = "<html><head></head><body><h1>Old Title</h1><p>Some text</p><h2>Another heading</h2></body></html>";
        let rule = Rule {
            uri_pattern: "/".to_string(),
            selector: "h1".to_string(),
            new_content: "New Title".to_string(),
        };
        let rewritten_html = rewrite_html(html, &rule);
        assert!(rewritten_html.contains("<h1>New Title</h1>"));
        assert!(rewritten_html.contains("<p>Some text</p>"));
        assert!(rewritten_html.contains("<h2>Another heading</h2>"));
    }

    #[test]
    fn test_rewrite_html_no_match() {
        let html = "<html><head></head><body><h2>Another Title</h2></body></html>";
        let rule = Rule {
            uri_pattern: "/".to_string(),
            selector: "h1".to_string(),
            new_content: "New Title".to_string(),
        };
        let rewritten_html = rewrite_html(html, &rule);
        assert_eq!(html, rewritten_html);
    }

    #[test]
    fn test_rewrite_html_selector_does_not_exist() {
        let html = "<html><head></head><body><h1>A Title</h1></body></html>";
        let rule = Rule {
            uri_pattern: "/".to_string(),
            selector: "div.promo".to_string(),
            new_content: "New Promo Content".to_string(),
        };
        let rewritten_html = rewrite_html(html, &rule);
        assert_eq!(html, rewritten_html);
    }

    #[test]
    fn test_rewrite_html_complex_selector() {
        let html = "<html><body><div class=\"promo\"><h1>Promo Title</h1></div><p>Some other text</p></body></html>";
        let rule = Rule {
            uri_pattern: "/".to_string(),
            selector: "div.promo > h1".to_string(),
            new_content: "New Promo Title".to_string(),
        };
        let rewritten_html = rewrite_html(html, &rule);
        assert!(rewritten_html.contains("<h1>New Promo Title</h1>"));
        assert!(rewritten_html.contains("<p>Some other text</p>"));
    }
}