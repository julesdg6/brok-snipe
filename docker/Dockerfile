# Build stage
FROM rust:1.98-slim-bookworm AS builder

RUN apt-get update && apt-get install -y pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*

WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY web ./web

RUN cargo build --release

# Runtime stage
FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY --from=builder /build/target/release/brok-snipe .
COPY web ./web

# Create appdata directory
RUN mkdir -p /appdata

ENV BROK_SNIPER_PORT=3647
ENV BROK_SNIPER_DATA_DIR=/appdata

EXPOSE 3647

VOLUME ["/appdata"]

CMD ["./brok-snipe"]