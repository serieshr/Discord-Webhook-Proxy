FROM rust:1.83-alpine AS builder

RUN apk add --no-cache musl-dev openssl-dev openssl-libs-static pkgconfig

WORKDIR /app

COPY Cargo.toml Cargo.lock ./

COPY src ./src

RUN cargo build --release

FROM alpine:3.19

RUN apk add --no-cache libgcc ca-certificates

COPY --from=builder /app/target/release/Discord-Webhook-Proxy /usr/local/bin/discord-webhook-proxy

ENV PORT=3000
ENV RATE_LIMIT_PER_MINUTE=30
ENV SKIP_VALIDATION=false

EXPOSE 3000

CMD ["discord-webhook-proxy"]