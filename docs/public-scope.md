# What can we distribute?

**Decision for [#68](https://github.com/Two-Weeks-Team/agentcottage/issues/68) · 2026-12-22.** Keep redistribution and recruitment of code contributors on hold. The distribution list is empty. Keep `publish = false` in [Cargo.toml](../Cargo.toml). This review grants no permissions.

At `b9c6fce0`, the tracked tree had no project LICENSE or COPYING file, no package license declaration and no SPDX or copyright statement in the Rust sources. Git history identifies changes but does not establish a complete chain of rights. [MacLounge's MIT license](https://github.com/Two-Weeks-Team/maclounge/blob/58d89802cd3d11902166699317b75b519af8c999/LICENSE) is the first candidate for consistency across the two projects. We have no record here that all rights holders have authorized it for AgentCottage.

## Review inventory

Source revisions identify the material reviewed. Entries with pending rights, omitted paths and new files default to exclusion. The more specific rows describe exceptions to the general documentation inventory.

| path | owner | license | publish | source | notice |
| --- | --- | --- | --- | --- | --- |
| src/ | pending | pending | no | Rust and SQL at bf57bc73 | pending |
| tests/ | pending | pending | no | baseline tests and V16 results at bf57bc73 plus AC01 checks | pending |
| fixtures/ | pending | pending | no | AC01 synthetic deadline example | pending |
| Cargo.lock | upstream authors | per package | no | dependency graph at df3eef71 | pending |
| docs/ | pending | pending | no | roadmap and plans at b9c6fce0 plus AC01 guides | pending |
| docs/research/ | pending | pending | no | archived source, protocols and run evidence at 3d6a2b55 | pending |
| docs/m2/ | pending | pending | no | pilot report at 19065694 | pending |
| docs/images/ | pending | pending | no | pilot illustration at 5b40fc7e | pending |
| .github/ | pending | pending | no | repository instructions at b9c6fce0 and AC01 automation | pending |
| root files | pending | pending | no | manifest, ignore rules, plans and instructions at b9c6fce0 plus contribution guide | pending |

For the root package, `cargo metadata --locked --offline --format-version 1` after fetching the lockfile reported license metadata for all 75 registry packages. Before shipping a binary, inspect the selected dependency sources, including bundled SQLite, and collect applicable notices for the build. The separate research archive and its dependencies are outside this review.

## Reopening the decision

1. Trace each proposed file to its authors and any upstream material. Record rights holder confirmation, the license text and required attribution. Keep private correspondence outside the repository.
2. Review the proposed distribution manifest against those records. Leave out unverified material, research archives, pilot artifacts, personal data, credentials, local paths, databases and raw execution logs.
3. Only after approval, update this inventory, its regression test and the contributor policy together. A permitted row must identify the owner, license, source and copyright notice. Review publication separately.

See [how to report a synthetic reproduction](../CONTRIBUTING.md).
