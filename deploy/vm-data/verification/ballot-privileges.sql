-- Metadata only. No votes are read or written.
SELECT has_table_privilege('pemira_app','public.ballots','INSERT') AS insert_allowed,
 NOT has_any_column_privilege('pemira_app','public.ballots','SELECT') AS read_blocked,
 NOT has_any_column_privilege('pemira_app','public.ballots','UPDATE') AS update_blocked,
 NOT has_table_privilege('pemira_app','public.ballots','DELETE') AS delete_blocked,
 NOT has_table_privilege('pemira_app','public.ballots','TRUNCATE') AS truncate_blocked,
 has_table_privilege('pemira_app','public.v_hasil','SELECT') AS aggregate_allowed;
