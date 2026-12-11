# --- Tahap 1: build ---
FROM rust:1.100-slim-trixie AS build
WORKDIR /app

# Dependensi dibangun dulu (dengan sumber kosong) supaya tersimpan di cache layer.
COPY Cargo.toml Cargo.lock ./
RUN mkdir src && echo 'fn main() {}' > src/main.rs && touch src/lib.rs \
    && cargo build --release --locked && rm -rf src

# Folder migrations ikut disalin karena ditanam ke binary.
COPY . .
RUN touch src/main.rs src/lib.rs && cargo build --release --locked

# --- Tahap 2: jalan ---
FROM debian:trixie-slim
RUN useradd --system --uid 10001 --no-create-home --shell /usr/sbin/nologin pemira
COPY --from=build /app/target/release/pemira-backend /usr/local/bin/pemira-backend
USER 10001
EXPOSE 8080
# Perintah: serve (bawaan) | migrate | seed | healthcheck
ENTRYPOINT ["/usr/local/bin/pemira-backend"]
CMD ["serve"]
