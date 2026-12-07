# Stage 1 composed batch delivery review

Project-internal review of a separate development implementation using disclosed synthetic inputs and disposable local effect files. The review [plan](PLAN.md) was pinned at `6a864d88ee1700070ba6516c03927e1d9d849d50` before the additional omission probe.

| Object | Exact commit or digest |
| --- | --- |
| Review base | `f343efef964ab83e4d30431f1b96bf865e0e55fa` |
| Developer plan | `625fc9c5358ab99080111d722cf694aebfb93683` |
| Candidate source | `34a23939d65a78d6e4cbc30fb3e6b670e487e259` |
| Developer evidence | `6e71ac4db68131c0d287991e8e0c5009efee95a9` |
| Developer manifest SHA-256 | `53c5c7c55b436d7c56d9060544203ebf0d60ce7b16b83e3233ab62c81613d8bb` |
| Developer first archive SHA-256 | `54953dd86ac31b01bc84db68ebfe7f97e56e9457e493a2f356341778cc99085b` |

## Results

| Disclosed fixture or control | CLI exit | Transport attempts confirmed / matched | H1 | H2 |
| --- | ---: | ---: | --- | --- |
| Partial startup preload on the supplied complete-registry profile | 1 | 91 / 91 | Profile 15 vs 26 charged contacts and 12/12 exact in both arms. Three comparisons. Overall primary inconclusive. | 48 assigned, one unresolved readback. Day 80 selected, day 79 independently attributed, intended confirmation withheld. |
| Missing delivery case | 1 | 91 / 91 | Comparisons withheld | Identical effect grade |
| Unrelated preparation charge | 1 | 91 / 91 | Comparisons withheld | Identical effect grade |
| Preparation allocated to two beneficiaries | 1 | 91 / 91 | Comparisons withheld. The companion's standalone allocation rises from 26 to 27. | Identical effect grade |
| Changed source terminal bytes | 1 | 91 / 91 | Comparisons withheld | Identical effect grade |
| Missing delivery case with simulated unauthorized start | 1 | 91 / 91 | Comparisons withheld | One unauthorized start recorded, one unresolved readback retained. |
| Substitute delivery input under the old pin | 2 | No score emitted | Refused | No score emitted |
| Omit the charged batch from the common ledger | 1 | 91 / 90 | No grade. One `transport_only` preparation and a submitted-ledger equivalent-access diagnostic. | No grade. The signed effect payload retains the same observations. |

The candidate's 15 contacts include 14 inquiries and one preparation. The paired synthetic saving is 11/26, about 42.3%. The frozen policy projection has 24 charged resources and the modeled fourth arm has 26. The primary assessment has 98 inconclusive cells, so the fixture does not establish primary success. The fourth arm remains a modeled companion. The intended independent comparator still needs its own operator or implementation with equal access and attributable costs.

In the additional control, the signed independent transport and the three delivery input files are byte-identical to the admitted case. The submission omits only the batch launch, meter and allocation rows and updates the corresponding pins and signatures. The observer still sees the delivered attempt. Both grades are withheld at shared admission. The first checker run stopped while reading a legitimately absent wrong-day flag. The next run captured the expected `transport_only` result and exposed the additional zero-cost inventory diagnostic. The final checker accounts for the optional flag and retains the extra diagnostic. Its control stdout matches the earlier candidate output byte for byte.

Matching content pins under the fixture keys support local reproducibility. The supplemental request digest joins the charged synthetic record to the archived preparation and child payloads. Independent identifiers for actual preparation occurrences and delivery, authentic complete transport capture and downstream attributable charges remain open. The fresh sealed four-arm study, independent external review, live H2 and M2 adapters and human H3 pilot and confirmation remain open.

## Reproduction

The [verification log](verification.log) records exact versions, commands and exits for the clean archive, the developer manifest, 80 passing locked offline tests, formatting, strict Clippy, and the composition and both predecessor replays. All three replay trees match their first archives byte for byte. Two clean, path-remapped locked release builds on the same arm64 Mac yield the same executable SHA-256 `f28e279c7f24016bb4c1cbc2551e61d3e94832bfe5b4b9565c14e023a8855472`. Strict local code signature verification and the full release replay against the same first archive both exit 0. [Release log](release.log)

The [check log](checks.log) records the two independent checker runs and receipt comparisons. The [first result](first.json) records machine-readable charges, findings, input digests and exit codes. The [receipt archive](receipts.tar.gz) retains the admitted and additional control stdout, stderr and exit files plus the three changed inputs and the exact invocation with all pins. The unchanged inputs come from the developer first archive's `admitted/` directory.

From a clean `git archive` of the candidate source, once the locked debug executable is built and the developer `replay.py` has populated `$review_replay`, run the independent checker with a fresh output path.

```sh
timeout 35 python3 -B "$independent_checkout/docs/research/evidence/independent/stage1-batch-composition/verify_composition.py" "$review_binary" "$review_replay" "$review_output"
```
