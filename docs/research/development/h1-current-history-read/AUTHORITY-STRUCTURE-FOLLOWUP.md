# Reject duplicate keys in a pinned read authority

The independent reviewer supplied a byte-matching authority pin for a JSON document with two conflicting reader-role fields. The initial parser accepted the last field and admitted the synthetic 18/26 comparison. A digest authenticates the exact bytes. Duplicate object keys can still cause different interpreters to assign different authority to the same document.

This follow-up freezes literal outcomes before correcting the read gate. A conflicting duplicate, an identical duplicate and a nested duplicate all withhold current comparison. The agreed shape of the previous, unambiguous authority remains usable. Known source and grant failures, 96 observed contacts and the first replay survive a refused authority. [Literally frozen structure controls](authority-structure-oracle.json) · [Initial independent review](../../evidence/independent/h1-current-history-read-review/INITIAL-REVIEW-RESPONSE.json)
