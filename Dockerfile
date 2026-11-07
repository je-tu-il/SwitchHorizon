FROM devkitpro/devkita64:latest

WORKDIR /app
COPY . .

# Dépendances supplémentaires Rust
RUN curl https://sh.rustup.rs -sSf | sh -s -- -y --default-toolchain nightly
ENV PATH="/root/.cargo/bin:${PATH}"
RUN rustup target add aarch64-unknown-none

CMD ["cargo", "check"]
