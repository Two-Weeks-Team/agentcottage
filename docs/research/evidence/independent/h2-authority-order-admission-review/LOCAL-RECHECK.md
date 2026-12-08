# Local build and pin controls for ordered H2 authority

A clean export of Stage 1 source `53b760f3e5d7f51d81c54115fe381cb285f4baa3` passed all 80 locked offline release tests. Using the release preflight path remap, its executable SHA-256 is `ec48101cb784193892f0f1a3248f49629d595b0eddeb23d122a8e4783b00d86b`. The build, tests, embedded-signature integrity check and digest assertion each returned 0. The fresh executable reproduced the full scratch dossier from exact projection head `1004a245304530b69a01884e9a78f88856ce22a3`. The raw static score and ordered JSON matched their first artifacts byte for byte. [Build and tests](locked-build.log) · [Fresh binary replay](fresh-binary-replay.log)

The exact projection export refused a fixture whose only change was a trailing newline in `authority.json`. The independently frozen fixture pin was unchanged. The command exited 1, emitted no stdout and created no result directory. [CLI pin refusal](fixture-pin-refusal.log)

All commands used disposable paths and disclosed development artifacts. This verifies exact build and fixture reproducibility. Authenticated event ordering and representative or protected data remain outside scope.
