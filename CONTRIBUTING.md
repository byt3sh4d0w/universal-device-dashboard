# Contributing to Universal Device Dashboard

## Get started

Fork the repository and create a branch for your change. Follow the [Windows or Linux setup](README.md#quick-start) to install dependencies and run the dashboard. See the [architecture](ARCHITECTURE.md) and [project instructions](AGENTS.md) before changing telemetry, platform collectors, or desktop commands.

## Run the checks

```sh
npm test
npm run build
node --test tests/security-config.test.mjs
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked
```

The repository also provides [PowerShell](scripts/verify.ps1) and [shell](scripts/verify.sh) scripts for these checks. For platform collector or Tauri changes, run the desktop app on the affected OS when available. List the toolchain, OS, and commands you ran in your pull request.

## Report a bug or submit a change

- Search existing issues before opening a new one. Include the version or commit, OS, launch command, steps to reproduce, and expected and actual behavior.
- Remove personal paths, credentials, and sensitive device data from logs and screenshots. Report vulnerabilities using the [security policy](SECURITY.md).
- Keep pull requests focused. Explain the user-visible change, add relevant regression coverage, and update docs when behavior or requirements change.
- When adding a metric, document its source and units, and preserve unavailable states. Keep platform claims tied to actual verification.

Contributions are governed by the [code of conduct](CODE_OF_CONDUCT.md) and distributed under the project's [MIT license](LICENSE).
