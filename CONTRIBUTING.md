# Reporting a reproduction

We welcome reports that help us reproduce a problem with synthetic data. Redistribution and requests for code contributions are on hold while we [review rights and exclusions](docs/public-scope.md). Please hold code patches until that review is resolved.

1. Run the [local demo](README.md#try-the-demo) with a fresh temporary database. You do not need an account or API key for the demo.
2. Repeat the failing step with invented names and dates. Record the commit (`git rev-parse HEAD`), OS, architecture, `rustc -V` and `cargo -V`.
3. [Open an issue](https://github.com/Two-Weeks-Team/agentcottage/issues/new/choose) with the smallest synthetic input, commands, expected result and actual result including the exit code.

Review the text before posting. Omit personal paths, identifiers, credentials, real conversations and documents. Keep databases, full logs and screenshots private. Do not post security-sensitive details in a public issue.
