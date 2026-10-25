FROM rust:1.94-alpine AS builder

RUN apk add --no-cache \
    build-base \
    openssl-dev \
    mysql-dev \
    pkgconfig \
    musl-dev \
    linux-headers \
    ca-certificates

WORKDIR /usr/src/app

COPY Cargo.toml Cargo.lock ./
RUN mkdir -p src && echo 'fn main() {}' > src/main.rs
RUN cargo build --release --locked || true

COPY . .
RUN touch src/main.rs && rm -f target/release/deps/currency_service* target/release/currency-service
RUN cargo build --release --locked

FROM alpine:3.18

RUN apk add --no-cache \
    ca-certificates \
    mariadb-connector-c \
    openssl

WORKDIR /usr/local/bin

COPY --from=builder /usr/src/app/target/release/currency-service ./currency-service
COPY --from=builder /usr/src/app/migrations ./migrations

RUN adduser -D app && chown -R app:app ./currency-service ./migrations
USER app

EXPOSE 3003

CMD ["./currency-service"]
