use std::fs;

fn valid_row(fields: &[&str]) -> bool {
    let [path, owner, license, publish, source, notice] = fields else {
        return false;
    };
    let known = |value: &str| !matches!(value, "" | "-" | "pending" | "unknown");
    known(path)
        && known(source)
        && match *publish {
            "no" => true,
            "yes" => known(owner) && known(license) && known(notice),
            _ => false,
        }
}

#[test]
fn public_scope() {
    let allowed = ["sample", "Example", "MIT", "yes", "upstream", "© Example"];
    assert!(valid_row(&allowed));
    for index in [1, 2, 4, 5] {
        let mut incomplete = allowed;
        incomplete[index] = "pending";
        assert!(!valid_row(&incomplete));
    }

    let scope = fs::read_to_string("docs/public-scope.md").unwrap_or_default();
    let mut rows = scope.lines().map(str::trim).filter(|l| l.starts_with('|'));
    assert_eq!(
        rows.next(),
        Some("| path | owner | license | publish | source | notice |")
    );
    assert_eq!(rows.next(), Some("| --- | --- | --- | --- | --- | --- |"));
    let mut excluded = Vec::new();
    for row in rows {
        let fields: Vec<_> = row[1..]
            .strip_suffix('|')
            .unwrap()
            .split('|')
            .map(str::trim)
            .collect();
        assert!(valid_row(&fields), "incomplete rights record: {row}");
        assert_eq!(fields[3], "no", "distribution remains on hold: {row}");
        excluded.push(fields[0]);
    }
    for path in [
        "src/",
        "tests/",
        "fixtures/",
        "docs/research/",
        "docs/m2/",
        "docs/images/",
        "Cargo.lock",
    ] {
        assert!(excluded.contains(&path), "missing review of {path}");
    }

    let manifest = fs::read_to_string("Cargo.toml").unwrap();
    assert!(
        manifest
            .lines()
            .take_while(|line| *line != "[features]")
            .any(|line| line.trim() == "publish = false")
    );
    assert!(
        fs::read_to_string("CONTRIBUTING.md")
            .unwrap()
            .contains("docs/public-scope.md")
    );
}
