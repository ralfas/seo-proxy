# Builder Stage
FROM rust:alpine AS builder

# Install build dependencies
RUN apk add --no-cache musl-dev openssl-dev pkgconfig openssl-libs-static

ARG TARGETARCH

# Add the MUSL target for static compilation
RUN rustup target add x86_64-unknown-linux-musl && \
    rustup target add aarch64-unknown-linux-musl

WORKDIR /usr/src/app

# Copy dependencies manifest
COPY Cargo.toml Cargo.lock ./

# Build and cache dependencies (using the dummy main.rs)
RUN mkdir src && echo "fn main(){}" > src/main.rs && \
    export RUSTFLAGS='-C target-feature=+crt-static' && \
    case ${TARGETARCH} in \
    "amd64") cargo build --release --target x86_64-unknown-linux-musl ;; \
    "arm64") cargo build --release --target aarch64-unknown-linux-musl ;; \
    esac

# Copy the actual source code
COPY src ./src
COPY config.toml ./

# Build the REAL application
RUN export RUSTFLAGS='-C target-feature=+crt-static' && \
    case ${TARGETARCH} in \
    "amd64") cargo build --release --target x86_64-unknown-linux-musl ;; \
    "arm64") cargo build --release --target aarch64-unknown-linux-musl ;; \
    esac

RUN export TARGET_DIR=$(case ${TARGETARCH} in "amd64") echo "x86_64-unknown-linux-musl" ;; "arm64") echo "aarch64-unknown-linux-musl" ;; esac) && \
    mkdir -p /dist && \
    cp /usr/src/app/target/${TARGET_DIR}/release/seo-proxy /dist/seo-proxy

# Final Stage
FROM scratch

COPY --from=builder /dist/seo-proxy /seo-proxy

CMD ["/seo-proxy"]

EXPOSE 8080