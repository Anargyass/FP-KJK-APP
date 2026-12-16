-- Compare effective rights without reading user records.
WITH cols AS (
 SELECT c.relname AS obj, a.attname AS col, c.oid AS relid, a.attnum AS num
 FROM pg_catalog.pg_attribute a JOIN pg_catalog.pg_class c ON c.oid = a.attrelid
 WHERE c.relnamespace = 'public'::regnamespace AND c.relname IN ('users','pemilihan')
 AND a.attnum > 0 AND NOT a.attisdropped
), checks AS (
 SELECT obj, col,
 has_column_privilege('pemira_app',relid,num,'SELECT') AS readable,
 has_column_privilege('pemira_app',relid,num,'UPDATE') AS writable,
 (obj = 'pemilihan' OR col IN ('id','username','nama','password_hash','role',
 'totp_secret_enc','totp_nonce','sudah_memilih')) AS expected_read,
 CASE WHEN obj = 'users' THEN col = 'sudah_memilih'
 ELSE col IN ('status','dibuka_at','ditutup_at') END AS expected_write
 FROM cols
)
SELECT *, (readable = expected_read AND writable = expected_write) AS ok
FROM checks ORDER BY obj,col;
