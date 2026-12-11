#!/bin/sh
# Skrip init superuser (KONTRAK-API B5 bagian 1).
# Dijalankan otomatis oleh image postgres saat volume masih kosong.
# Membuat dua role: pemira_migrate (pemilik tabel) dan pemira_app (hak minimal).
# Password datang dari env, tidak ditulis di file ini.
set -eu

: "${DB_MIGRATE_PASSWORD:?DB_MIGRATE_PASSWORD belum diisi di .env}"
: "${DB_APP_PASSWORD:?DB_APP_PASSWORD belum diisi di .env}"

psql -v ON_ERROR_STOP=1 \
     -v dbname="$POSTGRES_DB" \
     -v pw_migrate="$DB_MIGRATE_PASSWORD" \
     -v pw_app="$DB_APP_PASSWORD" \
     --username "$POSTGRES_USER" \
     --dbname "$POSTGRES_DB" <<'EOSQL'
CREATE ROLE pemira_migrate LOGIN PASSWORD :'pw_migrate' NOSUPERUSER NOCREATEDB NOCREATEROLE;
CREATE ROLE pemira_app     LOGIN PASSWORD :'pw_app'     NOSUPERUSER NOCREATEDB NOCREATEROLE;
REVOKE ALL ON DATABASE :"dbname" FROM PUBLIC;
GRANT CONNECT ON DATABASE :"dbname" TO pemira_migrate, pemira_app;
ALTER SCHEMA public OWNER TO pemira_migrate;
REVOKE ALL ON SCHEMA public FROM PUBLIC;
GRANT USAGE ON SCHEMA public TO pemira_app;
EOSQL
