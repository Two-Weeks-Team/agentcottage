PRAGMA query_only = ON;
SELECT 'schema_version', user_version FROM pragma_user_version;
SELECT 'integrity', integrity_check FROM pragma_integrity_check;
SELECT 'foreign_key_violations', count(*) FROM pragma_foreign_key_check;
SELECT 'effect', item, version, device, profile, approval_id, applied_at, hex(payload)
FROM artifact_effects ORDER BY profile;
SELECT 'approval', item, version, device, profile, id, valid_from, valid_until, epoch, revoked
FROM artifact_approvals ORDER BY profile;

SELECT 'missing_expected', count(*) FROM (
    SELECT 'fixture-note' AS item, 1 AS version, 'fixture-device' AS device, 'profile-a' AS profile, 'approval-1' AS approval_id
    UNION ALL SELECT 'fixture-note', 1, 'fixture-device', 'profile-b', 'approval-2'
    EXCEPT SELECT item, version, device, profile, approval_id FROM artifact_effects
);
SELECT 'unexpected_effects', count(*) FROM (
    SELECT item, version, device, profile, approval_id FROM artifact_effects
    EXCEPT SELECT 'fixture-note', 1, 'fixture-device', 'profile-a', 'approval-1'
    EXCEPT SELECT 'fixture-note', 1, 'fixture-device', 'profile-b', 'approval-2'
);
SELECT 'approval_unmatched', count(*) FROM artifact_effects AS effect
LEFT JOIN artifact_approvals AS approval ON
    (effect.approval_id, effect.item, effect.version, effect.device, effect.profile) =
    (approval.id, approval.item, approval.version, approval.device, approval.profile)
WHERE approval.id IS NULL;
SELECT 'payload_or_tick_mismatch', count(*) FROM artifact_effects
WHERE payload != CAST('An inert local fixture.' AS BLOB) OR applied_at != 51;
