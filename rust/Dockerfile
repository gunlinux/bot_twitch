# syntax=docker/dockerfile:1

FROM rust:1-alpine AS builder

RUN apk add --no-cache gcc musl-dev

WORKDIR /app
COPY rust/Cargo.toml rust/Cargo.lock ./
COPY rust/src ./src
RUN cargo build --release --locked

FROM alpine:3.22 AS runtime

RUN apk add --no-cache ca-certificates

WORKDIR /app
COPY --from=builder /app/target/release/bot_twitch /usr/local/bin/bot_twitch
COPY commands ./commands

ENV DB_PATH=/data/bot_twitch.db \
    FILE_LOG=

USER 1000:1000

ENTRYPOINT ["bot_twitch"]
CMD ["worker"]
