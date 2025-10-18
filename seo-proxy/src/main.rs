use arc_swap::ArcSwap;
use hyper::server::conn::AddrStream;
use hyper::service::{make_service_fn, service_fn};
use hyper::Server;
use seo_proxy::config::{Config, Rule};
use seo_proxy::router::RuleRouter;
use seo_proxy::rewriter::handle;
use std::convert::Infallible;
use std::env;
use std::net::SocketAddr;
use std::sync::Arc;
use std::fs;
use gcloud_storage::client::{Client, ClientConfig};
use gcloud_storage::http::objects::get::GetObjectRequest;
use gcloud_storage::http::objects::download::Range;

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
        let rules: Vec<Rule> =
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