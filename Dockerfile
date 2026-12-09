FROM rust:1.100-alpine3.24 AS builder

RUN apk add --no-cache musl-dev

WORKDIR /app

COPY Cargo.toml Cargo.lock ./
RUN mkdir src \
    && echo "fn main() {}" > src/main.rs \
    && cargo build --release --locked \
    && rm -rf src

COPY src ./src
COPY templates ./templates
RUN touch src/main.rs && cargo build --release --locked

FROM scratch

COPY --from=builder /app/target/release/ident /ident

USER 65534:65534
ENV LISTEN_ADDR=[::]:8080
EXPOSE 8080

HEALTHCHECK --interval=30s --timeout=5s --start-period=5s --retries=3 CMD ["/ident", "healthcheck"]

ENTRYPOINT ["/ident"]
