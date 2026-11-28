# syntax=docker/dockerfile:1

# Keep in step with rust-toolchain.toml.
ARG RUST_VERSION=1.100.0
ARG CARGO_CHEF_VERSION=0.1.78

# ==============================================================================
# Chef: the Rust toolchain plus cargo-chef, shared by the planner and builder.
# ==============================================================================

FROM rust:${RUST_VERSION}-slim-trixie AS chef

ARG CARGO_CHEF_VERSION
RUN cargo install cargo-chef --locked --version ${CARGO_CHEF_VERSION}

WORKDIR /app

# ==============================================================================
# Planner: a recipe of the dependency graph.
# ==============================================================================

FROM chef AS planner

COPY . .
RUN cargo chef prepare --recipe-path recipe.json

# ==============================================================================
# Builder: dependencies are built from the recipe in their own cached layer.
# ==============================================================================

FROM chef AS builder

COPY --from=planner /app/recipe.json recipe.json
RUN cargo chef cook --release --locked --recipe-path recipe.json

COPY . .
RUN cargo build --release --locked --package coingecko-supply --bin coingecko-supply

# ==============================================================================
# Runtime: distroless, with only glibc and CA certificates.
# ==============================================================================

FROM gcr.io/distroless/cc-debian13:nonroot

# Set by CI from the crate version.
ARG VERSION=dev

LABEL org.opencontainers.image.title="coingecko-supply" \
      org.opencontainers.image.description="Token total and circulating supply API for CoinGecko" \
      org.opencontainers.image.version="${VERSION}" \
      org.opencontainers.image.source="https://github.com/TSxo/coingecko-supply-api" \
      org.opencontainers.image.licenses="MIT"

WORKDIR /app

COPY --from=builder /app/target/release/coingecko-supply /app/coingecko-supply
COPY --from=builder /app/configuration /app/configuration

USER nonroot
EXPOSE 3000

ENTRYPOINT ["/app/coingecko-supply"]
