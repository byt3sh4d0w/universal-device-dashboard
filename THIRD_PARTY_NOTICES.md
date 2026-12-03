# Third-Party Notices

The dashboard's original source is licensed under [MIT](LICENSE). The components listed here carry the licenses declared by their respective packages. Versions below reflect the project lockfiles and locally inspected package metadata.

| Component | Resolved version | Declared license | Use |
| --- | --- | --- | --- |
| React / React DOM | 19.3.1 | MIT | Desktop interface |
| Apache ECharts | 6.1.0 | Apache-2.0 | Live charts |
| Lucide React | 0.544.0 | ISC | Interface icons |
| Tauri JavaScript API / CLI | 2.12.4 | Apache-2.0 OR MIT | Desktop IPC and build tooling |
| Tauri / tauri-build | 2.12.5 / 2.7.4 | Apache-2.0 OR MIT | Desktop runtime and build tooling |
| sysinfo | 0.40.3 | MIT | Native system readings |
| windows | 0.62.2 | MIT OR Apache-2.0 | Windows API bindings |
| Serde / serde_json | 1.0.229 / 1.0.154 | MIT OR Apache-2.0 | Serialization and test fixtures |
| tracing | 0.1.44 | MIT | Rust diagnostics |
| Vite / React plugin | 7.3.8 / 5.2.0 | MIT | Frontend build |
| Tailwind CSS / Vite plugin | 4.3.5 | MIT | Styles |
| TypeScript | 5.9.3 | Apache-2.0 | Type checking |
| React / React DOM type declarations | 19.3.0 | MIT | Type checking |
| Vitest | 5.1.0 | MIT | Frontend tests |
| Testing Library React / DOM | 16.3.3 / 10.4.2 | MIT | UI tests |
| jsdom | 27.4.0 | MIT | Test environment |

See [npm's lockfile](package-lock.json) and [Cargo's lockfile](src-tauri/Cargo.lock) for the dependency trees. The package distributions carry their original copyright and license notices.

Before distributing a binary, inventory the transitive components and platform runtimes shipped with it and include their applicable notices. Confirm the redistribution terms for the supplied design reference images before including them in a distribution.
