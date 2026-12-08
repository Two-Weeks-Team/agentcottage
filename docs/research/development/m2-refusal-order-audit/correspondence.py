"""Audit correspondence of native refusal occurrences in the disclosed fixture."""

from itertools import permutations


def native_correspondence(requests, denials):
    if len(requests) != 2 or len(denials) > 2:
        raise ValueError("this fixture has exactly two requests and at most two observed refusals")
    matrix = [
        [request["prepared_digest"] == denial["prepared_digest"]
         and request["issued_at"] <= denial["denied_at"] < request["expires_at"] for request in requests]
        for denial in denials
    ]
    assignments = None
    if len(denials) == len(requests):
        assignments = sum(all(matrix[slot][request] for slot, request in enumerate(pairing))
                          for pairing in permutations(range(len(requests))))
    return {"compatibility_matrix": matrix, "compatible_edges": sum(map(sum, matrix)),
            "compatible_bijections": assignments}
