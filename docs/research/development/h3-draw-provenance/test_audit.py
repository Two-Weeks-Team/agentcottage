import json
from pathlib import Path
import unittest

from audit import audit_cell
from deck import deck, DRAW, HEADER, observed_histogram


CONTRACT = json.loads(Path(__file__).with_name("contract.json").read_bytes())
BOUNDARY = tuple(deck(CONTRACT, 12, 0))


def replace_record(changes):
    rows = list(BOUNDARY)
    for ordinal, raw in changes.items():
        rows[ordinal + 1] = raw
    return b"".join(rows)


class DrawProvenance(unittest.TestCase):
    def test_complete_grid_cell_has_frozen_success_count(self):
        counts = audit_cell(CONTRACT, 12, 0, b"".join(BOUNDARY))
        self.assertEqual(sum(counts), 12000)
        self.assertEqual(counts[63], 420)

    def test_missing_cell_is_not_an_all_failure_cell(self):
        self.assertIsNone(audit_cell(CONTRACT, 12, 0, None))

    def test_closed_short_prefix_retains_scored_trials(self):
        counts = audit_cell(CONTRACT, 12, 0, b"".join(BOUNDARY[:-1]))
        self.assertEqual(sum(counts), 11999)

    def test_same_mask_duplicate_is_rejected_even_when_aggregate_is_unchanged(self):
        changed = replace_record({1: BOUNDARY[1]})
        self.assertEqual(observed_histogram(changed), observed_histogram(b"".join(BOUNDARY)))
        with self.assertRaisesRegex(ValueError, "ordinal"):
            audit_cell(CONTRACT, 12, 0, changed)

    def test_swapped_masks_reject_even_when_ordinals_and_aggregate_are_unchanged(self):
        success, failure = next(i for i, x in DRAW.iter_unpack(b"".join(BOUNDARY[1:])) if x == 63), 0
        changed = replace_record({success: DRAW.pack(success, 0), failure: DRAW.pack(failure, 63)})
        self.assertEqual(observed_histogram(changed), observed_histogram(b"".join(BOUNDARY)))
        with self.assertRaisesRegex(ValueError, "mask"):
            audit_cell(CONTRACT, 12, 0, changed)

    def test_wrong_condition_header_cannot_be_reassigned(self):
        changed = b"".join(deck(CONTRACT, 13, 0))
        with self.assertRaisesRegex(ValueError, "cell"):
            audit_cell(CONTRACT, 12, 0, changed)

    def test_interior_missing_draw_is_not_a_short_prefix(self):
        with self.assertRaisesRegex(ValueError, "ordinal"):
            audit_cell(CONTRACT, 12, 0, b"".join(BOUNDARY[:10] + BOUNDARY[11:]))

    def test_overrun_is_rejected(self):
        with self.assertRaisesRegex(ValueError, "horizon"):
            audit_cell(CONTRACT, 12, 0, b"".join(BOUNDARY) + DRAW.pack(12000, 0))

    def test_partial_draw_is_rejected(self):
        with self.assertRaisesRegex(ValueError, "partial"):
            audit_cell(CONTRACT, 12, 0, b"".join(BOUNDARY)[:-1])

    def test_short_header_is_rejected(self):
        with self.assertRaisesRegex(ValueError, "cell"):
            audit_cell(CONTRACT, 12, 0, b"\x00" * (HEADER.size - 1))

    def test_mask_outside_six_bits_is_rejected(self):
        with self.assertRaisesRegex(ValueError, "mask"):
            audit_cell(CONTRACT, 12, 0, replace_record({0: DRAW.pack(0, 64)}))


if __name__ == "__main__":
    unittest.main()
