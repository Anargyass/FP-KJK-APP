#!/bin/sh
# Semua tes backend lewat Docker (tanpa memasang Rust). Jalankan dari mana saja:
#   sh backend/uji.sh
set -eu
export MSYS_NO_PATHCONV=1
ROOT="$(cd "$(dirname "$0")/.." && (pwd -W 2>/dev/null || pwd))"
NET=pemira-uji
DB=pemira-uji-db

# Salinan skrip init dengan akhir baris LF (checkout Windows bisa memberi CRLF).
INIT="$(mktemp -d)"
tr -d '\r' < "$ROOT/deploy/db/00-roles.sh" > "$INIT/00-roles.sh"
INIT_HOST="$(cd "$INIT" && (pwd -W 2>/dev/null || pwd))"

bersihkan() {
    docker rm -fv "$DB" >/dev/null 2>&1 || true
    docker network rm "$NET" >/dev/null 2>&1 || true
}
trap 'bersihkan; rm -rf "$INIT"' EXIT
bersihkan

docker network create "$NET" >/dev/null
# Sandi di bawah hanya untuk database tes sekali pakai.
docker run -d --name "$DB" --network "$NET" \
    -e POSTGRES_DB=pemira -e POSTGRES_PASSWORD=uji \
    -e DB_MIGRATE_PASSWORD=uji -e DB_APP_PASSWORD=uji \
    -v "$INIT_HOST:/docker-entrypoint-initdb.d:ro" postgres:16-alpine >/dev/null
for _ in $(seq 1 60); do
    docker exec "$DB" pg_isready -h 127.0.0.1 -U postgres -d pemira >/dev/null 2>&1 && break
    sleep 1
done

docker run --rm --network "$NET" \
    -v "$ROOT/backend:/app" -v pemira-cargo:/usr/local/cargo/registry -v pemira-target:/target \
    -e CARGO_TARGET_DIR=/target -w /app \
    -e TEST_MIGRATE_URL="postgres://pemira_migrate:uji@$DB:5432/pemira" \
    -e TEST_APP_URL="postgres://pemira_app:uji@$DB:5432/pemira" \
    rust:1 cargo test --locked -- --include-ignored --test-threads=1
