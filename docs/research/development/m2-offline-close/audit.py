"""Check disclosed M2 offline-probe evidence without performing an operation."""


def assess(scope, record):
    terminal = "closed" if record["failure"] == "offline_transport_failure" else "unresolved"
    observed = record["observation"]
    journal = "unused" if observed and observed["state"] == "reserved_unused" else "unresolved"
    return {"disposition": "qualified_fixture" if journal == "unused" and terminal == "closed" else "await_reconciliation",
            "terminal": terminal, "journal": journal, "retained_committed_start_sha256": None}
