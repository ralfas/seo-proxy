use std::process::Command;
use std::time::Duration;
use tokio::time::sleep;

struct DockerComposeGuard;

impl Drop for DockerComposeGuard {
    fn drop(&mut self) {
        let _ = Command::new("sudo")
            .args(&["docker", "compose", "-f", "../docker-compose.yml", "down", "-v"])
            .status();
    }
}

#[tokio::test]
async fn test_e2e_with_manual_docker_compose() {
    let _guard = DockerComposeGuard;

    // Start services
    let status = Command::new("sudo")
        .args(&[
            "docker",
            "compose",
            "-f",
            "../docker-compose.yml",
            "up",
            "--build",
            "-d",
        ])
        .status()
        .expect("Failed to start docker-compose");
    assert!(status.success());

    // Wait for the proxy to be ready
    let client = reqwest::Client::new();
    let mut attempts = 0;
    loop {
        if attempts > 60 { // Increased timeout for CI environments
            panic!("Proxy did not become ready in time");
        }
        let res = client
            .get("http://localhost:8080/uri1")
            .header("Host", "upstream:9000")
            .send()
            .await;
        if let Ok(response) = res {
            if response.status().is_success() {
                break;
            }
        }
        sleep(Duration::from_secs(1)).await;
        attempts += 1;
    }

    // Test /uri1 (proxied)
    let res_uri1 = client
        .get("http://localhost:8080/uri1")
        .header("Host", "upstream:9000")
        .send()
        .await
        .unwrap();
    assert!(res_uri1.status().is_success());
    let body_uri1 = res_uri1.text().await.unwrap();
    assert!(body_uri1.contains("Hello URI 1"));

    // Test /uri2 (rewritten)
    let res_uri2 = client
        .get("http://localhost:8080/uri2")
        .header("Host", "upstream:9000")
        .send()
        .await
        .unwrap();
    assert!(res_uri2.status().is_success());
    let body_uri2 = res_uri2.text().await.unwrap();
    assert!(body_uri2.contains("REWRITTEN URI 2"));

    // Test /notfound (proxied 404)
    let res_notfound = client
        .get("http://localhost:8080/notfound")
        .header("Host", "upstream:9000")
        .send()
        .await
        .unwrap();
    assert_eq!(res_notfound.status(), 404);
}