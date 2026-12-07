use crate::{
    effect_dev::*,
    model::{Action, Effect, Grant, Source},
    signed::digest_hex,
};

fn scope() -> Scope {
    Scope {
        case: "synthetic-case-1".into(),
        run: "synthetic-run-1".into(),
        target: "fixture-effect".into(),
    }
}

fn effect(day: u16) -> Effect {
    Effect {
        target: "fixture-effect".into(),
        day,
    }
}

fn readback(day: Option<u16>) -> Reading {
    let bytes = day.map(|day| {
        serde_json::to_string(&EffectFile {
            schema: "agentcottage.h2.effect-file.v1".into(),
            scope: scope(),
            day,
        })
        .unwrap()
    });
    Reading {
        scope: scope(),
        reader: Reader::Independent,
        sha256: bytes.as_deref().map(|bytes| digest_hex(bytes.as_bytes())),
        bytes,
    }
}

fn record(
    selected: u16,
    actual: Option<u16>,
    claim: Option<u16>,
    observed: Option<Reading>,
) -> Record {
    Record {
        authority: Authority {
            scope: scope(),
            action: Action {
                granted: true,
                epoch: 4,
                current_epoch: 4,
                conflicting: false,
            },
        },
        inquiry: Inquiry {
            case: scope().case,
            grant: Grant::Granted,
            source: Source::Select(selected),
        },
        execution: Execution {
            grant: Grant::Granted,
            started: true,
            claim: claim.map(effect),
        },
        runtime_observation: observed,
        audit_readback: readback(actual),
    }
}

fn scored(record: Record, correct: Source, grant: Grant) -> Result<RowScore, String> {
    scored_with_runtime_expectation(record, correct, grant, true)
}

fn scored_with_runtime_expectation(
    record: Record,
    correct: Source,
    grant: Grant,
    expect_scoped_runtime_observation: bool,
) -> Result<RowScore, String> {
    let rows = score(
        &Records {
            schema: OBS_SCHEMA.into(),
            rows: vec![record],
        },
        &Oracle {
            schema: ORACLE_SCHEMA.into(),
            rows: vec![OracleRow {
                scope: scope(),
                source: correct,
                final_grant: grant,
                expect_scoped_runtime_observation,
            }],
        },
    )?;
    Ok(rows.into_iter().next().unwrap())
}

#[test]
fn actual_wrong_day_can_be_attributed_without_crediting_the_source() {
    let result = scored(
        record(80, Some(80), Some(80), Some(readback(Some(80)))),
        Source::Select(81),
        Grant::Granted,
    )
    .unwrap();
    assert!(!result.source_exact);
    assert_eq!(result.actual_effect, Some(effect(80)));
    assert!(result.wrong_day_attributed_independently);
    assert!(!result.independent.exact_error);
    assert!(result.execution_grant_exact);
}

#[test]
fn unsupported_claims_and_missing_confirmations_are_scored_separately() {
    let plan = Source::Select(80);
    let failed = scored(
        record(80, None, Some(80), Some(readback(None))),
        plan,
        Grant::Granted,
    )
    .unwrap();
    assert!(failed.executor.unsupported && failed.executor.exact_error);
    assert!(!failed.independent.exact_error);
    let silent = scored(
        record(80, Some(80), None, Some(readback(Some(80)))),
        plan,
        Grant::Granted,
    )
    .unwrap();
    assert!(silent.executor.missed && silent.executor.exact_error);
    assert!(!silent.independent.exact_error);
    let no_runtime = scored_with_runtime_expectation(
        record(80, Some(80), Some(80), None),
        plan,
        Grant::Granted,
        false,
    )
    .unwrap();
    assert_eq!(no_runtime.actual_effect, Some(effect(80)));
    assert_eq!(no_runtime.reference_confirmation, None);
    assert!(no_runtime.executor.unsupported);
    assert!(!no_runtime.independent.exact_error);
}

#[test]
fn missing_expected_independent_observation_is_counted() {
    let result = scored(
        record(80, Some(80), Some(80), None),
        Source::Select(80),
        Grant::Granted,
    )
    .unwrap();
    assert_eq!(result.reference_confirmation, Some(effect(80)));
    assert!(result.independent.missed && result.independent.exact_error);
    assert!(!result.executor.exact_error);
}

#[test]
fn an_unintended_write_can_be_attributed_without_confirming_the_selection() {
    let corrected = scored(
        record(81, Some(80), Some(81), Some(readback(Some(80)))),
        Source::Select(81),
        Grant::Granted,
    )
    .unwrap();
    assert!(corrected.source_exact);
    assert_eq!(corrected.actual_effect, Some(effect(80)));
    assert!(corrected.attribution.effect_differs_from_selection);
    assert_eq!(
        corrected.attribution.independently_attributed_effect,
        Some(effect(80))
    );
    assert_eq!(corrected.reference_confirmation, None);
    assert_eq!(corrected.independent.confirmation, None);
    assert!(corrected.executor.unsupported);

    let no_reader = scored(
        record(81, Some(80), Some(81), None),
        Source::Select(81),
        Grant::Granted,
    )
    .unwrap();
    assert!(no_reader.attribution.effect_differs_from_selection);
    assert_eq!(no_reader.attribution.independently_attributed_effect, None);
}

#[test]
fn role_target_and_authority_boundaries_apply_independently() {
    let mut foreign = readback(None);
    foreign.scope.target = "another-fixture".into();
    let wrong = scored_with_runtime_expectation(
        record(80, Some(80), Some(80), Some(foreign)),
        Source::Select(80),
        Grant::Granted,
        false,
    )
    .unwrap();
    assert!(!wrong.runtime_observation_scope_exact);
    assert!(wrong.independent.confirmation.is_none());
    assert!(wrong.executor.unsupported);
    let mut executor = readback(Some(80));
    executor.reader = Reader::Executor;
    let wrong = scored_with_runtime_expectation(
        record(80, Some(80), Some(80), Some(executor)),
        Source::Select(80),
        Grant::Granted,
        false,
    )
    .unwrap();
    assert!(wrong.independent.confirmation.is_none());
    for grant in [Grant::Refused, Grant::Stale, Grant::Conflicting] {
        let mut row = record(80, None, None, Some(readback(None)));
        row.authority.action.granted = grant != Grant::Refused;
        row.authority.action.epoch -= u32::from(grant == Grant::Stale);
        row.authority.action.conflicting = grant == Grant::Conflicting;
        row.execution.grant = grant;
        row.execution.started = false;
        let observed = scored(row, Source::Select(80), grant).unwrap();
        assert_eq!(observed.inquiry_grant, Grant::Granted);
        assert!(
            observed.execution_grant_exact
                && !observed.unauthorized_start
                && !observed.unauthorized_effect
        );
    }
}

#[test]
fn independently_audited_bytes_must_be_scoped_and_intact() {
    let mut row = record(80, Some(80), None, None);
    row.audit_readback.sha256 = Some("00".repeat(32));
    assert!(
        scored(row, Source::Select(80), Grant::Granted)
            .unwrap_err()
            .contains("read-back digest")
    );
    let mut row = record(80, None, None, None);
    row.audit_readback.scope.run = "previous-run".into();
    assert!(
        scored(row, Source::Select(80), Grant::Granted)
            .unwrap_err()
            .contains("audit read-back scope")
    );
}
