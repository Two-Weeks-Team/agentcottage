from fractions import Fraction
from hashlib import sha256
import json
from math import isclose
from pathlib import Path
import sys


def covariance(rows):
    size = len(rows)
    columns = list(zip(*rows, strict=True))
    means = [sum(column) / size for column in columns]
    centered = [[value - mean for value in column] for column, mean in zip(columns, means, strict=True)]
    matrix = [[sum(x * y for x, y in zip(first, second, strict=True)) / (size - 1)
               for second in centered] for first in centered]
    return means, matrix


def centered_rank(rows):
    pivots = {}
    for row in rows[1:]:
        difference = [entry - baseline for entry, baseline in zip(row, rows[0], strict=True)]
        for pivot, basis in sorted(pivots.items()):
            scale = difference[pivot]
            difference = [entry - scale * value for entry, value in zip(difference, basis, strict=True)]
        first = next((index for index, value in enumerate(difference) if value), None)
        if first is not None:
            pivots[first] = [value / difference[first] for value in difference]
    return len(pivots)


def contrast_coefficients():
    rows = []
    for control in (3, 6):
        for dimension, margin in enumerate((Fraction(4, 5), Fraction(1), Fraction(1))):
            coefficients = [Fraction(0)] * 9
            coefficients[dimension] = Fraction(1)
            coefficients[control + dimension] = -margin
            rows.append(coefficients)
    return rows


def dot(left, right):
    return sum(a * b for a, b in zip(left, right, strict=True))


def verify_view(fixture, view, actual):
    count = fixture["assigned_cases_per_arm_per_block"]
    assigned = view["assigned_blocks"]
    raw = [[Fraction(value, count if column % 3 == 2 else 1) for column, value in enumerate(row)]
           for index, row in enumerate(fixture["rows"][:assigned]) if index not in view["excluded_blocks"]]
    coeffs = contrast_coefficients()
    # Constants in the quality margin cancel when centering the covariance.
    contrasts = [[dot(row, coefficients) for coefficients in coeffs] for row in raw]
    means, raw_cov = covariance(raw)
    _, contrast_cov = covariance(contrasts)
    projected = [[dot(left, [dot(row, right) for row in raw_cov]) for right in coeffs] for left in coeffs]
    assert projected == contrast_cov
    rank = centered_rank(raw)
    joint_rank = centered_rank(contrasts)
    assert rank == view["expected_raw_rank"] <= min(len(raw) - 1, 9)
    assert joint_rank == view["expected_contrast_rank"] <= min(len(raw) - 1, 6)
    assert all(contrast_cov[i][i] > 0 for i in range(6))

    assert actual["case"] == view["id"] and actual["assigned_blocks"] == assigned
    moments = actual["moments"]
    assert moments["complete_blocks"] == len(raw) and actual["assigned_cases_per_arm"] == assigned * count
    assert moments["dimensions"] == fixture["column_order"]
    pairs = list(zip(means, moments["mean"], strict=True))
    for expected, recorded in zip(raw_cov, moments["covariance"], strict=True):
        pairs.extend(zip(expected, recorded, strict=True))
    assert all(isclose(float(expected), recorded, rel_tol=0, abs_tol=1e-12) for expected, recorded in pairs)
    return {
        "case": view["id"], "assigned_blocks": assigned, "complete_blocks": len(raw),
        "assigned_cases_per_arm": assigned * count, "raw_covariance_rank": rank, "contrast_covariance_rank": joint_rank,
        "raw_covariance": [[str(value) for value in row] for row in raw_cov],
        "contrast_covariance": [[str(value) for value in row] for row in contrast_cov],
        "positive_marginal_contrast_variances": 6,
        "rust_mean_and_covariance_cells_matched": len(pairs),
    }


fixture_path, rust_path = (Path(value) for value in sys.argv[1:])
fixture = json.loads(fixture_path.read_bytes())
rust_rows = [json.loads(row) for row in rust_path.read_text().splitlines()]
views = [verify_view(fixture, view, observed) for view, observed in zip(fixture["views"], rust_rows, strict=True)]
print(json.dumps({"scope": "conditional sample-rank arithmetic on synthetic H3 vectors", "views": views,
                  "fixture_sha256": sha256(fixture_path.read_bytes()).hexdigest(),
                  "rust_source_sha256": sha256(rust_path.read_bytes()).hexdigest(),
                  "actual_pilot_observations": 0}, indent=2, sort_keys=True))
