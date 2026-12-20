# ---- Build stage: has the Rust compiler ----
FROM rust:1.100-slim-trixie AS build
RUN apt-get update \
    && apt-get install -y --no-install-recommends pkg-config libssl-dev \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app

COPY Cargo.toml Cargo.lock build.rs ./
COPY .sqlx ./.sqlx
COPY migrations ./migrations
COPY src ./src

ENV SQLX_OFFLINE=true
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --release \
    && cp target/release/rust-axum-rest-api /app/server

# ---- Runtime stage: only what the program needs to run ----
FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates libssl3t64 \
    && rm -rf /var/lib/apt/lists/*
RUN useradd --system --no-create-home app
USER app

COPY --from=build /app/server /usr/local/bin/server
EXPOSE 8080
CMD ["server"]