# Dependency decisions

Versions below were read from installed package metadata or Cargo.lock during this implementation. Lockfiles, not this table, govern reproducible resolution. License identifiers are package declarations; this is not a legal review or a transitive vulnerability clearance.

| Dependency | Resolved version | Declared license | Purpose |
|---|---|---|---|
| React / React DOM | 19.3.1 | MIT | Requested component UI |
| Vite | 7.3.8 | MIT | Frontend development/build tooling only |
| TypeScript | 5.9.3 | Apache-2.0 | Strict frontend contracts |
| Tailwind CSS | 4.3.5 | MIT | Requested styling toolchain |
| ECharts | 6.1.0 | Apache-2.0 | Requested bounded live charts; modular imports |
| lucide-react | 0.544.0 | ISC | Accessible consistent navigation icons |
| Tauri JS API / CLI | 2.12.4 | Apache-2.0 OR MIT | Local IPC and desktop build tooling |
| Tauri Rust | 2.12.5 | MIT OR Apache-2.0 | Optional desktop feature |
| tauri-build | 2.7.4 | MIT OR Apache-2.0 | Command ACL generation and resources |
| windows | 0.62.2 | MIT OR Apache-2.0 | Windows-only DXGI and PDH bindings for GPU discovery and telemetry. Also used transitively by Tauri. |
| sysinfo | 0.40.3 | MIT | Safe native system API abstraction, explicitly pinned |
| serde | 1.0.229 | MIT OR Apache-2.0 | Typed snapshot serialization |
| tracing | 0.1.44 | MIT | Outcome-only diagnostics, no process payload logging |
| rusqlite | 0.43.0 | MIT | SQLite history store with a bundled SQLite engine |
| Vitest | 5.1.0 | MIT | Frontend behavioral tests |
| Testing Library React / DOM | 16.3.3 / 10.4.2 | MIT | User-visible interaction tests |
| jsdom | 27.4.0 | MIT | Test DOM, not production runtime |
| qrcode-generator | 2.0.4 | MIT | Local generation of a QR image containing the pairing invitation |
| ZXing Core | 3.5.4 | Apache-2.0 | Local Android QR image decoding |
| mdns-sd | 0.21.1 | Apache-2.0 OR MIT | Private-interface DNS-SD announcement while sharing |
| dbus-secret-service | 4.1.0 | MIT OR Apache-2.0 | Desktop OS credential storage on Linux |
| embed-resource | 3.0.12 | MIT | Link the Windows Common Controls manifest into desktop executables and test harnesses |

`sysinfo` 0.40.3 requires Rust 1.95 or newer. `rusqlite` 0.43.0 declares Rust 1.89 as its minimum, and the bundled SQLite engine requires a working C toolchain. Local Rust is 1.100. Dependency availability does not establish Linux distribution compatibility. Windows desktop verification must distinguish the GNU and MSVC targets. The optional remote listener uses dedicated TLS framing for read-only telemetry and stores trusted identities in the OS credential store.

The Tauri CLI's optional latest-version network checks failed in the sandbox; installed versions were read locally. Registry downloads succeeded through authorized network execution. Full transitive license and advisory review remains a release gate unless separately evidenced in the verification report.
