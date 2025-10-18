# Builder Stage
FROM rust:alpine as builder

# Install build dependencies
RUN apk add --no-cache musl-dev openssl-dev pkgconfig openssl-libs-static

# Add the MUSL target for static compilation
RUN rustup target add x86_64-unknown-linux-musl

WORKDIR /usr/src/app

# Copy dependencies manifest
COPY Cargo.toml Cargo.lock ./

# Build and cache dependencies
RUN mkdir src && echo "fn main(){}" > src/main.rs && cargo build --release --target x86_64-unknown-linux-musl

# Copy the actual source code
COPY src ./src
COPY config.toml ./

# Build the project, statically linked
# We are setting the linker to musl-gcc to create a static binary
RUN RUSTFLAGS='-C target-feature=+crt-static' cargo build --release --target x86_64-unknown-linux-musl

# Final Stage
FROM scratch

# Copy the compiled binary from the builder stage
COPY --from=builder /usr/src/app/target/x86_64-unknown-linux-musl/release/seo-proxy /seo-proxy

# Expose port 8080
EXPOSE 8080

# Set the command to run the binary
CMD ["/seo-proxy"]