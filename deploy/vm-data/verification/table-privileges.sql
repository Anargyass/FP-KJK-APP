-- Run in pemira. An absent relation yields NULL and a failed check.
-- Order: SELECT, INSERT, UPDATE, DELETE, TRUNCATE (table-level only).
WITH expected(obj, grants) AS (VALUES
 ('users', ARRAY[false,false,false,false,false]),
 ('sessions', ARRAY[true,true,false,true,false]),
 ('candidates', ARRAY[true,false,false,false,false]),
 ('ballots', ARRAY[false,true,false,false,false]),
 ('tanda_terima', ARRAY[true,true,false,false,false]),
 ('pemilihan', ARRAY[true,false,false,false,false]),
 ('v_hasil', ARRAY[true,false,false,false,false]),
 ('_sqlx_migrations', ARRAY[false,false,false,false,false])
), checks AS (
 SELECT obj, p, grants[i::int] AS wanted,
        has_table_privilege('pemira_app', to_regclass('public.' || obj)::oid, p) AS actual
 FROM expected CROSS JOIN unnest(ARRAY['SELECT','INSERT','UPDATE','DELETE','TRUNCATE'])
 WITH ORDINALITY AS rights(p,i)
)
SELECT obj, p, wanted, actual, actual IS NOT DISTINCT FROM wanted AS ok
FROM checks ORDER BY obj,p;
