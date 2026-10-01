ARG RUST_VERSION=1.98

FROM docker.io/library/rust:${RUST_VERSION}-slim-bookworm AS builder

WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src src
COPY migrations migrations
COPY .sqlx .sqlx
ENV SQLX_OFFLINE=true
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --release --locked \
    && cp target/release/lunsj /usr/local/bin/

FROM gcr.io/distroless/cc-debian12:nonroot

COPY --from=builder /usr/local/bin/lunsj /usr/local/bin/lunsj

ENV PORT=3000
EXPOSE 3000
ENTRYPOINT ["/usr/local/bin/lunsj"]
