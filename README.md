# SEO Proxy ![Rust](https://img.shields.io/badge/rust-1.70.0-orange.svg)

## Overview

A high-performance, lightweight reverse proxy written in Rust, designed to rewrite HTML content on the fly based on configurable rules. It's built for sidecar deployments, fetching its configuration from a GCS bucket with zero-downtime hot-swapping.

## Core Features

*   **High-performance asynchronous reverse proxy** (hyper, tokio).
*   **Dynamic HTML content rewriting** (scraper).
*   **Rule-based matching on request URI** (matchit).
*   **Zero-downtime config hot-swapping** (arc-swap).
*   **Automatic config polling from a Google Cloud Storage (GCS) bucket.**
*   **Minimal, secure Docker image** (scratch base).
*   **Designed for Kubernetes/Nomad sidecar deployments.**

## Architecture Diagrams

### C4 Model: Container Diagram

```mermaid
graph TD
    subgraph "Client's Browser"
        User
    end

    subgraph "Your Infrastructure"
        User -- "Makes HTTP Request" --> SEO_Proxy
        SEO_Proxy -- "Forwards Request" --> Upstream_Service
    end

    subgraph "Google Cloud"
      GCS_Bucket[(GCS Bucket)]
    end

    SEO_Proxy -- "Polls for config.json" --> GCS_Bucket

    style SEO_Proxy fill:#4CAF50,stroke:#333,stroke-width:2px
    style Upstream_Service fill:#2196F3,stroke:#333,stroke-width:2px
```

### Deployment Diagram (Test Harness)

```mermaid
graph TD
    subgraph "Host Machine"
        User -- "curl http://localhost:8080" --> Port_8080
    end

    subgraph "Docker Network"
        Port_8080 -- "Routes to" --> Proxy_Service
        Proxy_Service -- "Proxies to http://upstream:9000" --> Upstream_Service
    end

    subgraph "Container 1: Upstream"
        Upstream_Service(Upstream Service <br> Listens on 9000)
    end

    subgraph "Container 2: SEO Proxy"
        Proxy_Service(SEO Proxy <br> Listens on 8080)
    end

    style Port_8080 fill:#f9f,stroke:#333,stroke-width:2px
```

## Development

For developers who wish to contribute to the `seo-proxy`, this section provides instructions on how to set up a local development environment.

### Prerequisites for Development

*   **Rust:** The core application is written in Rust. Please install the latest stable version of Rust using the official installer, `rustup`. [Installation Guide](https://www.rust-lang.org/tools/install).
*   **Docker and Docker Compose:** Required for running the end-to-end test harness, which includes a sample upstream service.
    *   [Install Docker](https://docs.docker.com/get-docker/)
    *   [Install Docker Compose](https://docs.docker.com/compose/install/)

### Building and Running Locally

1.  **Build the project:**
    Navigate to the `seo-proxy` directory and use Cargo to build the binary.
    ```bash
    cd seo-proxy
    cargo build
    ```

2.  **Run the Test Harness Upstream Service:**
    To run the proxy locally, you need an upstream service to proxy to. You can use the one provided in the test harness.
    ```bash
    sudo docker compose up -d upstream
    ```

3.  **Run the Proxy:**
    From the `seo-proxy` directory, run the application with `cargo run`. You must set the `UPSTREAM_TARGET` and `CONFIG_FILE_PATH` environment variables.
    ```bash
    cd seo-proxy
    UPSTREAM_TARGET=http://localhost:9000 CONFIG_FILE_PATH=../config.json cargo run
    ```
    The proxy will now be running on `http://localhost:8080`.

## Getting Started (Test Harness)

This project includes a Docker-based test harness to run the proxy and a sample upstream service locally.

### Prerequisites

*   [Docker](https://docs.docker.com/get-docker/)
*   [docker-compose](https://docs.docker.com/compose/install/)

### Steps

1.  **Clone the repository:**
    ```bash
    git clone <repository-url>
    cd <repository-name>
    ```

2.  **Build and run the services:**
    This command will build the Docker images for both the `proxy` and `upstream` services and run them in the background.

    ```bash
    sudo docker compose up --build -d
    ```

3.  **Verify the rewrite logic:**
    Use `curl` to test the proxy.

    *   This request will pass through the proxy to the upstream service without modification.
        ```bash
        curl http://localhost:8080/uri1
        # Expected Output: <h1>Hello URI 1</h1>
        ```

    *   This request will match a rule in `config.json` and the `<h1>` tag will be rewritten.
        ```bash
        curl http://localhost:8080/uri2
        # Expected Output: <h1>REWRITTEN URI 2</h1>
        ```

## Configuration

The proxy can be configured via a local JSON file or by polling a GCS bucket.

### Config File (`config.json`)

For local testing, you can mount a `config.json` file. The configuration is an array of `Rule` objects.

**Example `config.json`:**
```json
[
  {
    "uri_pattern": "/uri2",
    "selector": "h1",
    "new_content": "REWRITTEN URI 2"
  },
  {
    "uri_pattern": "/posts/:id",
    "selector": "title",
    "new_content": "New Title for Post"
  }
]
```

*   `uri_pattern`: The URI path to match against. Uses `matchit` syntax for dynamic segments (e.g., `/posts/:id`).
*   `selector`: A CSS selector used to find the HTML element to modify.
*   `new_content`: The new inner content for the selected element.

### Environment Variables

| Variable          | Description                                                                                             | Required     |
| ----------------- | ------------------------------------------------------------------------------------------------------- | ------------ |
| `UPSTREAM_TARGET` | The target service to proxy requests to (e.g., `http://localhost:9000`).                                 | **Yes**      |
| `CONFIG_FILE_PATH`| Path to a local JSON config file (e.g., `/config/config.json`). Used for local testing.                   | **If GCS not used** |
| `GCS_BUCKET`      | The GCS bucket to poll for the config file.                                                             | **If file not used** |
| `GCS_OBJECT_PATH` | The path to the config file in the GCS bucket (e.g., `configs/seo-proxy.json`).                         | **If file not used** |
| `RUST_LOG`        | (Optional) Set the logging level. (e.g., `info`, `seo_proxy=debug`).                                    | No           |

## Performance

To understand the performance characteristics and the overhead of the HTML rewriting logic, you can run a simple load test using a tool like `oha` or `hyperfine`.

First, ensure the test harness is running:
```bash
sudo docker compose up --build -d
```

### 1. Baseline (Proxying only)
This command benchmarks the raw proxying performance without any HTML content modification.

```bash
oha http://localhost:8080/uri1
```

### 2. With HTML Rewrite
This command benchmarks the performance including the HTML rewrite logic for a matching URI.

```bash
oha http://localhost:8080/uri2
```

**Analysis:**

Compare the `Requests/sec` and latency distributions (p90, p99) from the two runs. The difference will highlight the performance cost of parsing and rewriting the HTML on the fly. This overhead is typically very low but can be important for high-throughput services.

## Production Deployment (Sidecar)

In a production environment like Kubernetes, the `seo-proxy` is designed to run as a **sidecar container** alongside your main application container within the same Pod.

The `seo-proxy` handles all incoming traffic, rewrites HTML where necessary, and forwards the request to the main application running on `localhost`.

### Conceptual Kubernetes YAML

Here is a conceptual `Deployment` snippet showing the sidecar pattern.

```yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: my-webapp
spec:
  replicas: 3
  selector:
    matchLabels:
      app: my-webapp
  template:
    metadata:
      labels:
        app: my-webapp
    spec:
      containers:
      - name: my-app
        image: my-app-image:latest
        ports:
        - containerPort: 9000 # The main application port

      - name: seo-proxy-sidecar
        image: your-repo/seo-proxy:latest # Your proxy image
        ports:
        - containerPort: 8080 # The proxy's public-facing port
        env:
        - name: UPSTREAM_TARGET
          value: "http://localhost:9000" # Forwards to the main app
        - name: GCS_BUCKET
          value: "my-production-bucket"
        - name: GCS_OBJECT_PATH
          value: "configs/seo-proxy.json"
---
apiVersion: v1
kind: Service
metadata:
  name: my-webapp-service
spec:
  selector:
    app: my-webapp
  ports:
  - protocol: TCP
    port: 80       # The service port
    targetPort: 8080 # Route traffic to the SEO proxy's port
```

**Key Points:**
*   The Kubernetes `Service` (`my-webapp-service`) directs traffic to `targetPort: 8080`, which is the `seo-proxy-sidecar`.
*   The `seo-proxy-sidecar` receives the request, processes it, and forwards it to the `my-app` container at `http://localhost:9000`.
*   This decouples the proxy logic from your application code.