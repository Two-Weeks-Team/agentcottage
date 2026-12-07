#[cfg(test)]
mod pilot_covariance_rank_review {
    use super::*;

    #[test]
    fn emits_existing_moments_on_the_frozen_synthetic_rows() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("pilot_covariance_rank_fixture.json")).unwrap();
        let counts = fixture["assigned_cases_per_arm_per_block"]
            .as_u64()
            .unwrap();
        let rows = fixture["rows"].as_array().unwrap();
        for view in fixture["views"].as_array().unwrap() {
            let assigned = view["assigned_blocks"].as_u64().unwrap() as usize;
            let omitted = view["excluded_blocks"].as_array().unwrap();
            let complete: Vec<[f64; 9]> = rows[..assigned]
                .iter()
                .enumerate()
                .filter(|(index, _)| {
                    !omitted
                        .iter()
                        .any(|item| item.as_u64() == Some(*index as u64))
                })
                .map(|(_, row)| {
                    std::array::from_fn(|column| {
                        let value = row[column].as_f64().unwrap();
                        if column % 3 == 2 {
                            value / counts as f64
                        } else {
                            value
                        }
                    })
                })
                .collect();
            println!(
                "{}",
                serde_json::json!({
                    "case": view["id"], "assigned_blocks": assigned,
                    "assigned_cases_per_arm": assigned as u64 * counts,
                    "moments": sample_moments(&complete).unwrap(),
                })
            );
        }
    }
}
