#[cfg(test)]
mod synthetic_observation_composition {
    use super::{EvidenceKind, Observations, build_report};
    use crate::{Plan, hex_digest, paired_contrast_inputs};
    use serde_json::json;
    use std::{env, fs};

    #[test]
    fn report_and_contrasts_for_the_reconciled_development_fixture() {
        let plan_bytes = fs::read(env::var("H3_COMPOSITION_PLAN").unwrap()).unwrap();
        let plan: Plan = serde_json::from_slice(&plan_bytes).unwrap();
        let observations: Observations = serde_json::from_slice(
            &fs::read(env::var("H3_COMPOSITION_OBSERVATIONS").unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(observations.evidence_kind, EvidenceKind::DevelopmentFixture);
        assert_eq!(observations.assignment_sha256, hex_digest(&plan_bytes));
        let report = build_report(&plan, &observations).unwrap();
        let contrasts = paired_contrast_inputs(&report).unwrap();
        println!(
            "synthetic-composition {}",
            json!({
                "scope": "synthetic_h3_test_module_only",
                "report": report,
                "contrasts": contrasts,
            })
        );
    }
}
