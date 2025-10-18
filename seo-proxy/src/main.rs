use hyper::server::conn::AddrStream;
use hyper::service::{make_service_fn, service_fn};
use hyper::{Body, Client, Request, Response, Server, StatusCode};
use std::convert::Infallible;
use std::env;
use std::net::{IpAddr, SocketAddr};

async fn handle(
    client_ip: IpAddr,
    req: Request<Body>,
    upstream_target: String,
) -> Result<Response<Body>, Infallible> {
    let client = Client::new();
    match hyper_reverse_proxy::call(client_ip, &upstream_target, req).await {
        Ok(response) => Ok(response),
        Err(_error) => Ok(Response::builder()
            .status(StatusCode::INTERNAL_SERVER_ERROR)
            .body(Body::empty())
            .unwrap()),
    }
}

#[tokio::main]
async fn main() {
    let upstream_target = env::var("UPSTREAM_TARGET").expect("UPSTREAM_TARGET is not set");
    let listen_addr = "127.0.0.1:8080";
    let socket_addr: SocketAddr = listen_addr.parse().unwrap();

    println!("Listening on {}", listen_addr);
    println!("Proxying to {}", upstream_target);

    let make_svc = make_service_fn(move |conn: &AddrStream| {
        let remote_addr = conn.remote_addr().ip();
        let upstream_target = upstream_target.clone();
        async move {
            Ok::<_, Infallible>(service_fn(move |req| {
                handle(remote_addr, req, upstream_target.clone())
            }))
        }
    });

    let server = Server::bind(&socket_addr).serve(make_svc);

    if let Err(e) = server.await {
        eprintln!("server error: {}", e);
    }
}