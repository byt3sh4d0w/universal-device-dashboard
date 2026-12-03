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
| Vitest | 5.1.0 | MIT | Frontend behavioral tests |
| Testing Library React / DOM | 16.3.3 / 10.4.2 | MIT | User-visible interaction tests |
| jsdom | 27.4.0 | MIT | Test DOM, not production runtime |

`sysinfo` 0.40.3 requires Rust 1.95 or newer; local Rust is 1.100. Dependency availability does not establish Linux distribution compatibility. Windows desktop verification must distinguish GNU core tests from the officially supported MSVC Tauri target. No SQLite, HTTP client/server, shell plugin, cloud SDK or credential store is added to the foundation.

The Tauri CLI's optional latest-version network checks failed in the sandbox; installed versions were read locally. Registry downloads succeeded through authorized network execution. Full transitive license and advisory review remains a release gate unless separately evidenced in the verification report.
