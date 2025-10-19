# Builder Stage
FROM rust:alpine as builder

# Install build dependencies
RUN apk add --no-cache musl-dev openssl-dev pkgconfig openssl-libs-static

ARG TARGETPLATFORM
ARG TARGETARCH

# Add the MUSL target for static compilation
RUN rustup target add x86_64-unknown-linux-musl && \
    rustup target add aarch64-unknown-linux-musl

WORKDIR /usr/src/app

# Copy dependencies manifest
COPY Cargo.toml Cargo.lock ./

# Build and cache dependencies
RUN mkdir src && echo "fn main(){}" > src/main.rs && \
    case ${TARGETARCH} in \
    "amd64") cargo build --release --target x86_64-unknown-linux-musl ;; \
    "arm64") cargo build --release --target aarch64-unknown-linux-musl ;; \
    esac

# Copy the actual source code
COPY src ./src
COPY config.toml ./

# Build the project, statically linked
# We are setting the linker to musl-gcc to create a static binary
RUN export RUSTFLAGS='-C target-feature=+crt-static' && \
    case ${TARGETARCH} in \
    "amd64") cargo build --release --target x86_64-unknown-linux-musl ;; \
    "arm64") cargo build --release --target aarch64-unknown-linux-musl ;; \
    esac

# Final Stage
FROM scratch

ARG TARGETARCH

# Copy the compiled binary from the builder stage
COPY --from=builder /usr/src/app/target/x86_64-unknown-linux-musl/release/seo-proxy /seo-proxy-amd64
COPY --from=builder /usr/src/app/target/aarch64-unknown-linux-musl/release/seo-proxy /seo-proxy-arm64

# Use a shell command to copy the correct binary and then execute it
CMD sh -c 'case ${TARGETARCH} in "amd64") cp /seo-proxy-amd64 /seo-proxy ;; "arm64") cp /seo-proxy-arm64 /seo-proxy ;; *) echo "Unsupported architecture: ${TARGETARCH}" && exit 1 ;; esac && /seo-proxy'

# Expose port 8080
EXPOSE 8080