use crate::{
    AppointmentAuthority, DocumentReadback, DocumentReadbackConsent, DocumentReadbackCursor,
    DocumentReadbackEntry, DocumentReadbackHostRoster, DocumentReadbackScope,
    DocumentReadbackSnapshot, DocumentReadbackWindow, Error, FixtureCaller, Ledger, appointment,
    decision, execution, readback_snapshot::snapshot_on, settlement::document_readback_on,
    team_wire,
};
use rusqlite::{OptionalExtension, Transaction, params};
use std::{collections::BTreeMap, num::NonZeroU64};

pub(crate) fn install(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS document_readback_heads (
             device_id TEXT PRIMARY KEY NOT NULL,
             through_seq INTEGER NOT NULL CHECK(through_seq > 0)
         );
         CREATE TABLE IF NOT EXISTS document_readback_events (
             device_id TEXT NOT NULL REFERENCES document_readback_heads(device_id),
             seq INTEGER NOT NULL CHECK(seq > 0),
             execution_id TEXT NOT NULL UNIQUE REFERENCES effect_receipts(execution_id),
             measured_at TEXT NOT NULL,
             retain_until INTEGER NOT NULL,
             PRIMARY KEY(device_id,seq)
         );",
    )
}

#[cfg(unix)]
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DeviceReadbackMeasurement {
    device_id: String,
    measured_at: String,
    retain_until: i64,
}

#[cfg(unix)]
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LocalReadbackRequest {
    device_id: String,
    retain_until: i64,
}

#[cfg(unix)]
pub(crate) fn local_utc_seconds() -> Option<i64> {
    use std::time::{SystemTime, UNIX_EPOCH};

    i64::try_from(SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs()).ok()
}

#[cfg(unix)]
impl LocalReadbackRequest {
    pub(crate) fn require_device(&self, device: &str, now: i64) -> Result<(), Error> {
        if self.device_id != device || self.retain_until <= now {
            return Err(Error::InvalidEffectReport);
        }
        Ok(())
    }

    pub(crate) fn record_observation(
        &self,
        tx: &Transaction<'_>,
        attempt: &crate::EffectAttempt,
        verified_seconds: Option<i64>,
    ) -> Result<(), Error> {
        let (crate::EffectAttempt::Confirmed(receipt), Some(seconds)) = (attempt, verified_seconds)
        else {
            return Ok(());
        };
        // Format the captured epoch seconds without consulting a clock here.
        let measured_at = tx.query_row(
            "SELECT strftime('%Y-%m-%dT%H:%M:%SZ', ?1, 'unixepoch')",
            [seconds],
            |row| row.get::<_, Option<String>>(0),
        )?;
        let Some(measured_at) = measured_at else {
            return Ok(());
        };
        record_on(
            tx,
            receipt,
            &DeviceReadbackMeasurement {
                device_id: self.device_id.clone(),
                measured_at,
                retain_until: self.retain_until,
            },
        )
    }
}

fn head(tx: &Transaction<'_>, device: &str) -> rusqlite::Result<Option<i64>> {
    tx.query_row(
        "SELECT through_seq FROM document_readback_heads WHERE device_id=?1",
        [device],
        |row| row.get(0),
    )
    .optional()
}

/// Called only for a newly inserted receipt, before committing
/// its transaction. A replay cannot allocate a sequence or change the sample.
#[cfg(unix)]
pub(crate) fn record_on(
    tx: &Transaction<'_>,
    receipt: &crate::EffectReceipt,
    sample: &DeviceReadbackMeasurement,
) -> Result<(), Error> {
    let observed = receipt.observed_at;
    let device = &receipt.observation.device;
    if &sample.device_id != device
        || !team_wire::identifier(device)
        || !team_wire::utc(&sample.measured_at)
        || sample.retain_until <= observed
    {
        return Err(Error::InvalidEffectReport);
    }

    let through = head(tx, device)?.unwrap_or(0);
    let shape: (i64, i64) = tx.query_row(
        "SELECT count(*),coalesce(max(seq),0) FROM document_readback_events WHERE device_id=?1",
        [device],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    if shape != (through, through) {
        return Err(Error::InvalidTransition);
    }
    if through > 0 {
        let latest = tx
            .query_row(
                "SELECT e.measured_at,e.retain_until,r.observed_at
                 FROM document_readback_events e JOIN effect_receipts r
                   ON r.execution_id=e.execution_id AND r.device=e.device_id
                 WHERE e.device_id=?1 AND e.seq=?2",
                params![device, through],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, i64>(2)?,
                    ))
                },
            )
            .optional()?
            .ok_or(Error::InvalidTransition)?;
        if !team_wire::utc(&latest.0)
            || sample.measured_at < latest.0
            || sample.retain_until < latest.1
            || observed < latest.2
        {
            return Err(Error::InvalidEffectReport);
        }
    }
    let seq = through.checked_add(1).ok_or(Error::InvalidTransition)?;
    tx.execute(
        "INSERT INTO document_readback_heads(device_id,through_seq) VALUES(?1,?2)
         ON CONFLICT(device_id) DO UPDATE SET through_seq=excluded.through_seq",
        params![device, seq],
    )?;
    tx.execute(
        "INSERT INTO document_readback_events(device_id,seq,execution_id,measured_at,retain_until)
         VALUES(?1,?2,?3,?4,?5)",
        params![
            device,
            seq,
            receipt.observation.execution_id,
            sample.measured_at,
            sample.retain_until
        ],
    )?;
    Ok(())
}

struct RecordedEvent {
    seq: u64,
    execution_id: String,
    measured_at: String,
    retain_until: i64,
    observed_at: i64,
    physical_id: String,
}

fn has_unmeasured_receipt(
    tx: &Transaction<'_>,
    owner: &FixtureCaller,
    device: &str,
    authorized_since: i64,
) -> Result<bool, Error> {
    let mut statement = tx.prepare(
        "SELECT r.execution_id FROM effect_receipts r
         JOIN execution_outbox x ON x.id=r.execution_id
         JOIN case_approvals a ON a.id=x.approval_id
         JOIN decision_cases c ON c.id=a.case_id
         WHERE r.device=?1 AND r.observed_at>=?2 AND c.owner=?3
           AND NOT EXISTS (SELECT 1 FROM document_readback_events e
               WHERE e.execution_id=r.execution_id AND e.device_id=r.device)",
    )?;
    let candidates = statement.query_map(params![device, authorized_since, owner.0], |row| {
        row.get::<_, String>(0)
    })?;
    for id in candidates {
        if execution::document_start(tx, &id?)? {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(crate) type DocumentAgentAliases = BTreeMap<String, [Option<NonZeroU64>; 2]>;

pub(crate) struct DocumentHostProjection<'a, 'roster> {
    pub(crate) roster: &'a DocumentReadbackHostRoster<'roster>,
    pub(crate) aliases: Option<&'a mut DocumentAgentAliases>,
}

struct DocumentParties {
    writer: AppointmentAuthority,
    observer: Option<AppointmentAuthority>,
}

// These are the exact participants of an already authorized readback.
// Their display aliases and consent come from the registered parent.
fn current_document_parties_on(
    tx: &Transaction<'_>,
    readback: &DocumentReadback,
    now: i64,
) -> Result<Option<DocumentParties>, Error> {
    let observation = &readback.receipt.observation;
    let execution = execution::require_execution(tx, &observation.execution_id)?;
    let approval = &execution.intent.request.approval_id;
    let Some(writer) = appointment::approval_authority(tx, approval)? else {
        return Ok(None);
    };
    let case = decision::active_case(tx, &readback.case_id, now)?;
    appointment::require_current_document_writer(
        tx,
        &writer,
        &readback.executor,
        &case,
        (&observation.device, &observation.physical_id),
        now,
    )?;
    let observer = execution::require_observer(
        tx,
        &execution,
        &FixtureCaller(readback.receipt.observer.clone()),
        &observation.device,
        &observation.physical_id,
        &observation.target.id,
        now,
    )?;
    Ok(Some(DocumentParties { writer, observer }))
}

impl Ledger {
    /// Loads the recorded device stream and resolves the page in one read
    /// transaction. The adapter supplies fresh registration consent.
    pub fn document_readback_source_snapshot(
        &self,
        owner: &FixtureCaller,
        scope: DocumentReadbackScope<'_>,
        consent: Option<&DocumentReadbackConsent<'_>>,
        after_seq: Option<&DocumentReadbackCursor>,
        now: i64,
    ) -> Result<DocumentReadbackSnapshot, Error> {
        self.document_readback_machine_snapshot(owner, scope, consent, after_seq, now, None)
    }

    pub(crate) fn document_readback_machine_snapshot(
        &self,
        owner: &FixtureCaller,
        scope: DocumentReadbackScope<'_>,
        consent: Option<&DocumentReadbackConsent<'_>>,
        after_seq: Option<&DocumentReadbackCursor>,
        now: i64,
        projection: Option<DocumentHostProjection<'_, '_>>,
    ) -> Result<DocumentReadbackSnapshot, Error> {
        use DocumentReadbackSnapshot::Unavailable;

        let Some(authorized_since) =
            consent.and_then(|proof| proof.authorized_since(owner, scope, now))
        else {
            return Ok(Unavailable);
        };
        let tx = self.connection.unchecked_transaction()?;
        let (roster, mut aliases) =
            projection.map_or((None, None), |view| (Some(view.roster), view.aliases));
        let mut current = |readback: &DocumentReadback| {
            let Some(roster) = roster else {
                return Ok(true);
            };
            let Some(parties) = current_document_parties_on(&tx, readback, now)? else {
                return Ok(false);
            };
            if !roster.covers(readback) {
                return Ok(false);
            }
            let writer = roster.assignment_alias(&readback.executor, &parties.writer);
            let observer = parties.observer.as_ref().and_then(|authority| {
                roster.assignment_alias(&readback.receipt.observer, authority)
            });
            if !roster.allows_assignment(writer) || !roster.allows_assignment(observer) {
                return Ok(false);
            }
            if let Some(aliases) = aliases.as_deref_mut() {
                aliases.insert(
                    readback.receipt.observation.execution_id.clone(),
                    [writer, observer],
                );
            }
            Ok(true)
        };
        let Some(through_seq) = head(&tx, scope.source_device)? else {
            return Ok(Unavailable);
        };
        let events = tx
            .prepare(
                "SELECT e.seq,e.execution_id,e.measured_at,e.retain_until,r.observed_at,r.physical_id
             FROM document_readback_events e
             JOIN effect_receipts r ON r.execution_id=e.execution_id AND r.device=e.device_id
             JOIN team_writes w ON w.execution_id=e.execution_id
             WHERE e.device_id=?1 ORDER BY e.seq",
            )?
            .query_map([scope.source_device], |row| {
                let seq: i64 = row.get(0)?;
                Ok(RecordedEvent {
                    seq: u64::try_from(seq)
                        .map_err(|_| rusqlite::Error::IntegralValueOutOfRange(0, seq))?,
                    execution_id: row.get(1)?,
                    measured_at: row.get(2)?,
                    retain_until: row.get(3)?,
                    observed_at: row.get(4)?,
                    physical_id: row.get(5)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let Some(latest) = events.last() else {
            return Ok(Unavailable);
        };
        if u64::try_from(through_seq).ok() != Some(latest.seq)
            || latest.observed_at < authorized_since
            || latest.observed_at > now
            || events.iter().enumerate().any(|(position, event)| {
                event.seq != position as u64 + 1
                    || !team_wire::utc(&event.measured_at)
                    || event.retain_until <= event.observed_at
            })
            || events.windows(2).any(|pair| {
                pair[1].observed_at < pair[0].observed_at
                    || pair[1].measured_at < pair[0].measured_at
                    || pair[1].retain_until < pair[0].retain_until
            })
            || has_unmeasured_receipt(&tx, owner, scope.source_device, authorized_since)?
        {
            return Ok(Unavailable);
        }
        // Do not expose a previous registration's prefix. The position stays
        // the source position, even though the new registration starts later.
        let prefix = events.partition_point(|event| event.observed_at < authorized_since);
        if roster
            .and_then(DocumentReadbackHostRoster::physical_scope)
            .is_some_and(|physical_id| {
                events[prefix..]
                    .iter()
                    .any(|event| event.physical_id != physical_id)
            })
        {
            return Ok(Unavailable);
        }
        // If retention hides the entire page, its watermark still carries a
        // measurement. Check that evidence before exposing the watermark.
        if latest.retain_until <= now {
            let Some(readback) = document_readback_on(
                &tx,
                owner,
                scope,
                authorized_since,
                &latest.execution_id,
                now,
            )?
            else {
                return Ok(Unavailable);
            };
            if !current(&readback)? {
                return Ok(Unavailable);
            }
        }
        let retained_after = events[..prefix].last().map_or(0, |event| event.seq);
        let entries: Vec<_> = events[prefix..]
            .iter()
            .map(|event| DocumentReadbackEntry {
                seq: event.seq,
                execution_id: &event.execution_id,
                retain_until: event.retain_until,
            })
            .collect();
        let window = DocumentReadbackWindow {
            scope,
            retained_after,
            through_seq: latest.seq,
            measured_at: &latest.measured_at,
            entries: &entries,
        };
        let mut result = snapshot_on(
            &tx,
            owner,
            authorized_since,
            &window,
            after_seq,
            now,
            current,
        )?;
        if let DocumentReadbackSnapshot::Full(page) | DocumentReadbackSnapshot::Delta(page) =
            &mut result
        {
            for event in &mut page.events {
                let Ok(index) = events.binary_search_by_key(&event.seq, |row| row.seq) else {
                    return Ok(Unavailable);
                };
                event.measured_at = Some(events[index].measured_at.clone());
            }
        }
        Ok(result)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::{EffectAttempt, EffectObservation, EffectReceipt, TargetSnapshot};

    #[test]
    fn fake_local_clock_keeps_same_second_replays_and_rejects_other_devices() {
        let mut db = rusqlite::Connection::open_in_memory().unwrap();
        db.execute_batch(
            "PRAGMA foreign_keys=ON;
             CREATE TABLE effect_receipts(
                 execution_id TEXT PRIMARY KEY, device TEXT NOT NULL, observed_at INTEGER NOT NULL
             );
             INSERT INTO effect_receipts VALUES
                 ('first','mac-a',24),('second','mac-a',24),
                 ('unmeasured','mac-a',24),('mismatch','mac-a',24);",
        )
        .unwrap();
        let tx = db.transaction().unwrap();
        install(&tx).unwrap();

        let request = LocalReadbackRequest {
            device_id: "mac-a".into(),
            retain_until: 90,
        };
        let receipt = |id: &str| EffectReceipt {
            observation: EffectObservation {
                execution_id: id.into(),
                device: "mac-a".into(),
                physical_id: "workspace".into(),
                target: TargetSnapshot {
                    id: "schedule.md".into(),
                    digest: [0; 32],
                },
            },
            observer: "audit".into(),
            observed_at: 24,
        };
        let fake_clock = || Some(1_893_456_001);
        request
            .record_observation(
                &tx,
                &EffectAttempt::Confirmed(receipt("first")),
                fake_clock(),
            )
            .unwrap();
        request
            .record_observation(&tx, &EffectAttempt::Replay(receipt("first")), fake_clock())
            .unwrap();
        assert_eq!(head(&tx, "mac-a").unwrap(), Some(1));
        request
            .record_observation(&tx, &EffectAttempt::Confirmed(receipt("unmeasured")), None)
            .unwrap();
        request
            .record_observation(
                &tx,
                &EffectAttempt::Replay(receipt("unmeasured")),
                fake_clock(),
            )
            .unwrap();
        request
            .record_observation(
                &tx,
                &EffectAttempt::Confirmed(receipt("second")),
                fake_clock(),
            )
            .unwrap();
        let wrong = LocalReadbackRequest {
            device_id: "mac-b".into(),
            retain_until: 90,
        };
        assert!(matches!(
            wrong.require_device("mac-a", 24),
            Err(Error::InvalidEffectReport)
        ));
        assert!(matches!(
            wrong.record_observation(
                &tx,
                &EffectAttempt::Confirmed(receipt("mismatch")),
                fake_clock()
            ),
            Err(Error::InvalidEffectReport)
        ));
        assert_eq!(head(&tx, "mac-a").unwrap(), Some(2));
        assert_eq!(head(&tx, "mac-b").unwrap(), None);
        let rows = tx
            .prepare(
                "SELECT seq,execution_id,measured_at FROM document_readback_events ORDER BY seq",
            )
            .unwrap()
            .query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        assert_eq!(
            rows,
            [
                (1, "first".into(), "2030-01-01T00:00:01Z".into()),
                (2, "second".into(), "2030-01-01T00:00:01Z".into()),
            ]
        );
    }
}
