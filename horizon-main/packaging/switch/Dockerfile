FROM rustlang/rust:nightly AS builder
RUN apt-get update && apt-get install -y --no-install-recommends python3 git ca-certificates \
    && rm -rf /var/lib/apt/lists/*
RUN rustup component add rust-src
RUN cargo install --git https://github.com/aarch64-switch-rs/cargo-nx --rev 0dfe4a3 cargo-nx --locked
WORKDIR /build
COPY . .
RUN python3 packaging/switch/build.py --release --output /build/dist/horizon.nro
FROM scratch AS export
COPY --from=builder /build/dist/horizon.nro /horizon.nro
