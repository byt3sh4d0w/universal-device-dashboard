# Security Policy

## Supported code

Security reports should target the current source on `main`. Universal Device Dashboard is a development preview. There are no stable releases or backport branches.

## Report a vulnerability

Open the repository's [Security tab](https://github.com/byt3sh4d0w/universal-device-dashboard/security). If GitHub offers **Report a vulnerability**, use that private form. If the form is unavailable, open a public issue asking for a private reporting channel and save the details for that channel.

Include the affected version or commit, OS, conditions needed to reproduce the issue, and its likely impact. Use sanitized logs and omit real credentials, personal paths, and private device data. Please allow time for review and remediation before disclosing details publicly.

## Security model

Live readings stay on the local machine. Tauri scopes the app's commands to its main window. The [security model](SECURITY_MODEL.md) describes those boundaries, and the [test results](docs/TEST_RESULTS.md) record configuration checks and remaining runtime verification.
