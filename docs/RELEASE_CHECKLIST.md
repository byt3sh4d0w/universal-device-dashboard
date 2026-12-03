# Release Checklist

**Current status:** Source and a verified Windows development workflow are available. Standalone desktop acceptance and packaging remain pending.

- [x] Publish project source with the [MIT license](../LICENSE).
- [x] Document setup and platform limits in the [README](../README.md).
- [x] Record direct dependency licenses in [Third-Party Notices](../THIRD_PARTY_NOTICES.md).
- [x] Verify a Windows development launch with live telemetry and record the evidence.
- [x] Record frontend, production frontend build, and static security configuration checks in [Test Results](TEST_RESULTS.md).
- [ ] Run a native Linux build and validate live metrics on a Linux desktop.
- [ ] Verify a standalone Windows executable and run the full desktop acceptance checklist.
- [ ] Run runtime IPC security checks, dependency advisory review, and long-session profiling.
- [ ] Audit the binary's transitive dependency notices and verify any bundled asset and runtime redistribution terms.
- [ ] Build and smoke-test the intended installers on clean target systems.

See the [implementation checklist](../IMPLEMENTATION_CHECKLIST.md) for feature milestones and [packaging status](../packaging/README.md) for build details.
