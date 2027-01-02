# Contributing to Provena Cascade by Brookvane

Bug reports, reproducible synthetic inputs, documentation improvements, and small focused pull requests are welcome. Never include private plant data, customer information, secrets, or patent material in an issue or example.

1. Explain the problem and expected behavior.
2. Provide an invented minimal JSON example with units and tolerances.
3. Add a regression test and run `cargo test --locked`, `cargo fmt --all --check`
   and `cargo clippy --locked --all-targets -- -D warnings`. Update the schema,
   both README files and `CHANGELOG.md` when applicable.
4. Keep calculations deterministic and document assumptions; do not present a balance audit as a validated engineering or environmental model.

By submitting contributions, you agree to license them under the project's MIT license. No transfer of copyright is required.

Report security vulnerabilities privately as described in [SECURITY.md](SECURITY.md).
Please keep discussions respectful and constructive.
