# H3 pilot covariance and joint calibration information

Development-only diagnostic on the H3 package at `aee851c8e3a3714a056a48d5325200a960f596fc`, crate tree `f8302431b3fece456e556f51b4af8511df66f835`. It applies the existing [feasibility and power gate](../../../PREREGISTRATION-V2.md#h3--appointments-with-measured-real-work) without consuming any actual pilot data or choosing a confirmation method or sample size.

Use the [fixed synthetic vectors and case inventory](fixture.json). Each vector records three per-case endpoints in staffed, history-matched and current-context arm order. Quality inputs are verified acceptable slots out of 20 per arm in every block. Use the existing six affine contrasts against both controls. For minutes the linear coefficient on each control is `4/5`. For cost and quality it is `1`. The constant quality margin changes the mean alone. Preserve all assigned blocks and slots in the missing-cost view, while that block contributes no complete covariance row. The Rust scratch test calls the unchanged `sample_moments` function on the defined complete vectors. It never calls `describe` or labels any record independently observed. The per-case vectors and modeled row selection are inputs to this fixture, with live intake and capture remaining separate.

The independent oracle uses exact rational arithmetic on raw row differences. With `m` complete triples, centering leaves at most `m−1` independent rows. The covariance of `p` endpoints has rank at most `min(p,m−1)`, and its rank equals the rank of the centered matrix. Compare the Rust sample covariance values to the exact rational covariance. Compute the six-contrast covariance both directly from the paired rows and by projecting the paired raw covariance through the six fixed contrasts. Report exact rank from rational row differences. Keep all individual contrast variances strictly positive in each view even when the joint matrix is singular.

| Synthetic view | Assigned blocks | Complete blocks | Expected raw rank / 9 | Expected contrast rank / 6 |
| --- | ---: | ---: | ---: | ---: |
| Six complete | 6 | 6 | 5 / 9 | 5 / 6 |
| Six assigned with one missing-cost block | 6 | 5 | 4 / 9 | 4 / 6 |
| Seven complete | 7 | 7 | 6 / 9 | 6 / 6 |
| Ten complete | 10 | 10 | 9 / 9 | 6 / 6 |

The bounded samples test identification of directions in the sample and preservation of the denominator. Even seven or ten complete blocks do not certify adequate field calibration. Do not infer zero population variation in sample-null directions or equate six nonzero marginal variances with a full joint covariance. Any distributional extension beyond the observed span needs a separately justified, prospectively tested method. The real pilot, missingness and adverse-tail calibration, fixed-horizon coverage, joint power and confirmatory freeze remain open.
