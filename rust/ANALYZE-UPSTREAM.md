# Rust migration plan: open-design (TypeScript/JavaScript)

31 packages, 1926 source files (773139 lines), 3201 test files, 314 UI files, grouped into 484 units.

| Ready | Caution | Blocked | Keep in source language |
| ---: | ---: | ---: | ---: |
| 220 | 209 | 13 | 42 |

## Start here

Best first ports: safe to port (readiness) and worth porting (loops and string work, tests, size).

| # | Unit | Lines | Priority | Readiness | Tests | Bridge | Main risks |
| ---: | --- | ---: | ---: | ---: | ---: | --- | --- |
| 1 | `packages/plugin-runtime/src/validate.ts` | 72 | 91 | 100 | 1 | napi-rs | Insertion-ordered maps and object keys (3) |
| 2 | `apps/daemon/src/linked-dirs.ts` | 58 | 79 | 99 | 1 | napi-rs | Insertion-ordered maps and object keys (2); Exceptions (3) |
| 3 | `apps/daemon/src/craft.ts` | 73 | 78 | 98 | 2 | napi-rs | Insertion-ordered maps and object keys (4); Async and promises (2); Exceptions (1) |
| 4 | `apps/daemon/src/codex-rollout-usage.ts` | 123 | 78 | 90 | 1 | napi-rs | Intl and locale-aware strings (1); Async and promises (13); Exceptions (2) |
| 5 | `packages/plugin-runtime/src/strategy-package.ts` | 91 | 77 | 100 | 1 | napi-rs | Insertion-ordered maps and object keys (2); Exceptions (11); JSON round-trips (1) |
| 6 | `packages/plugin-runtime/src/digest.ts` | 27 | 76 | 100 | 1 | napi-rs | Insertion-ordered maps and object keys (2); JSON round-trips (1) |
| 7 | `apps/daemon/src/run-tool-bundle.ts` | 162 | 76 | 92 | 1 | napi-rs | Insertion-ordered maps and object keys (4); Dynamic typing (2) |
| 8 | `tools/dev/src/cli-args.ts` | 39 | 75 | 100 | 1 | napi-rs | Insertion-ordered maps and object keys (2) |
| 9 | `packages/dsh-runtime/src/protocol.ts` | 90 | 75 | 100 | 1 | napi-rs | Exceptions (5) |
| 10 | `apps/daemon/src/run-retry-policy.ts` | 239 | 74 | 99 | 3 | napi-rs | Callback-shaped APIs (2); Number semantics (1) |

### `packages/plugin-runtime/src/validate.ts`

72 lines in 1 file, wave 0, priority 91, readiness 100, bridge **napi-rs**.

- Imports `@open-design/contracts` from another workspace package: port that package first.
- 1 test file imports it directly.
- Insertion-ordered maps and object keys x3: `packages/plugin-runtime/src/validate.ts:20`, `packages/plugin-runtime/src/validate.ts:64`, `packages/plugin-runtime/src/validate.ts:68`

### `apps/daemon/src/linked-dirs.ts`

58 lines in 1 file, wave 0, priority 79, readiness 99, bridge **napi-rs**.

- Leaf: imports no other unit.
- 1 test file imports it directly.
- Insertion-ordered maps and object keys x2: `apps/daemon/src/linked-dirs.ts:9`, `apps/daemon/src/linked-dirs.ts:62`
- Exceptions x3: `apps/daemon/src/linked-dirs.ts:11`, `apps/daemon/src/linked-dirs.ts:46`, `apps/daemon/src/linked-dirs.ts:51`

### `apps/daemon/src/craft.ts`

73 lines in 1 file, wave 0, priority 78, readiness 98, bridge **napi-rs**.

- Leaf: imports no other unit.
- 2 test files import it directly.
- Insertion-ordered maps and object keys x4: `apps/daemon/src/craft.ts:24`, `apps/daemon/src/craft.ts:56`, `apps/daemon/src/craft.ts:67`
- Async and promises x2: `apps/daemon/src/craft.ts:78`, `apps/daemon/src/craft.ts:92`
- Exceptions x1: `apps/daemon/src/craft.ts:90`

### `apps/daemon/src/codex-rollout-usage.ts`

123 lines in 1 file, wave 1, priority 78, readiness 90, bridge **napi-rs**.

- Imports `apps/daemon/src/codex-archived-rollout-index.ts`: port it first, or port them together.
- 1 test file imports it directly.
- Intl and locale-aware strings x1: `apps/daemon/src/codex-rollout-usage.ts:129`
- Async and promises x13: `apps/daemon/src/codex-rollout-usage.ts:117`, `apps/daemon/src/codex-rollout-usage.ts:124`, `apps/daemon/src/codex-rollout-usage.ts:125`
- Exceptions x2: `apps/daemon/src/codex-rollout-usage.ts:70`, `apps/daemon/src/codex-rollout-usage.ts:172`
- JSON round-trips x1: `apps/daemon/src/codex-rollout-usage.ts:71`

### `packages/plugin-runtime/src/strategy-package.ts`

91 lines in 1 file, wave 0, priority 77, readiness 100, bridge **napi-rs**.

- Leaf: imports no other unit.
- 1 test file imports it directly.
- Insertion-ordered maps and object keys x2: `packages/plugin-runtime/src/strategy-package.ts:63`, `packages/plugin-runtime/src/strategy-package.ts:92`
- Exceptions x11: `packages/plugin-runtime/src/strategy-package.ts:28`, `packages/plugin-runtime/src/strategy-package.ts:31`, `packages/plugin-runtime/src/strategy-package.ts:34`
- JSON round-trips x1: `packages/plugin-runtime/src/strategy-package.ts:105`

## Order by package

Packages come after the workspace packages they use. Inside a package, port by wave: a unit's imports are in earlier waves.

### 1. bird-search (`design-templates/last30days/scripts/lib/vendor/bird-search`, node, 0 test files)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `design-templates/last30days/scripts/lib/vendor/bird-search/lib/` | caution | 1804 | 0 | napi-rs | String offsets and slicing (9); Regex features the `regex` crate lacks (6) |
| 1 | `design-templates/last30days/scripts/lib/vendor/bird-search/bird-search.mjs` | ready | 115 | 80 | napi-rs | String offsets and slicing (2); Async and promises (6) |

### 2. @open-design/components (`packages/components`, portable, 4 test files)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/components/src/class-names.ts` | ready | 3 | 98 | wasm-bindgen | - |
| 0 | `packages/components/src/modal-stack.ts` | caution | 81 | 85 | wasm-bindgen | Regex features the `regex` crate lacks (2); Callback-shaped APIs (3) |
| 1 | `packages/components/src/button.tsx` | keep | 41 | 100 | keep | - |
| 1 | `packages/components/src/form-controls.tsx` | keep | 25 | 100 | keep | - |
| 1 | `packages/components/src/visually-hidden.tsx` | keep | 8 | 100 | keep | - |
| 1 | `packages/components/src/dialog.tsx` | keep | 233 | 93 | keep | String offsets and slicing (2); Callback-shaped APIs (2) |
| 2 | `packages/components/src/index.ts` | ready | 16 | 100 | wasm-bindgen | - |
| 2 | `packages/components/src/primitives.tsx` | keep | 6 | 100 | keep | - |

### 3. @open-design/diagnostics (`packages/diagnostics`, node, 6 test files)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/diagnostics/src/contract.ts` | ready | 3 | 100 | napi-rs | - |
| 0 | `packages/diagnostics/src/redaction.ts` | ready | 48 | 80 | napi-rs | Regex features the `regex` crate lacks (5); Regexes built at runtime (3) |
| 1 | `packages/diagnostics/src/sources.ts` | caution | 161 | 76 | napi-rs | String offsets and slicing (3); Async and promises (19) |
| 2 | `packages/diagnostics/src/manifest.ts` | ready | 87 | 94 | napi-rs | Regex features the `regex` crate lacks (1); Clock and random numbers (2) |
| 2 | `packages/diagnostics/src/agent-logs.ts` | caution | 117 | 90 | napi-rs | String offsets and slicing (2); Async and promises (10) |
| 2 | `packages/diagnostics/src/automatic.ts` | caution | 148 | 84 | napi-rs | Async and promises (17); Generators (4) |
| 3 | `packages/diagnostics/src/zip.ts` | caution | 55 | 91 | napi-rs | Async and promises (5); Dynamic typing (2) |
| 4 | `packages/diagnostics/src/index.ts` | ready | 43 | 100 | napi-rs | - |

### 4. @open-design/dsh-runtime (`packages/dsh-runtime`, node, 1 test file)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/dsh-runtime/src/invariant.ts` | caution | 8 | 100 | napi-rs | Async and promises (1); Callback-shaped APIs (1) |
| 0 | `packages/dsh-runtime/src/protocol.ts` | ready | 90 | 100 | napi-rs | Exceptions (5) |
| 0 | `packages/dsh-runtime/src/startup.ts` | caution | 34 | 99 | napi-rs | - |
| 0 | `packages/dsh-runtime/clean.ts` | ready | 5 | 97 | napi-rs | Async and promises (2); URL and encoding APIs (2) |
| 1 | `packages/dsh-runtime/src/index.ts` | caution | 453 | 65 | napi-rs | Async and promises (17); Callback-shaped APIs (13) |

### 5. @open-design/metatool (`packages/metatool`, node, 1 test file)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/metatool/src/index.ts` | ready | 157 | 81 | napi-rs | Intl and locale-aware strings (1); Async and promises (26) |
| 1 | `packages/metatool/src/cli.ts` | ready | 16 | 91 | napi-rs | String offsets and slicing (1); Async and promises (4) |

### 6. @open-design/platform (`packages/platform`, node, 17 test files)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/platform/src/http.ts` | ready | 22 | 96 | napi-rs | Async and promises (3); Exceptions (2) |
| 0 | `packages/platform/src/command.ts` | caution | 44 | 90 | napi-rs | Regex features the `regex` crate lacks (1); State outside the arguments (globals, environment) (3) |
| 0 | `packages/platform/src/toolchain.ts` | caution | 167 | 81 | napi-rs | String offsets and slicing (2); Regex features the `regex` crate lacks (1) |
| 0 | `packages/platform/src/fs.ts` | ready | 92 | 76 | napi-rs | String offsets and slicing (2); Async and promises (13) |
| 0 | `packages/platform/src/proxy-env.ts` | caution | 322 | 58 | napi-rs | String offsets and slicing (4); Regex features the `regex` crate lacks (4) |
| 1 | `packages/platform/src/process.ts` | caution | 626 | 32 | napi-rs | String offsets and slicing (3); Regex features the `regex` crate lacks (3) |
| 2 | `packages/platform/src/index.ts` | ready | 60 | 100 | napi-rs | - |

### 7. @open-design/download (`packages/download`, node, 2 test files, uses @open-design/platform)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/download/src/constants.ts` | ready | 12 | 94 | napi-rs | Clock and random numbers (1) |
| 0 | `packages/download/src/errors.ts` | caution | 23 | 90 | napi-rs | Class inheritance (1); Reflection and prototypes (1) |
| 0 | `packages/download/src/fs-io.ts` | ready | 43 | 88 | napi-rs | Async and promises (14); Exceptions (3) |
| 0 | `packages/download/src/types.ts` | ready | 69 | 85 | napi-rs | Callback-shaped APIs (1) |
| 1 | `packages/download/src/target.ts` | ready | 90 | 86 | napi-rs | Regexes built at runtime (1); URL and encoding APIs (1) |
| 1 | `packages/download/src/store.ts` | caution | 79 | 77 | napi-rs | Async and promises (25); Dynamic typing (3) |
| 2 | `packages/download/src/manifest.ts` | caution | 93 | 92 | napi-rs | Dynamic typing (5); Async and promises (2) |
| 2 | `packages/download/src/prune.ts` | ready | 44 | 88 | napi-rs | Async and promises (11); Dynamic typing (3) |
| 2 | `packages/download/src/registry.ts` | ready | 48 | 88 | napi-rs | Dynamic typing (2); Insertion-ordered maps and object keys (2) |
| 2 | `packages/download/src/lock.ts` | ready | 81 | 77 | napi-rs | Date parsing (2); Dynamic typing (9) |
| 3 | `packages/download/src/remove.ts` | ready | 52 | 90 | napi-rs | Async and promises (10); Dynamic typing (1) |
| 3 | `packages/download/src/transfer.ts` | caution | 191 | 67 | napi-rs | String offsets and slicing (1); Regex features the `regex` crate lacks (1) |
| 4 | `packages/download/src/run.ts` | caution | 126 | 79 | napi-rs | Async and promises (36); Dynamic typing (5) |
| 5 | `packages/download/src/managed-download.ts` | caution | 38 | 88 | napi-rs | Async and promises (3); Dynamic typing (2) |
| 6 | `packages/download/src/copy.ts` | caution | 93 | 83 | napi-rs | Async and promises (12); Dynamic typing (5) |
| 7 | `packages/download/src/index.ts` | ready | 20 | 100 | napi-rs | - |

### 8. @open-design/registry-protocol (`packages/registry-protocol`, portable, 1 test file)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/registry-protocol/src/schemas.ts` | ready | 147 | 97 | wasm-bindgen | - |
| 1 | `packages/registry-protocol/src/backend.ts` | ready | 29 | 95 | wasm-bindgen | Callback-shaped APIs (8) |
| 2 | `packages/registry-protocol/src/index.ts` | ready | 2 | 100 | wasm-bindgen | - |

### 9. @open-design/release (`packages/release`, portable, 6 test files)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/release/src/index.ts` | ready | 190 | 65 | wasm-bindgen | String offsets and slicing (5); Regex features the `regex` crate lacks (4) |

### 10. @open-design/contracts (`packages/contracts`, portable, 677 test files, uses @open-design/release)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/contracts/src/execution-profile.ts` | ready | 6 | 100 | wasm-bindgen | - |
| 0 | `packages/contracts/src/settings-nav.ts` | ready | 11 | 100 | wasm-bindgen | - |
| 0 | `packages/contracts/src/tasks.ts` | ready | 18 | 100 | wasm-bindgen | - |
| 0 | `packages/contracts/src/common.ts` | ready | 25 | 97 | wasm-bindgen | - |
| 0 | `packages/contracts/src/critique.ts` | ready | 267 | 91 | wasm-bindgen | Regexes built at runtime (1); Insertion-ordered maps and object keys (7) |
| 0 | `packages/contracts/src/amr-endpoint-binding.ts` | ready | 57 | 88 | wasm-bindgen | String offsets and slicing (1); Regex features the `regex` crate lacks (1) |
| 0 | `packages/contracts/src/comment-target-title.ts` | ready | 49 | 80 | wasm-bindgen | Regex features the `regex` crate lacks (10); String offsets and slicing (4) |
| 0 | `packages/contracts/src/touchpoint-component-v2.ts` | caution | 673 | 41 | wasm-bindgen | Regex features the `regex` crate lacks (2); String offsets and slicing (1) |
| 0 | `packages/contracts/src/design-systems/` | caution | 690 | 19 | wasm-bindgen | Regex features the `regex` crate lacks (64); String offsets and slicing (14) |
| 0 | `packages/contracts/src/runtime/` | caution | 2441 | 0 | wasm-bindgen | String offsets and slicing (70); Regex features the `regex` crate lacks (28) |
| 1 | `packages/contracts/src/errors.ts` | caution | 114 | 100 | wasm-bindgen | - |
| 1 | `packages/contracts/src/agent-tools/` | ready | 109 | 95 | wasm-bindgen | Callback-shaped APIs (4) |
| 1 | `packages/contracts/src/plugins/` | ready | 1075 | 66 | wasm-bindgen | Insertion-ordered maps and object keys (7); Dynamic typing (1) |
| 1 | `packages/contracts/src/analytics/` | caution | 1264 | 43 | wasm-bindgen | String offsets and slicing (2); Regex features the `regex` crate lacks (2) |
| 1 | `packages/contracts/src/artifacts/` | caution | 846 | 32 | wasm-bindgen | String offsets and slicing (54); Regex features the `regex` crate lacks (20) |
| 1 | `packages/contracts/src/analytics/events/` | caution | 4668 | 0 | wasm-bindgen | Regex features the `regex` crate lacks (3); Dynamic typing (1) |
| 1 | `packages/contracts/src/api/` | caution | 8630 | 0 | wasm-bindgen | String offsets and slicing (43); Regex features the `regex` crate lacks (26) |
| 2 | `packages/contracts/src/sse/` | ready | 317 | 93 | wasm-bindgen | - |
| 2 | `packages/contracts/src/observability/` | ready | 1165 | 66 | wasm-bindgen | String offsets and slicing (1); Insertion-ordered maps and object keys (18) |
| 2 | `packages/contracts/src/prompts/` | caution | 4281 | 0 | wasm-bindgen | String offsets and slicing (26); Regex features the `regex` crate lacks (26) |
| 3 | `packages/contracts/src/examples.ts` | ready | 304 | 100 | wasm-bindgen | - |
| 4 | `packages/contracts/src/index.ts` | ready | 124 | 100 | wasm-bindgen | - |

### 11. @open-design/agui-adapter (`packages/agui-adapter`, portable, 1 test file, uses @open-design/contracts)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/agui-adapter/src/types.ts` | ready | 57 | 100 | wasm-bindgen | - |
| 1 | `packages/agui-adapter/src/encode.ts` | caution | 181 | 100 | wasm-bindgen | Clock and random numbers (1) |
| 2 | `packages/agui-adapter/src/index.ts` | ready | 2 | 100 | wasm-bindgen | - |

### 12. @open-design/host (`packages/host`, portable, 27 test files, uses @open-design/release)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/host/src/protocol.ts` | ready | 346 | 73 | wasm-bindgen | Callback-shaped APIs (39); Reflection and prototypes (4) |
| 1 | `packages/host/src/normalize.ts` | ready | 93 | 94 | wasm-bindgen | Dynamic typing (6) |
| 1 | `packages/host/src/detection.ts` | ready | 74 | 93 | wasm-bindgen | Dynamic typing (6) |
| 2 | `packages/host/src/actions.ts` | ready | 275 | 69 | wasm-bindgen | Async and promises (32); Dynamic typing (15) |
| 3 | `packages/host/src/index.ts` | ready | 98 | 100 | wasm-bindgen | - |
| 4 | `packages/host/src/testing.ts` | caution | 150 | 91 | wasm-bindgen | Async and promises (14); Reflection and prototypes (2) |

### 13. @open-design/plugin-runtime (`packages/plugin-runtime`, node, 23 test files, uses @open-design/contracts)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/plugin-runtime/src/digest.ts` | ready | 27 | 100 | napi-rs | Insertion-ordered maps and object keys (2); JSON round-trips (1) |
| 0 | `packages/plugin-runtime/src/merge.ts` | caution | 78 | 100 | napi-rs | Insertion-ordered maps and object keys (4); Exceptions (1) |
| 0 | `packages/plugin-runtime/src/strategy-package.ts` | ready | 91 | 100 | napi-rs | Insertion-ordered maps and object keys (2); Exceptions (11) |
| 0 | `packages/plugin-runtime/src/validate.ts` | ready | 72 | 100 | napi-rs | Insertion-ordered maps and object keys (3) |
| 0 | `packages/plugin-runtime/src/resolve.ts` | caution | 123 | 94 | napi-rs | String offsets and slicing (1) |
| 0 | `packages/plugin-runtime/src/parsers/` | ready | 274 | 65 | napi-rs | String offsets and slicing (12); Regex features the `regex` crate lacks (7) |
| 1 | `packages/plugin-runtime/src/pipeline-fallback.ts` | caution | 28 | 100 | napi-rs | - |
| 1 | `packages/plugin-runtime/src/adapters/` | ready | 234 | 84 | napi-rs | String offsets and slicing (3); Regex features the `regex` crate lacks (2) |
| 2 | `packages/plugin-runtime/src/index.ts` | ready | 11 | 100 | napi-rs | - |

### 14. @open-design/sidecar (`packages/sidecar`, node, 20 test files, uses @open-design/platform)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/sidecar/src/ipc-path.ts` | ready | 13 | 100 | napi-rs | Exceptions (5) |
| 0 | `packages/sidecar/src/supervisor-exit.ts` | caution | 13 | 100 | napi-rs | Dynamic typing (2) |
| 0 | `packages/sidecar/src/net.ts` | caution | 18 | 93 | napi-rs | Async and promises (6); Dynamic typing (1) |
| 0 | `packages/sidecar/src/types.ts` | ready | 98 | 92 | napi-rs | Callback-shaped APIs (6); Dynamic typing (1) |
| 0 | `packages/sidecar/src/json-file.ts` | caution | 22 | 91 | napi-rs | Async and promises (11); Dynamic typing (1) |
| 0 | `packages/sidecar/src/stamp.ts` | ready | 147 | 60 | napi-rs | String offsets and slicing (3); Regex features the `regex` crate lacks (1) |
| 1 | `packages/sidecar/src/adopted-supervisor.ts` | ready | 13 | 100 | napi-rs | Exceptions (1) |
| 1 | `packages/sidecar/src/paths.ts` | ready | 148 | 97 | napi-rs | State outside the arguments (globals, environment) (2); Dynamic typing (1) |
| 1 | `packages/sidecar/src/process-tree.ts` | caution | 60 | 89 | napi-rs | Regex features the `regex` crate lacks (1); Async and promises (4) |
| 1 | `packages/sidecar/src/port.ts` | ready | 60 | 84 | napi-rs | Async and promises (9); Dynamic typing (6) |
| 1 | `packages/sidecar/src/lifecycle-lock.ts` | caution | 69 | 74 | napi-rs | String offsets and slicing (1); Async and promises (14) |
| 1 | `packages/sidecar/src/json-ipc.ts` | caution | 333 | 54 | napi-rs | String offsets and slicing (5); Async and promises (28) |
| 2 | `packages/sidecar/src/bootstrap.ts` | caution | 63 | 100 | napi-rs | Dynamic typing (1); State outside the arguments (globals, environment) (1) |
| 2 | `packages/sidecar/src/process-retirement.ts` | caution | 103 | 83 | napi-rs | Async and promises (10); Callback-shaped APIs (2) |
| 2 | `packages/sidecar/src/client.ts` | caution | 371 | 40 | napi-rs | String offsets and slicing (1); Async and promises (29) |
| 3 | `packages/sidecar/src/supervisor.ts` | ready | 184 | 76 | napi-rs | Dynamic typing (11); Async and promises (8) |
| 3 | `packages/sidecar/src/generation.ts` | ready | 334 | 66 | napi-rs | Async and promises (57); Dynamic typing (10) |
| 4 | `packages/sidecar/src/operations.ts` | caution | 543 | 25 | napi-rs | String offsets and slicing (1); Regex features the `regex` crate lacks (1) |
| 5 | `packages/sidecar/src/index.ts` | ready | 80 | 100 | napi-rs | - |

### 15. @open-design/sidecar-proto (`packages/sidecar-proto`, portable, 32 test files, uses @open-design/release)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/sidecar-proto/src/index.ts` | ready | 920 | 53 | wasm-bindgen | Dynamic typing (37); Reflection and prototypes (18) |

### 16. @open-design/web (`apps/web`, node, 1438 test files, uses @open-design/components, @open-design/contracts, @open-design/host, @open-design/platform, @open-design/sidecar, @open-design/sidecar-proto)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `apps/web/src/components/share-to-community/` | ready | 24 | 100 | napi-rs | - |
| 0 | `apps/web/src/design-system-auto-prompt.ts` | ready | 5 | 100 | napi-rs | - |
| 0 | `apps/web/src/features/` | ready | 1 | 100 | napi-rs | - |
| 0 | `apps/web/src/first-party-external-link.ts` | caution | 11 | 100 | napi-rs | Insertion-ordered maps and object keys (1); Callback-shaped APIs (1) |
| 0 | `apps/web/src/motion.ts` | ready | 85 | 100 | napi-rs | - |
| 0 | `apps/web/src/quickSwitcherRecents.ts` | ready | 23 | 100 | napi-rs | String offsets and slicing (1); Exceptions (2) |
| 0 | `apps/web/public/` | ready | 31 | 90 | napi-rs | String offsets and slicing (1); Async and promises (3) |
| 0 | `apps/web/src/components/use-everywhere/` | caution | 551 | 90 | napi-rs | Insertion-ordered maps and object keys (3); JSON round-trips (1) |
| 0 | `apps/web/src/message-center-client.ts` | ready | 122 | 87 | napi-rs | Async and promises (9); Insertion-ordered maps and object keys (2) |
| 0 | `apps/web/src/components/home-hero/pixel-scan/` | caution | 452 | 82 | napi-rs | Async and promises (1); State outside the arguments (globals, environment) (1) |
| 0 | `apps/web/src/types.ts` | ready | 482 | 75 | napi-rs | String offsets and slicing (3) |
| 0 | `apps/web/src/edit-mode/` | caution | 2101 | 11 | napi-rs | Regex features the `regex` crate lacks (7); String offsets and slicing (5) |
| 0 | `apps/web/sidecar/` | blocked | 1007 | 7 | napi-rs | String offsets and slicing (1); Regex features the `regex` crate lacks (1) |
| 1 | `apps/web/src/produced-files.ts` | caution | 8 | 100 | napi-rs | - |
| 1 | `apps/web/src/i18n/` | keep | 34051 | 0 | keep | Regex features the `regex` crate lacks (5); Insertion-ordered maps and object keys (6) |
| 1 | `apps/web/src/i18n/locales/` | caution | 107250 | 0 | napi-rs | - |
| 2 | `apps/web/src/onboarding/` | ready | 348 | 84 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (3) |
| 2 | `apps/web/src/campaigns/` | keep | 477 | 67 | keep | Date parsing (10); String offsets and slicing (3) |
| 3 | `apps/web/src/api-attachment-context.ts` | caution | 235 | 86 | napi-rs | String offsets and slicing (1); Async and promises (8) |
| 3 | `apps/web/src/components/Theater/` | keep | 717 | 78 | keep | Callback-shaped APIs (4); State outside the arguments (globals, environment) (2) |
| 3 | `apps/web/src/components/Theater/state/` | caution | 425 | 77 | napi-rs | String offsets and slicing (5); Callback-shaped APIs (4) |
| 3 | `apps/web/src/components/entry-nav-rail/` | keep | 597 | 77 | keep | Callback-shaped APIs (7); Async and promises (4) |
| 3 | `apps/web/src/components/Theater/hooks/` | keep | 391 | 75 | keep | Async and promises (14); Callback-shaped APIs (6) |
| 3 | `apps/web/src/media/` | keep | 915 | 70 | keep | Async and promises (4); Insertion-ordered maps and object keys (3) |
| 3 | `apps/web/src/components/design-files/` | keep | 441 | 67 | keep | String offsets and slicing (3); Regex features the `regex` crate lacks (3) |
| 3 | `apps/web/src/components/byok/` | keep | 905 | 64 | keep | Callback-shaped APIs (16); Insertion-ordered maps and object keys (4) |
| 3 | `apps/web/src/components/plugins-home/cards/` | keep | 524 | 64 | keep | String offsets and slicing (5); Async and promises (5) |
| 3 | `apps/web/src/comments.ts` | ready | 564 | 62 | napi-rs | String offsets and slicing (4); Regex features the `regex` crate lacks (4) |
| 3 | `apps/web/src/router.ts` | keep | 402 | 60 | keep | String offsets and slicing (2); State outside the arguments (globals, environment) (26) |
| 3 | `apps/web/src/comments/` | ready | 345 | 58 | napi-rs | Regex features the `regex` crate lacks (6); String offsets and slicing (3) |
| 3 | `apps/web/src/components/project-actions/` | keep | 656 | 56 | keep | Async and promises (23); Callback-shaped APIs (10) |
| 3 | `apps/web/src/components/chat/primitives/` | keep | 979 | 50 | keep | String offsets and slicing (2); Regex features the `regex` crate lacks (1) |
| 3 | `apps/web/src/components/workspace/` | keep | 1373 | 32 | keep | String offsets and slicing (1); Callback-shaped APIs (41) |
| 3 | `apps/web/src/components/plugin-details/` | keep | 1814 | 30 | keep | String offsets and slicing (1); Intl and locale-aware strings (1) |
| 3 | `apps/web/src/components/home-hero/` | keep | 1946 | 25 | keep | String offsets and slicing (2); Callback-shaped APIs (17) |
| 3 | `apps/web/src/hooks/` | keep | 1496 | 21 | keep | Regex features the `regex` crate lacks (1); Callback-shaped APIs (22) |
| 3 | `apps/web/src/components/share/` | keep | 1809 | 16 | keep | String offsets and slicing (1); Callback-shaped APIs (29) |
| 3 | `apps/web/src/components/composer/` | keep | 1461 | 11 | keep | String offsets and slicing (5); Regex features the `regex` crate lacks (5) |
| 3 | `apps/web/src/components/chat/` | keep | 2314 | 2 | keep | String offsets and slicing (7); Regex features the `regex` crate lacks (1) |
| 3 | `apps/web/src/App.tsx` | keep | 5297 | 0 | keep | String offsets and slicing (5); Async and promises (121) |
| 3 | `apps/web/src/analytics/` | keep | 4780 | 0 | keep | Regex features the `regex` crate lacks (31); String offsets and slicing (17) |
| 3 | `apps/web/src/artifacts/` | caution | 2085 | 0 | napi-rs | String offsets and slicing (131); Regex features the `regex` crate lacks (49) |
| 3 | `apps/web/src/collab/` | keep | 6700 | 0 | keep | String offsets and slicing (10); Date parsing (10) |
| 3 | `apps/web/src/components/` | keep | 166442 | 0 | keep | String offsets and slicing (494); Regex features the `regex` crate lacks (272) |
| 3 | `apps/web/src/components/pet/` | keep | 2335 | 0 | keep | String offsets and slicing (5); Intl and locale-aware strings (1) |
| 3 | `apps/web/src/components/plugins-home/` | keep | 4308 | 0 | keep | Regex features the `regex` crate lacks (11); String offsets and slicing (6) |
| 3 | `apps/web/src/lib/` | keep | 1723 | 0 | keep | String offsets and slicing (11); Regex features the `regex` crate lacks (11) |
| 3 | `apps/web/src/observability/` | keep | 5699 | 0 | keep | String offsets and slicing (17); Regex features the `regex` crate lacks (10) |
| 3 | `apps/web/src/providers/` | keep | 6458 | 0 | keep | String offsets and slicing (36); Regex features the `regex` crate lacks (10) |
| 3 | `apps/web/src/runtime/` | keep | 15425 | 0 | keep | Regex features the `regex` crate lacks (196); String offsets and slicing (168) |
| 3 | `apps/web/src/runtime/chat/` | caution | 3482 | 0 | napi-rs | String offsets and slicing (83); Regex features the `regex` crate lacks (37) |
| 3 | `apps/web/src/state/` | caution | 4753 | 0 | napi-rs | String offsets and slicing (14); Regex features the `regex` crate lacks (2) |
| 3 | `apps/web/src/utils/` | keep | 1333 | 0 | keep | String offsets and slicing (29); Regex features the `regex` crate lacks (24) |
| 4 | `apps/web/app/[[...slug]]/` | keep | 30 | 100 | keep | - |
| 4 | `apps/web/app/desktop-pet/` | keep | 13 | 100 | keep | - |
| 4 | `apps/web/app/` | keep | 38 | 99 | keep | - |

### 17. @open-design/launcher-proto (`packages/launcher-proto`, node, 16 test files, uses @open-design/release, @open-design/sidecar-proto)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/launcher-proto/src/artifact.ts` | caution | 33 | 100 | napi-rs | Dynamic typing (1); Exceptions (3) |
| 0 | `packages/launcher-proto/src/host.ts` | caution | 46 | 84 | napi-rs | Callback-shaped APIs (9); Reflection and prototypes (6) |
| 0 | `packages/launcher-proto/src/index.ts` | ready | 639 | 55 | napi-rs | String offsets and slicing (5); Regex features the `regex` crate lacks (1) |

### 18. @open-design/daemon (`apps/daemon`, node, 1075 test files, uses @open-design/agui-adapter, @open-design/contracts, @open-design/diagnostics, @open-design/launcher-proto, @open-design/platform, @open-design/plugin-runtime, @open-design/registry-protocol, @open-design/release, @open-design/sidecar, @open-design/sidecar-proto)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `apps/daemon/src/automations/` | ready | 58 | 100 | napi-rs | Class inheritance (1); Callback-shaped APIs (1) |
| 0 | `apps/daemon/src/cli-help/` | ready | 53 | 100 | napi-rs | - |
| 0 | `apps/daemon/src/constants.ts` | ready | 1 | 100 | napi-rs | - |
| 0 | `apps/daemon/src/export-cli-request.ts` | caution | 53 | 100 | napi-rs | Exceptions (3) |
| 0 | `apps/daemon/src/export-cli-routing.ts` | ready | 6 | 100 | napi-rs | - |
| 0 | `apps/daemon/src/logging/` | ready | 49 | 100 | napi-rs | JSON round-trips (1); Clock and random numbers (1) |
| 0 | `apps/daemon/src/mcp-install-info.ts` | caution | 68 | 100 | napi-rs | - |
| 0 | `apps/daemon/src/orbit-agent-summary.ts` | ready | 33 | 100 | napi-rs | String offsets and slicing (1) |
| 0 | `apps/daemon/src/project-root.ts` | ready | 21 | 100 | napi-rs | - |
| 0 | `apps/daemon/src/question-form-detect.ts` | ready | 9 | 100 | napi-rs | - |
| 0 | `apps/daemon/src/run-result.ts` | ready | 26 | 100 | napi-rs | - |
| 0 | `apps/daemon/src/skill-catalog-scope.ts` | caution | 35 | 100 | napi-rs | - |
| 0 | `apps/daemon/src/static-spa.ts` | caution | 29 | 100 | napi-rs | Dynamic typing (1); Callback-shaped APIs (1) |
| 0 | `apps/daemon/src/user-facing-agent-label.ts` | ready | 13 | 100 | napi-rs | - |
| 0 | `apps/daemon/src/linked-dirs.ts` | ready | 58 | 99 | napi-rs | Insertion-ordered maps and object keys (2); Exceptions (3) |
| 0 | `apps/daemon/src/run-retry-policy.ts` | ready | 239 | 99 | napi-rs | Callback-shaped APIs (2); Number semantics (1) |
| 0 | `apps/daemon/src/craft.ts` | ready | 73 | 98 | napi-rs | Insertion-ordered maps and object keys (4); Async and promises (2) |
| 0 | `apps/daemon/src/diagnostics-client-evidence.ts` | ready | 67 | 98 | napi-rs | Dynamic typing (2); State outside the arguments (globals, environment) (2) |
| 0 | `apps/daemon/bin/` | blocked | 12 | 97 | napi-rs | Dynamic code (eval, code built at runtime, computed import) (1); Async and promises (1) |
| 0 | `apps/daemon/src/conversation-fork-title.ts` | caution | 34 | 97 | napi-rs | String offsets and slicing (2); Regex features the `regex` crate lacks (1) |
| 0 | `apps/daemon/src/native-folder-dialog.ts` | ready | 65 | 97 | napi-rs | Regex features the `regex` crate lacks (2); Dynamic typing (1) |
| 0 | `apps/daemon/src/project-ignored-dirs.ts` | ready | 36 | 97 | napi-rs | Insertion-ordered maps and object keys (1) |
| 0 | `apps/daemon/src/route-registration-guard.ts` | ready | 42 | 96 | napi-rs | Dynamic typing (2); Insertion-ordered maps and object keys (2) |
| 0 | `apps/daemon/src/mcp-apps/` | ready | 521 | 95 | napi-rs | - |
| 0 | `apps/daemon/src/mcp-workspace-context.ts` | ready | 91 | 95 | napi-rs | Async and promises (3); Insertion-ordered maps and object keys (2) |
| 0 | `apps/daemon/src/home-expansion.ts` | ready | 17 | 94 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (1) |
| 0 | `apps/daemon/src/projects/` | ready | 8 | 94 | napi-rs | String offsets and slicing (1); Regex features the `regex` crate lacks (1) |
| 0 | `apps/daemon/src/codex-archived-rollout-index.ts` | ready | 45 | 92 | napi-rs | Async and promises (7); Exceptions (1) |
| 0 | `apps/daemon/src/github-install-source.ts` | ready | 54 | 91 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (1) |
| 0 | `apps/daemon/src/desktop-auth.ts` | ready | 92 | 89 | napi-rs | Date parsing (1); State outside the arguments (globals, environment) (6) |
| 0 | `apps/daemon/src/panel-grammar-strip.ts` | ready | 43 | 89 | napi-rs | String offsets and slicing (5); Regex features the `regex` crate lacks (1) |
| 0 | `apps/daemon/src/workspace-contract.ts` | ready | 120 | 88 | napi-rs | Dynamic typing (3); Insertion-ordered maps and object keys (2) |
| 0 | `apps/daemon/src/amr-stderr-filter.ts` | ready | 62 | 87 | napi-rs | Regex features the `regex` crate lacks (5); String offsets and slicing (4) |
| 0 | `apps/daemon/src/installation.ts` | ready | 143 | 87 | napi-rs | Async and promises (9); Dynamic typing (2) |
| 0 | `apps/daemon/scripts/` | blocked | 71 | 86 | napi-rs | Dynamic code (eval, code built at runtime, computed import) (1); State outside the arguments (globals, environment) (8) |
| 0 | `apps/daemon/src/agent-protocol/core/` | ready | 251 | 86 | napi-rs | Regex features the `regex` crate lacks (1); Callback-shaped APIs (1) |
| 0 | `apps/daemon/src/api-token-auth.ts` | ready | 48 | 86 | napi-rs | String offsets and slicing (5); Regex features the `regex` crate lacks (2) |
| 0 | `apps/daemon/src/browser/` | ready | 174 | 86 | napi-rs | Regex features the `regex` crate lacks (2); Callback-shaped APIs (2) |
| 0 | `apps/daemon/src/tools-deliverable-syntax-cli.ts` | caution | 136 | 86 | napi-rs | Async and promises (5); Dynamic typing (3) |
| 0 | `apps/daemon/src/mcp-observability.ts` | ready | 293 | 85 | napi-rs | Insertion-ordered maps and object keys (7); Exceptions (15) |
| 0 | `apps/daemon/src/genui/` | ready | 510 | 84 | napi-rs | Insertion-ordered maps and object keys (2); Callback-shaped APIs (1) |
| 0 | `apps/daemon/src/cwd-aliases.ts` | ready | 117 | 82 | napi-rs | String offsets and slicing (1); Async and promises (16) |
| 0 | `apps/daemon/src/role-marker-guard.ts` | caution | 69 | 82 | napi-rs | String offsets and slicing (6); Regex features the `regex` crate lacks (2) |
| 0 | `apps/daemon/src/title-marker.ts` | ready | 93 | 82 | napi-rs | String offsets and slicing (12); Regex features the `regex` crate lacks (1) |
| 0 | `apps/daemon/src/mcp-live-artifacts-server.ts` | ready | 244 | 81 | napi-rs | Async and promises (14); URL and encoding APIs (2) |
| 0 | `apps/daemon/src/mcp-tokens.ts` | caution | 192 | 80 | napi-rs | Async and promises (24); Insertion-ordered maps and object keys (2) |
| 0 | `apps/daemon/src/tools-design-systems-cli.ts` | ready | 140 | 80 | napi-rs | Async and promises (6); Dynamic typing (3) |
| 0 | `apps/daemon/src/mcp-agent-install.ts` | caution | 402 | 79 | napi-rs | Dynamic typing (6); Insertion-ordered maps and object keys (6) |
| 0 | `apps/daemon/src/app-version.ts` | ready | 138 | 78 | napi-rs | Regex features the `regex` crate lacks (1); Async and promises (7) |
| 0 | `apps/daemon/src/public-asset-fetch.ts` | caution | 111 | 77 | napi-rs | Regex features the `regex` crate lacks (1); Async and promises (7) |
| 0 | `apps/daemon/src/tool-tokens.ts` | ready | 251 | 77 | napi-rs | Date parsing (3); Insertion-ordered maps and object keys (4) |
| 0 | `apps/daemon/src/automation-templates.ts` | ready | 319 | 76 | napi-rs | Intl and locale-aware strings (1); Async and promises (12) |
| 0 | `apps/daemon/src/next-step-marker.ts` | caution | 167 | 75 | napi-rs | String offsets and slicing (17); Regex features the `regex` crate lacks (3) |
| 0 | `apps/daemon/src/daemon-url.ts` | caution | 131 | 73 | napi-rs | String offsets and slicing (3); Async and promises (14) |
| 0 | `apps/daemon/src/tools-live-artifacts-cli.ts` | caution | 278 | 73 | napi-rs | Async and promises (28); Dynamic typing (5) |
| 0 | `apps/daemon/src/artifact-focus-marker.ts` | ready | 194 | 72 | napi-rs | String offsets and slicing (13); Regex features the `regex` crate lacks (1) |
| 0 | `apps/daemon/src/qa/` | caution | 379 | 70 | napi-rs | Regex features the `regex` crate lacks (7); String offsets and slicing (6) |
| 0 | `apps/daemon/src/redact.ts` | ready | 132 | 70 | napi-rs | Regex features the `regex` crate lacks (19); String offsets and slicing (1) |
| 0 | `apps/daemon/src/browser-sessions.ts` | ready | 167 | 69 | napi-rs | String offsets and slicing (1); Regex features the `regex` crate lacks (1) |
| 0 | `apps/daemon/src/tool-loop-guard.ts` | ready | 221 | 69 | napi-rs | Regex features the `regex` crate lacks (8); String offsets and slicing (3) |
| 0 | `apps/daemon/src/codex-pets.ts` | ready | 188 | 68 | napi-rs | String offsets and slicing (2); Regex features the `regex` crate lacks (1) |
| 0 | `apps/daemon/src/media-adapters/` | ready | 368 | 67 | napi-rs | String offsets and slicing (4); Regex features the `regex` crate lacks (4) |
| 0 | `apps/daemon/src/library-store.ts` | caution | 566 | 66 | napi-rs | String offsets and slicing (1); Dynamic typing (27) |
| 0 | `apps/daemon/src/origin-validation.ts` | ready | 222 | 63 | napi-rs | Regex features the `regex` crate lacks (4); String offsets and slicing (1) |
| 0 | `apps/daemon/src/mcp-oauth.ts` | ready | 436 | 61 | napi-rs | String offsets and slicing (1); Async and promises (33) |
| 0 | `apps/daemon/src/agent-protocol/dsh-profile/` | ready | 770 | 54 | napi-rs | String offsets and slicing (8); Callback-shaped APIs (6) |
| 0 | `apps/daemon/src/inline-assets.ts` | caution | 238 | 47 | napi-rs | Regex features the `regex` crate lacks (11); String offsets and slicing (7) |
| 0 | `apps/daemon/src/registry/` | caution | 609 | 44 | napi-rs | String offsets and slicing (9); Regex features the `regex` crate lacks (4) |
| 0 | `apps/daemon/src/mcp-config.ts` | caution | 1078 | 42 | napi-rs | Regex features the `regex` crate lacks (2); String offsets and slicing (1) |
| 0 | `apps/daemon/src/lint-artifact.ts` | caution | 566 | 28 | napi-rs | Regex features the `regex` crate lacks (49); String offsets and slicing (28) |
| 0 | `apps/daemon/src/routines.ts` | caution | 590 | 28 | napi-rs | Date parsing (11); String offsets and slicing (2) |
| 0 | `apps/daemon/src/tools-connectors-cli.ts` | caution | 2622 | 0 | napi-rs | Regex features the `regex` crate lacks (68); String offsets and slicing (31) |
| 1 | `apps/daemon/src/telemetry-environment.ts` | caution | 18 | 100 | napi-rs | State outside the arguments (globals, environment) (1) |
| 1 | `apps/daemon/src/handoff-cli.ts` | caution | 167 | 96 | napi-rs | Async and promises (4); Dynamic typing (1) |
| 1 | `apps/daemon/src/codex-rollout-usage.ts` | ready | 123 | 90 | napi-rs | Intl and locale-aware strings (1); Async and promises (13) |
| 1 | `apps/daemon/src/sandbox-mode.ts` | ready | 175 | 85 | napi-rs | Insertion-ordered maps and object keys (4); State outside the arguments (globals, environment) (4) |
| 1 | `apps/daemon/src/library-tokens.ts` | ready | 105 | 84 | napi-rs | String offsets and slicing (1); State outside the arguments (globals, environment) (3) |
| 1 | `apps/daemon/src/daemon-paths.ts` | ready | 141 | 82 | napi-rs | String offsets and slicing (4); State outside the arguments (globals, environment) (5) |
| 1 | `apps/daemon/src/claude-diagnostics.ts` | caution | 222 | 76 | napi-rs | Regex features the `regex` crate lacks (25); String offsets and slicing (1) |
| 1 | `apps/daemon/src/community-pets-sync.ts` | caution | 259 | 73 | napi-rs | String offsets and slicing (1); Async and promises (30) |
| 1 | `apps/daemon/src/mcp-brief.ts` | ready | 633 | 68 | napi-rs | Intl and locale-aware strings (1); Callback-shaped APIs (7) |
| 1 | `apps/daemon/src/library.ts` | ready | 342 | 66 | napi-rs | Date parsing (4); String offsets and slicing (3) |
| 1 | `apps/daemon/src/agent-protocol/pi-rpc/` | ready | 503 | 63 | napi-rs | Regex features the `regex` crate lacks (1); Callback-shaped APIs (6) |
| 1 | `apps/daemon/src/mcp-bootstrap.ts` | caution | 292 | 62 | napi-rs | Async and promises (33); Dynamic typing (16) |
| 2 | `apps/daemon/src/agent-protocol/` | ready | 11 | 100 | napi-rs | - |
| 2 | `apps/daemon/src/agents.ts` | ready | 31 | 99 | napi-rs | - |
| 2 | `apps/daemon/src/mcp-managed-registration.ts` | ready | 52 | 94 | napi-rs | Dynamic typing (5); Callback-shaped APIs (2) |
| 2 | `apps/daemon/src/run-lifecycle-tracer.ts` | caution | 147 | 94 | napi-rs | Dynamic typing (3); Callback-shaped APIs (3) |
| 2 | `apps/daemon/src/memory-verify.ts` | ready | 146 | 93 | napi-rs | Regex features the `regex` crate lacks (2); Insertion-ordered maps and object keys (2) |
| 2 | `apps/daemon/src/tools/` | caution | 118 | 93 | napi-rs | Async and promises (8); Insertion-ordered maps and object keys (3) |
| 2 | `apps/daemon/src/run-tool-bundle.ts` | ready | 162 | 92 | napi-rs | Insertion-ordered maps and object keys (4); Dynamic typing (2) |
| 2 | `apps/daemon/src/project-locations.ts` | ready | 116 | 91 | napi-rs | Async and promises (20); Exceptions (9) |
| 2 | `apps/daemon/src/reasoning-egress.ts` | ready | 165 | 91 | napi-rs | Insertion-ordered maps and object keys (2); URL and encoding APIs (1) |
| 2 | `apps/daemon/src/metrics/` | ready | 225 | 90 | napi-rs | Dynamic typing (1); Async and promises (1) |
| 2 | `apps/daemon/src/copilot-stream.ts` | caution | 96 | 89 | napi-rs | String offsets and slicing (3); Dynamic typing (1) |
| 2 | `apps/daemon/src/library-install.ts` | ready | 146 | 87 | napi-rs | String offsets and slicing (1); Async and promises (12) |
| 2 | `apps/daemon/src/deploy/` | ready | 209 | 86 | napi-rs | String offsets and slicing (1); Async and promises (5) |
| 2 | `apps/daemon/src/memory-extractions.ts` | ready | 173 | 83 | napi-rs | String offsets and slicing (4); Regex features the `regex` crate lacks (1) |
| 2 | `apps/daemon/src/memory-rules.ts` | ready | 191 | 81 | napi-rs | String offsets and slicing (3); Regex features the `regex` crate lacks (3) |
| 2 | `apps/daemon/src/run-deliverable-validation.ts` | ready | 278 | 80 | napi-rs | Async and promises (13); Insertion-ordered maps and object keys (12) |
| 2 | `apps/daemon/src/agent-companion-setup.ts` | caution | 236 | 77 | napi-rs | String offsets and slicing (1); Async and promises (29) |
| 2 | `apps/daemon/src/skills/` | ready | 103 | 76 | napi-rs | String offsets and slicing (3); Callback-shaped APIs (11) |
| 2 | `apps/daemon/src/library-sync.ts` | caution | 273 | 72 | napi-rs | String offsets and slicing (1); Regex features the `regex` crate lacks (1) |
| 2 | `apps/daemon/src/terminals.ts` | ready | 266 | 71 | napi-rs | Dynamic typing (21); Async and promises (5) |
| 2 | `apps/daemon/src/run-artifact-fs.ts` | ready | 399 | 69 | napi-rs | Regex features the `regex` crate lacks (1); Async and promises (15) |
| 2 | `apps/daemon/src/server-context.ts` | ready | 181 | 69 | napi-rs | Dynamic typing (59); Callback-shaped APIs (39) |
| 2 | `apps/daemon/src/codex-config-normalize.ts` | ready | 158 | 62 | napi-rs | Regex features the `regex` crate lacks (4); String offsets and slicing (3) |
| 2 | `apps/daemon/src/prompt-telemetry.ts` | ready | 548 | 62 | napi-rs | Regex features the `regex` crate lacks (3); String offsets and slicing (1) |
| 2 | `apps/daemon/src/run-diagnostics.ts` | ready | 646 | 59 | napi-rs | String offsets and slicing (5); Regex features the `regex` crate lacks (2) |
| 2 | `apps/daemon/src/automation-proposals.ts` | ready | 321 | 57 | napi-rs | String offsets and slicing (4); Regex features the `regex` crate lacks (2) |
| 2 | `apps/daemon/src/run-analytics-observability.ts` | ready | 1199 | 55 | napi-rs | Insertion-ordered maps and object keys (11); Number semantics (4) |
| 2 | `apps/daemon/src/automation-ingestions.ts` | ready | 511 | 54 | napi-rs | String offsets and slicing (7); Regex features the `regex` crate lacks (1) |
| 2 | `apps/daemon/src/trace-object-manifest.ts` | caution | 702 | 53 | napi-rs | String offsets and slicing (3); Date parsing (1) |
| 2 | `apps/daemon/src/project-design-token-suggestions.ts` | caution | 303 | 47 | napi-rs | Regex features the `regex` crate lacks (14); String offsets and slicing (6) |
| 2 | `apps/daemon/src/http/` | caution | 583 | 46 | napi-rs | String offsets and slicing (4); Regex features the `regex` crate lacks (2) |
| 2 | `apps/daemon/src/project-file-versions.ts` | caution | 719 | 46 | napi-rs | String offsets and slicing (2); Async and promises (59) |
| 2 | `apps/daemon/src/analytics.ts` | caution | 535 | 43 | napi-rs | String offsets and slicing (2); Async and promises (25) |
| 2 | `apps/daemon/src/migration/` | caution | 608 | 39 | napi-rs | Date parsing (7); Async and promises (29) |
| 2 | `apps/daemon/src/critique/parsers/` | caution | 516 | 33 | napi-rs | String offsets and slicing (30); Regex features the `regex` crate lacks (11) |
| 2 | `apps/daemon/src/run-failure-classification.ts` | caution | 1301 | 29 | napi-rs | Regex features the `regex` crate lacks (91); String offsets and slicing (5) |
| 2 | `apps/daemon/src/app-config.ts` | caution | 828 | 22 | napi-rs | String offsets and slicing (3); Regex features the `regex` crate lacks (1) |
| 2 | `apps/daemon/src/memory-llm.ts` | caution | 1086 | 17 | napi-rs | String offsets and slicing (11); Regex features the `regex` crate lacks (4) |
| 2 | `apps/daemon/src/byok-tools.ts` | caution | 1268 | 14 | napi-rs | String offsets and slicing (18); Regex features the `regex` crate lacks (4) |
| 2 | `apps/daemon/src/strategies/` | caution | 1695 | 14 | napi-rs | String offsets and slicing (4); Regex features the `regex` crate lacks (1) |
| 2 | `apps/daemon/src/skills.ts` | caution | 826 | 13 | napi-rs | Regex features the `regex` crate lacks (13); String offsets and slicing (9) |
| 2 | `apps/daemon/src/memory.ts` | caution | 871 | 6 | napi-rs | Regex features the `regex` crate lacks (18); String offsets and slicing (14) |
| 2 | `apps/daemon/src/memory-connectors.ts` | caution | 1253 | 5 | napi-rs | Regex features the `regex` crate lacks (53); String offsets and slicing (19) |
| 2 | `apps/daemon/src/agent-protocol/acp/` | caution | 2744 | 0 | napi-rs | Regex features the `regex` crate lacks (21); String offsets and slicing (17) |
| 2 | `apps/daemon/src/artifacts/` | caution | 4128 | 0 | napi-rs | String offsets and slicing (72); Regex features the `regex` crate lacks (34) |
| 2 | `apps/daemon/src/brands/` | caution | 5675 | 0 | napi-rs | String offsets and slicing (171); Regex features the `regex` crate lacks (118) |
| 2 | `apps/daemon/src/brands/engine/` | caution | 2380 | 0 | napi-rs | String offsets and slicing (22); Regex features the `regex` crate lacks (5) |
| 2 | `apps/daemon/src/brands/engine/artifacts/` | caution | 2588 | 0 | napi-rs | String offsets and slicing (33); Regex features the `regex` crate lacks (6) |
| 2 | `apps/daemon/src/chat-artifacts/` | caution | 2853 | 0 | napi-rs | String offsets and slicing (10); Regex features the `regex` crate lacks (3) |
| 2 | `apps/daemon/src/collab/` | caution | 20759 | 0 | napi-rs | String offsets and slicing (52); Regex features the `regex` crate lacks (24) |
| 2 | `apps/daemon/src/connectionTest.ts` | caution | 2768 | 0 | napi-rs | String offsets and slicing (24); Regex features the `regex` crate lacks (23) |
| 2 | `apps/daemon/src/connectors/` | caution | 4142 | 0 | napi-rs | Regex features the `regex` crate lacks (15); String offsets and slicing (7) |
| 2 | `apps/daemon/src/critique/` | caution | 2164 | 0 | napi-rs | String offsets and slicing (5); Date parsing (2) |
| 2 | `apps/daemon/src/db.ts` | caution | 4888 | 0 | napi-rs | String offsets and slicing (80); Regex features the `regex` crate lacks (5) |
| 2 | `apps/daemon/src/deploy.ts` | caution | 2030 | 0 | napi-rs | String offsets and slicing (36); Regex features the `regex` crate lacks (25) |
| 2 | `apps/daemon/src/design-systems/` | caution | 9919 | 0 | napi-rs | String offsets and slicing (152); Regex features the `regex` crate lacks (95) |
| 2 | `apps/daemon/src/integrations/` | caution | 5525 | 0 | napi-rs | String offsets and slicing (26); Regex features the `regex` crate lacks (23) |
| 2 | `apps/daemon/src/langfuse-bridge.ts` | caution | 1802 | 0 | napi-rs | String offsets and slicing (7); Regex features the `regex` crate lacks (2) |
| 2 | `apps/daemon/src/langfuse-trace.ts` | caution | 2913 | 0 | napi-rs | String offsets and slicing (10); Date parsing (7) |
| 2 | `apps/daemon/src/live-artifacts/` | caution | 3091 | 0 | napi-rs | String offsets and slicing (33); Regex features the `regex` crate lacks (14) |
| 2 | `apps/daemon/src/media/` | caution | 7203 | 0 | napi-rs | String offsets and slicing (61); Regex features the `regex` crate lacks (33) |
| 2 | `apps/daemon/src/observability/` | caution | 5392 | 0 | napi-rs | String offsets and slicing (9); Date parsing (6) |
| 2 | `apps/daemon/src/plugins/` | caution | 9080 | 0 | napi-rs | String offsets and slicing (57); Regex features the `regex` crate lacks (32) |
| 2 | `apps/daemon/src/plugins/atoms/` | caution | 2386 | 0 | napi-rs | String offsets and slicing (23); Regex features the `regex` crate lacks (10) |
| 2 | `apps/daemon/src/projects.ts` | caution | 1487 | 0 | napi-rs | Regex features the `regex` crate lacks (14); String offsets and slicing (11) |
| 2 | `apps/daemon/src/prompts/` | caution | 3170 | 0 | napi-rs | Regex features the `regex` crate lacks (8); String offsets and slicing (6) |
| 2 | `apps/daemon/src/routes/` | caution | 21143 | 0 | napi-rs | String offsets and slicing (43); Regex features the `regex` crate lacks (14) |
| 2 | `apps/daemon/src/routes/project/` | caution | 8730 | 0 | napi-rs | String offsets and slicing (47); Regex features the `regex` crate lacks (36) |
| 2 | `apps/daemon/src/runtimes/` | caution | 18645 | 0 | napi-rs | String offsets and slicing (108); Regex features the `regex` crate lacks (62) |
| 2 | `apps/daemon/src/runtimes/defs/` | caution | 2320 | 0 | napi-rs | Regex features the `regex` crate lacks (21); String offsets and slicing (11) |
| 2 | `apps/daemon/src/services/` | caution | 5243 | 0 | napi-rs | String offsets and slicing (25); Date parsing (12) |
| 2 | `apps/daemon/src/storage/` | caution | 1754 | 0 | napi-rs | String offsets and slicing (17); Date parsing (5) |
| 2 | `apps/daemon/src/strategies/od-next/` | caution | 3893 | 0 | napi-rs | String offsets and slicing (40); Regex features the `regex` crate lacks (13) |
| 3 | `apps/daemon/src/resource-cli.ts` | caution | 13 | 100 | napi-rs | Async and promises (2); Exceptions (1) |
| 3 | `apps/daemon/src/memory-cleanup.ts` | caution | 76 | 97 | napi-rs | Async and promises (10); Exceptions (3) |
| 3 | `apps/daemon/src/run-html-version-snapshots.ts` | ready | 120 | 95 | napi-rs | Async and promises (6); Insertion-ordered maps and object keys (1) |
| 3 | `apps/daemon/src/automation-routine-evolution.ts` | ready | 108 | 89 | napi-rs | String offsets and slicing (4); Regex features the `regex` crate lacks (1) |
| 3 | `apps/daemon/src/pdf-export.ts` | caution | 99 | 89 | napi-rs | String offsets and slicing (3); Regex features the `regex` crate lacks (1) |
| 3 | `apps/daemon/src/project-watchers.ts` | ready | 159 | 84 | napi-rs | Async and promises (7); Callback-shaped APIs (4) |
| 3 | `apps/daemon/src/transcript-export.ts` | caution | 381 | 82 | napi-rs | Dynamic typing (3); Insertion-ordered maps and object keys (1) |
| 3 | `apps/daemon/src/codex-cli.ts` | ready | 150 | 80 | napi-rs | Async and promises (10); Dynamic typing (3) |
| 3 | `apps/daemon/src/agent-session-resume.ts` | ready | 320 | 76 | napi-rs | Regex features the `regex` crate lacks (8); Dynamic typing (5) |
| 3 | `apps/daemon/src/research/` | ready | 231 | 75 | napi-rs | String offsets and slicing (8); Async and promises (7) |
| 3 | `apps/daemon/src/diagnostics-export.ts` | caution | 401 | 71 | napi-rs | Async and promises (23); Dynamic typing (6) |
| 3 | `apps/daemon/src/deck-export.ts` | ready | 173 | 65 | napi-rs | String offsets and slicing (4); Regex features the `regex` crate lacks (1) |
| 3 | `apps/daemon/src/brand-routes.ts` | caution | 821 | 48 | napi-rs | String offsets and slicing (1); Intl and locale-aware strings (1) |
| 3 | `apps/daemon/src/figma/` | caution | 564 | 42 | napi-rs | String offsets and slicing (7); Regex features the `regex` crate lacks (1) |
| 3 | `apps/daemon/src/document-preview.ts` | caution | 284 | 32 | napi-rs | Regex features the `regex` crate lacks (16); String offsets and slicing (8) |
| 3 | `apps/daemon/src/orbit.ts` | caution | 553 | 32 | napi-rs | Date parsing (18); String offsets and slicing (9) |
| 3 | `apps/daemon/src/agent-protocol/codex-app-server/` | caution | 1122 | 19 | napi-rs | String offsets and slicing (10); Regex features the `regex` crate lacks (3) |
| 3 | `apps/daemon/src/mcp.ts` | caution | 3216 | 0 | napi-rs | Regex features the `regex` crate lacks (32); String offsets and slicing (12) |
| 3 | `apps/daemon/src/routes/plugins/` | caution | 1549 | 0 | napi-rs | String offsets and slicing (17); Regex features the `regex` crate lacks (14) |
| 4 | `apps/daemon/src/native-session-recovery.ts` | caution | 180 | 100 | napi-rs | Clock and random numbers (3) |
| 4 | `apps/daemon/src/artifacts-cli.ts` | caution | 139 | 92 | napi-rs | Async and promises (8); Dynamic typing (3) |
| 4 | `apps/daemon/src/mcp-routes.ts` | caution | 408 | 57 | napi-rs | Regex features the `regex` crate lacks (1); Async and promises (20) |
| 4 | `apps/daemon/src/design/` | caution | 1128 | 21 | napi-rs | Regex features the `regex` crate lacks (4); String offsets and slicing (3) |
| 4 | `apps/daemon/src/import-export-routes.ts` | caution | 1891 | 0 | napi-rs | Regex features the `regex` crate lacks (8); Intl and locale-aware strings (3) |
| 5 | `apps/daemon/src/route-context-contract.ts` | caution | 55 | 100 | napi-rs | - |
| 6 | `apps/daemon/src/daemon-startup.ts` | ready | 165 | 82 | napi-rs | Async and promises (13); Dynamic typing (3) |
| 6 | `apps/daemon/src/server.ts` | caution | 15274 | 0 | napi-rs | String offsets and slicing (25); Regex features the `regex` crate lacks (12) |
| 7 | `apps/daemon/src/sidecar/` | caution | 799 | 37 | napi-rs | Date parsing (1); Async and promises (90) |
| 7 | `apps/daemon/src/cli.ts` | caution | 11715 | 0 | napi-rs | String offsets and slicing (141); Regex features the `regex` crate lacks (18) |

### 19. @open-design/desktop (`apps/desktop`, node, 62 test files, uses @open-design/contracts, @open-design/diagnostics, @open-design/download, @open-design/host, @open-design/launcher-proto, @open-design/platform, @open-design/release, @open-design/sidecar, @open-design/sidecar-proto)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `apps/desktop/src/main/` | caution | 11088 | 0 | napi-rs | String offsets and slicing (60); Regex features the `regex` crate lacks (19) |
| 0 | `apps/desktop/src/main/updater/` | caution | 2596 | 0 | napi-rs | String offsets and slicing (3); Intl and locale-aware strings (2) |

### 20. @open-design/packaged (`apps/packaged`, node, 27 test files, uses @open-design/daemon, @open-design/desktop, @open-design/web, @open-design/contracts, @open-design/launcher-proto, @open-design/platform, @open-design/release, @open-design/sidecar, @open-design/sidecar-proto)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `apps/packaged/src/errors.ts` | caution | 8 | 100 | napi-rs | Class inheritance (1) |
| 0 | `apps/packaged/src/share-viewer.ts` | caution | 14 | 100 | napi-rs | Dynamic typing (2) |
| 0 | `apps/packaged/src/window-title.ts` | ready | 12 | 100 | napi-rs | Dynamic typing (1) |
| 0 | `apps/packaged/src/workspace-team.ts` | ready | 22 | 100 | napi-rs | Dynamic typing (1); Insertion-ordered maps and object keys (1) |
| 0 | `apps/packaged/src/windows-lifecycle.ts` | ready | 59 | 98 | napi-rs | Async and promises (3); Dynamic typing (1) |
| 0 | `apps/packaged/src/obsolete-installed-outer.ts` | caution | 179 | 82 | napi-rs | Async and promises (10); Dynamic typing (7) |
| 0 | `apps/packaged/src/prewarm.ts` | ready | 200 | 74 | napi-rs | Regex features the `regex` crate lacks (1); Async and promises (17) |
| 0 | `apps/packaged/src/config.ts` | ready | 206 | 67 | napi-rs | Async and promises (21); Dynamic typing (9) |
| 0 | `apps/packaged/src/protocol.ts` | ready | 309 | 64 | napi-rs | Async and promises (15); Dynamic typing (6) |
| 0 | `apps/packaged/src/startup-telemetry.ts` | caution | 473 | 37 | napi-rs | String offsets and slicing (10); Regex features the `regex` crate lacks (5) |
| 1 | `apps/packaged/src/paths.ts` | caution | 105 | 87 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (1) |
| 2 | `apps/packaged/src/logging.ts` | ready | 195 | 82 | napi-rs | Callback-shaped APIs (6); State outside the arguments (globals, environment) (3) |
| 2 | `apps/packaged/src/launch.ts` | ready | 156 | 80 | napi-rs | Async and promises (11); Callback-shaped APIs (8) |
| 2 | `apps/packaged/src/launcher-after-quit.ts` | caution | 318 | 73 | napi-rs | Async and promises (42); Dynamic typing (8) |
| 2 | `apps/packaged/src/launcher-runtime.ts` | caution | 630 | 43 | napi-rs | String offsets and slicing (3); Intl and locale-aware strings (1) |
| 2 | `apps/packaged/src/sidecars.ts` | caution | 852 | 26 | napi-rs | String offsets and slicing (2); Async and promises (85) |
| 3 | `apps/packaged/src/payload-desktop-launch.ts` | ready | 73 | 93 | napi-rs | Async and promises (4); Dynamic typing (2) |
| 3 | `apps/packaged/src/download-attribution.ts` | ready | 190 | 71 | napi-rs | String offsets and slicing (3); Regex features the `regex` crate lacks (2) |
| 3 | `apps/packaged/src/headless-runtime.ts` | ready | 266 | 69 | napi-rs | String offsets and slicing (1); Async and promises (30) |
| 4 | `apps/packaged/src/managed-headless.ts` | caution | 117 | 80 | napi-rs | Callback-shaped APIs (13); Async and promises (9) |
| 4 | `apps/packaged/src/headless.ts` | ready | 116 | 78 | napi-rs | String offsets and slicing (1); State outside the arguments (globals, environment) (13) |
| 5 | `apps/packaged/src/index.ts` | caution | 511 | 44 | napi-rs | String offsets and slicing (4); Async and promises (44) |

### 21. @open-design/launcher (`packages/launcher`, node, 6 test files, uses @open-design/contracts, @open-design/launcher-proto)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/launcher/src/platform.ts` | ready | 10 | 100 | napi-rs | Callback-shaped APIs (5) |
| 0 | `packages/launcher/src/artifact.ts` | ready | 50 | 95 | napi-rs | Dynamic typing (1); Exceptions (8) |
| 0 | `packages/launcher/src/types.ts` | ready | 24 | 94 | napi-rs | Callback-shaped APIs (8) |
| 1 | `packages/launcher/src/lifecycle.ts` | caution | 366 | 67 | napi-rs | String offsets and slicing (1); Regex features the `regex` crate lacks (1) |
| 1 | `packages/launcher/src/platforms/macos/` | ready | 291 | 58 | napi-rs | Regex features the `regex` crate lacks (2); String offsets and slicing (1) |
| 2 | `packages/launcher/src/index.ts` | caution | 15 | 99 | napi-rs | String offsets and slicing (1); Dynamic typing (1) |

### 22. @open-design/standalone (`packages/standalone`, node, 9 test files, uses @open-design/download)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/standalone/src/feedback.ts` | caution | 54 | 88 | napi-rs | Async and promises (1); Reflection and prototypes (1) |
| 0 | `packages/standalone/src/maintenance.ts` | caution | 61 | 79 | napi-rs | Async and promises (18); Dynamic typing (3) |
| 0 | `packages/standalone/src/state-machine.ts` | caution | 197 | 67 | napi-rs | Date parsing (1); Dynamic typing (19) |
| 0 | `packages/standalone/src/protocol.ts` | caution | 367 | 31 | napi-rs | Regex features the `regex` crate lacks (3); Date parsing (3) |
| 1 | `packages/standalone/src/blob.ts` | ready | 215 | 59 | napi-rs | Intl and locale-aware strings (2); Async and promises (53) |
| 2 | `packages/standalone/src/store.ts` | caution | 326 | 51 | napi-rs | Async and promises (78); Dynamic typing (19) |
| 3 | `packages/standalone/src/garbage.ts` | ready | 66 | 81 | napi-rs | Async and promises (15); Insertion-ordered maps and object keys (4) |
| 3 | `packages/standalone/src/bootloader-handoff.ts` | caution | 301 | 51 | napi-rs | Async and promises (21); Reflection and prototypes (13) |
| 4 | `packages/standalone/src/shell-update.ts` | caution | 189 | 73 | napi-rs | Dynamic typing (16); Callback-shaped APIs (10) |
| 4 | `packages/standalone/src/launcher.ts` | caution | 176 | 67 | napi-rs | Async and promises (19); Dynamic typing (12) |
| 5 | `packages/standalone/src/shared-lifecycle.ts` | caution | 270 | 70 | napi-rs | Date parsing (5); Dynamic typing (22) |
| 5 | `packages/standalone/src/update.ts` | caution | 143 | 64 | napi-rs | String offsets and slicing (2); Regexes built at runtime (1) |
| 6 | `packages/standalone/src/index.ts` | ready | 12 | 100 | napi-rs | - |

### 23. @open-design/closure (`apps/closure`, portable, 1 test file, uses @open-design/standalone)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `apps/closure/src/fixture.ts` | ready | 7 | 100 | wasm-bindgen | Reflection and prototypes (1) |
| 0 | `apps/closure/src/index.ts` | ready | 62 | 98 | wasm-bindgen | Async and promises (7); Dynamic typing (1) |

### 24. @open-design/terminal (`shells/terminal`, node, 9 test files, uses @open-design/platform, @open-design/sidecar, @open-design/standalone)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `shells/terminal/runtime/` | blocked | 1366 | 0 | napi-rs | Date parsing (10); Dynamic code (eval, code built at runtime, computed import) (4) |

### 25. chat-motion-overlay-template (`skills/chat-motion-overlay/assets/remotion-template`, portable, 0 test files)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `skills/chat-motion-overlay/assets/remotion-template/src/chatSpec.ts` | ready | 17 | 98 | wasm-bindgen | - |
| 0 | `skills/chat-motion-overlay/assets/remotion-template/src/components/` | keep | 361 | 76 | keep | Regex features the `regex` crate lacks (1); Insertion-ordered maps and object keys (2) |
| 1 | `skills/chat-motion-overlay/assets/remotion-template/src/Root.tsx` | keep | 16 | 94 | keep | - |
| 2 | `skills/chat-motion-overlay/assets/remotion-template/src/index.ts` | ready | 3 | 96 | wasm-bindgen | - |

### 26. @open-design/tools-dev (`tools/dev`, node, 10 test files, uses @open-design/platform, @open-design/sidecar, @open-design/sidecar-proto)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `tools/dev/src/cli-args.ts` | ready | 39 | 100 | napi-rs | Insertion-ordered maps and object keys (2) |
| 0 | `tools/dev/src/data-root.ts` | caution | 15 | 96 | napi-rs | Regex features the `regex` crate lacks (3); Dynamic typing (1) |
| 0 | `tools/dev/src/vela-runtime.ts` | blocked | 33 | 96 | napi-rs | Dynamic code (eval, code built at runtime, computed import) (1); Callback-shaped APIs (2) |
| 0 | `tools/dev/src/diagnostics.ts` | ready | 114 | 89 | napi-rs | Regex features the `regex` crate lacks (4); String offsets and slicing (1) |
| 0 | `tools/dev/src/desktop-auth-gate.ts` | caution | 36 | 88 | napi-rs | Async and promises (7); Callback-shaped APIs (6) |
| 0 | `tools/dev/src/config.ts` | ready | 175 | 86 | napi-rs | Dynamic typing (7); State outside the arguments (globals, environment) (3) |
| 0 | `tools/dev/src/sidecar-client.ts` | ready | 98 | 85 | napi-rs | Async and promises (18); Dynamic typing (3) |
| 0 | `tools/dev/src/local-env.ts` | ready | 165 | 75 | napi-rs | String offsets and slicing (6); Regex features the `regex` crate lacks (1) |
| 1 | `tools/dev/bin/` | blocked | 9 | 96 | napi-rs | Dynamic code (eval, code built at runtime, computed import) (1); Async and promises (2) |
| 1 | `tools/dev/src/shared-ports.ts` | caution | 63 | 87 | napi-rs | Dynamic typing (8); Async and promises (7) |
| 2 | `tools/dev/src/index.ts` | caution | 1105 | 13 | napi-rs | String offsets and slicing (3); Async and promises (191) |

### 27. @open-design/tools-pack (`tools/pack`, node, 44 test files, uses @open-design/contracts, @open-design/launcher, @open-design/launcher-proto, @open-design/platform, @open-design/release, @open-design/sidecar, @open-design/sidecar-proto)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `tools/pack/src/prebundle-runtime-dependencies.ts` | ready | 7 | 100 | napi-rs | Insertion-ordered maps and object keys (1) |
| 0 | `tools/pack/src/package-source-hash.ts` | ready | 36 | 90 | napi-rs | Async and promises (10); Insertion-ordered maps and object keys (2) |
| 0 | `tools/pack/src/node-pty-runtime.ts` | ready | 103 | 84 | napi-rs | Async and promises (8); Dynamic typing (4) |
| 0 | `tools/pack/resources/mac/` | ready | 164 | 79 | napi-rs | Async and promises (15); State outside the arguments (globals, environment) (8) |
| 0 | `tools/pack/src/resources/` | caution | 263 | 56 | napi-rs | Regex features the `regex` crate lacks (2); Async and promises (48) |
| 0 | `tools/pack/src/vela-cli.ts` | blocked | 340 | 55 | napi-rs | Regex features the `regex` crate lacks (1); Dynamic code (eval, code built at runtime, computed import) (1) |
| 0 | `tools/pack/resources/` | ready | 948 | 52 | napi-rs | Async and promises (196); Dynamic typing (6) |
| 0 | `tools/pack/src/cache/` | caution | 535 | 38 | napi-rs | String offsets and slicing (3); Async and promises (97) |
| 0 | `tools/pack/src/config/` | blocked | 451 | 28 | napi-rs | Regex features the `regex` crate lacks (3); Dynamic code (eval, code built at runtime, computed import) (2) |
| 1 | `tools/pack/src/dom-to-pptx-resource.ts` | caution | 8 | 99 | napi-rs | - |
| 1 | `tools/pack/bin/` | blocked | 9 | 96 | napi-rs | Dynamic code (eval, code built at runtime, computed import) (1); Async and promises (2) |
| 1 | `tools/pack/src/updates/` | caution | 99 | 85 | napi-rs | Async and promises (8); Dynamic typing (6) |
| 1 | `tools/pack/src/launcher/` | ready | 244 | 79 | napi-rs | Async and promises (10); Dynamic typing (3) |
| 1 | `tools/pack/src/versioning/` | ready | 23 | 77 | napi-rs | String offsets and slicing (2); Regex features the `regex` crate lacks (2) |
| 2 | `tools/pack/src/web-sourcemaps.ts` | caution | 145 | 81 | napi-rs | Async and promises (12); Dynamic typing (4) |
| 2 | `tools/pack/src/workspace-build.ts` | ready | 378 | 62 | napi-rs | Async and promises (56); Dynamic typing (6) |
| 2 | `tools/pack/src/mac/` | caution | 2099 | 0 | napi-rs | String offsets and slicing (4); Regex features the `regex` crate lacks (2) |
| 3 | `tools/pack/src/linux.ts` | caution | 1106 | 30 | napi-rs | Regex features the `regex` crate lacks (1); Async and promises (157) |
| 3 | `tools/pack/src/win/` | caution | 5574 | 0 | napi-rs | String offsets and slicing (16); Regex features the `regex` crate lacks (6) |
| 4 | `tools/pack/src/index.ts` | ready | 256 | 79 | napi-rs | Async and promises (34); Dynamic typing (2) |

### 28. @open-design/tools-release (`tools/release`, node, 19 test files, uses @open-design/launcher-proto, @open-design/release)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `tools/release/src/report/` | ready | 256 | 79 | napi-rs | String offsets and slicing (1); Intl and locale-aware strings (1) |
| 0 | `tools/release/src/release-note/` | caution | 588 | 50 | napi-rs | String offsets and slicing (3); Regex features the `regex` crate lacks (1) |
| 0 | `tools/release/src/metadata/` | caution | 911 | 19 | napi-rs | Regex features the `regex` crate lacks (4); String offsets and slicing (3) |
| 0 | `tools/release/src/notifications/` | caution | 1354 | 11 | napi-rs | String offsets and slicing (8); Date parsing (1) |
| 0 | `tools/release/src/catalog/` | blocked | 2335 | 0 | napi-rs | Regex features the `regex` crate lacks (12); String offsets and slicing (10) |
| 0 | `tools/release/src/storage/` | caution | 2704 | 0 | napi-rs | String offsets and slicing (7); Regex features the `regex` crate lacks (6) |
| 1 | `tools/release/bin/` | blocked | 9 | 96 | napi-rs | Dynamic code (eval, code built at runtime, computed import) (1); Async and promises (2) |
| 1 | `tools/release/src/index.ts` | ready | 124 | 85 | napi-rs | Async and promises (48); State outside the arguments (globals, environment) (2) |

### 29. @open-design/tools-serve (`tools/serve`, node, 6 test files, uses @open-design/release)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `tools/serve/src/release-storage-fixture.ts` | caution | 138 | 78 | napi-rs | String offsets and slicing (1); Dynamic typing (7) |
| 0 | `tools/serve/src/collab-cloud-fixture.ts` | caution | 289 | 64 | napi-rs | String offsets and slicing (1); Regex features the `regex` crate lacks (1) |
| 0 | `tools/serve/src/updater-fixture.ts` | ready | 346 | 61 | napi-rs | String offsets and slicing (2); Regex features the `regex` crate lacks (2) |
| 1 | `tools/serve/bin/` | blocked | 9 | 96 | napi-rs | Dynamic code (eval, code built at runtime, computed import) (1); Async and promises (2) |
| 1 | `tools/serve/src/index.ts` | ready | 130 | 90 | napi-rs | Async and promises (4); Dynamic typing (3) |

### 30. open-design (`.`, node, 3 test files, uses @open-design/daemon, @open-design/components, @open-design/tools-dev, @open-design/tools-pack, @open-design/tools-release, @open-design/tools-serve)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `plugins/community/g2-design-system-ui-kit-mqgbmh2w/components/` | keep | 90 | 100 | keep | - |
| 0 | `design-templates/open-design-landing/` | ready | 233 | 95 | napi-rs | - |
| 0 | `design-templates/html-ppt/assets/animations/` | ready | 81 | 93 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (1) |
| 0 | `plugins/_official/video-templates/frame-data-rollup/source/` | keep | 198 | 88 | keep | Intl and locale-aware strings (1); Number semantics (17) |
| 0 | `mocks/scripts/lib/` | ready | 77 | 82 | napi-rs | String offsets and slicing (2); Regex features the `regex` crate lacks (1) |
| 0 | `scripts/lib/typescript/` | caution | 109 | 76 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (5) |
| 0 | `design-templates/html-ppt-zhangzara-creative-mode/assets/` | ready | 467 | 71 | napi-rs | String offsets and slicing (2); Regex features the `regex` crate lacks (2) |
| 0 | `design-templates/html-ppt-zhangzara-editorial-tri-tone/assets/` | ready | 467 | 71 | napi-rs | String offsets and slicing (2); Regex features the `regex` crate lacks (2) |
| 0 | `design-templates/html-ppt-zhangzara-neo-grid-bold/assets/` | ready | 467 | 71 | napi-rs | String offsets and slicing (2); Regex features the `regex` crate lacks (2) |
| 0 | `design-templates/html-ppt-zhangzara-peoples-platform/assets/` | ready | 467 | 71 | napi-rs | String offsets and slicing (2); Regex features the `regex` crate lacks (2) |
| 0 | `design-templates/html-ppt-zhangzara-pin-and-paper/assets/` | ready | 467 | 71 | napi-rs | String offsets and slicing (2); Regex features the `regex` crate lacks (2) |
| 0 | `design-templates/html-ppt-zhangzara-pink-script/assets/` | ready | 467 | 71 | napi-rs | String offsets and slicing (2); Regex features the `regex` crate lacks (2) |
| 0 | `design-templates/html-ppt-zhangzara-soft-editorial/assets/` | ready | 467 | 71 | napi-rs | String offsets and slicing (2); Regex features the `regex` crate lacks (2) |
| 0 | `design-templates/html-ppt-zhangzara-stencil-tablet/assets/` | ready | 467 | 71 | napi-rs | String offsets and slicing (2); Regex features the `regex` crate lacks (2) |
| 0 | `skills/oil-motion/assets/` | caution | 958 | 58 | napi-rs | String offsets and slicing (1); Callback-shaped APIs (28) |
| 0 | `design-templates/html-ppt/assets/` | ready | 773 | 57 | napi-rs | String offsets and slicing (8); Regex features the `regex` crate lacks (2) |
| 0 | `figma-plugin/` | ready | 227 | 55 | napi-rs | String offsets and slicing (9); Regex features the `regex` crate lacks (1) |
| 0 | `design-templates/html-ppt/assets/animations/fx/` | ready | 979 | 54 | napi-rs | String offsets and slicing (6); Intl and locale-aware strings (1) |
| 0 | `scripts/motion-templates/` | caution | 352 | 46 | napi-rs | String offsets and slicing (15); Regex features the `regex` crate lacks (4) |
| 0 | `skills/web-clone/scripts/lib/` | caution | 646 | 44 | napi-rs | Regex features the `regex` crate lacks (1); Async and promises (82) |
| 0 | `mocks/lib/` | caution | 878 | 32 | napi-rs | String offsets and slicing (19); Async and promises (57) |
| 0 | `design-templates/hyperframes/scripts/` | blocked | 1007 | 23 | napi-rs | String offsets and slicing (11); Regex features the `regex` crate lacks (1) |
| 0 | `scripts/migrate-to-plugins/` | caution | 909 | 15 | napi-rs | String offsets and slicing (29); Regex features the `regex` crate lacks (19) |
| 0 | `clipper/` | caution | 4807 | 0 | napi-rs | String offsets and slicing (53); Regex features the `regex` crate lacks (28) |
| 0 | `docs/design/chat-mirror/` | caution | 1217 | 0 | napi-rs | String offsets and slicing (40); Regex features the `regex` crate lacks (13) |
| 1 | `design-templates/open-design-landing-deck/` | ready | 68 | 100 | napi-rs | - |
| 1 | `design-systems/_schema/` | caution | 337 | 86 | napi-rs | Date parsing (1); Insertion-ordered maps and object keys (12) |
| 1 | `mocks/` | ready | 122 | 79 | napi-rs | String offsets and slicing (2); Async and promises (15) |
| 1 | `scripts/lib/guard/` | ready | 179 | 74 | napi-rs | String offsets and slicing (2); Async and promises (9) |
| 1 | `design-templates/open-design-landing/scripts/` | caution | 1107 | 39 | napi-rs | String offsets and slicing (5); Regex features the `regex` crate lacks (2) |
| 1 | `skills/web-clone/scripts/` | caution | 2547 | 0 | napi-rs | String offsets and slicing (77); Regex features the `regex` crate lacks (33) |
| 2 | `design-templates/open-design-landing-deck/scripts/` | caution | 909 | 64 | napi-rs | String offsets and slicing (2); Regex features the `regex` crate lacks (1) |
| 3 | `scripts/` | caution | 12796 | 0 | napi-rs | String offsets and slicing (184); Regex features the `regex` crate lacks (78) |

## npm dependencies

| Package | Units | Rust | Fit | Note |
| --- | ---: | --- | --- | --- |
| `jszip` | 8 | ? | unknown |  |
| `electron` | 6 | ? | unknown |  |
| `@ffmpeg-installer/ffmpeg` | 3 | ? | unknown |  |
| `@typescript/native` | 3 | ? | unknown |  |
| `@electron/rebuild` | 2 | ? | unknown |  |
| `tar` | 2 | ? | unknown |  |
| `@deepseek-ai/dsh-agent` | 1 | ? | unknown |  |
| `@deepseek-ai/dsh-cmdline` | 1 | ? | unknown |  |
| `@deepseek-ai/dsh-llm` | 1 | ? | unknown |  |
| `@deepseek-ai/dsh-session` | 1 | ? | unknown |  |
| `@modelcontextprotocol/sdk` | 1 | ? | unknown |  |
| `@opentelemetry/api` | 1 | ? | unknown |  |
| `@steipete/sweet-cookie` | 1 | ? | unknown |  |
| `blake3-wasm` | 1 | ? | unknown |  |
| `htmlparser2` | 1 | ? | unknown |  |
| `kiwi-schema` | 1 | ? | unknown |  |
| `micromark` | 1 | ? | unknown |  |
| `micromark-extension-gfm` | 1 | ? | unknown |  |
| `next` | 1 | ? | unknown |  |
| `node-pty` | 1 | ? | unknown |  |
| `pdf-lib` | 1 | ? | unknown |  |
| `postcss` | 1 | ? | unknown |  |
| `posthog-node` | 1 | ? | unknown |  |
| `pptxgenjs` | 1 | ? | unknown |  |
| `prom-client` | 1 | ? | unknown |  |
| `remotion` | 1 | ? | unknown |  |
| `resedit` | 1 | ? | unknown |  |
| `zod` | 8 | serde, garde | partial | Schemas become types plus validation; error messages will differ. |
| `cheerio` | 7 | scraper | partial |  |
| `cac` | 4 | clap | partial | clap is strict; minimist and yargs accept what clap rejects: record the argument shapes your CLI really gets. |
| `express` | 3 | axum | partial | Middleware ports by hand. |
| `yaml` | 3 | saphyr, serde_yaml_ng | partial | Parsing is covered. No crate rewrites YAML while keeping comments and layout. |
| `commander` | 1 | clap | partial | clap is strict; minimist and yargs accept what clap rejects: record the argument shapes your CLI really gets. |
| `multer` | 1 | multer | partial | parses multipart bodies (axum's Multipart wraps it); storing the files is up to the handler |
| `puppeteer-core` | 1 | chromiumoxide | partial | drives Chrome over CDP; the page API differs |
| `better-sqlite3` | 6 | rusqlite | good |  |
| `undici` | 4 | reqwest | good |  |
| `@babel/parser` | 1 | oxc | good | oxc-parser is already a binding of the Rust crate. |
| `acorn` | 1 | oxc | good | oxc-parser is already a binding of the Rust crate. |
| `chokidar` | 1 | notify | good |  |
| `sharp` | 1 | image | good |  |

## Blocked

- `apps/daemon/bin/`: Uses dynamic code (eval, code built at runtime or computed imports).
- `apps/daemon/scripts/`: Uses dynamic code (eval, code built at runtime or computed imports).
- `apps/web/sidecar/`: Uses dynamic code (eval, code built at runtime or computed imports).
- `design-templates/hyperframes/scripts/`: Uses dynamic code (eval, code built at runtime or computed imports).
- `shells/terminal/runtime/`: Uses dynamic code (eval, code built at runtime or computed imports).
- `tools/dev/bin/`: Uses dynamic code (eval, code built at runtime or computed imports).
- `tools/dev/src/vela-runtime.ts`: Uses dynamic code (eval, code built at runtime or computed imports).
- `tools/pack/bin/`: Uses dynamic code (eval, code built at runtime or computed imports).
- `tools/pack/src/config/`: Uses dynamic code (eval, code built at runtime or computed imports).
- `tools/pack/src/vela-cli.ts`: Uses dynamic code (eval, code built at runtime or computed imports).
- `tools/release/bin/`: Uses dynamic code (eval, code built at runtime or computed imports).
- `tools/release/src/catalog/`: Uses dynamic code (eval, code built at runtime or computed imports).
- `tools/serve/bin/`: Uses dynamic code (eval, code built at runtime or computed imports).

## Risk guide

- **String offsets and slicing** (High): Rust slices strings at UTF-8 byte offsets that fall on character boundaries. Convert offsets from the source's indexing units as needed and test with non-ASCII text.
- **Regex features the `regex` crate lacks** (High): Lookaround, backreferences and the `y` flag are not in the `regex` crate. Use `fancy-regex` for those patterns, or rewrite them, and test them on non-ASCII text: `\w`, `\b` and case-insensitive matching differ between engines even where a pattern compiles. JS `/i` without `u` never matches a non-ASCII letter to an ASCII one, Rust `(?i)` does (`ſ` matches `s`, the Kelvin sign `K` matches `k`): write `(?i-u)` or compare with `eq_ignore_ascii_case`.
- **Regexes built at runtime** (High): Patterns come from data or config, in the original language's regex syntax. Rust regex syntax differs, so user-visible behavior can change. Pin it with tests on real patterns.
- **Dynamic code (eval, code built at runtime, computed import)** (High): eval, code built and run at runtime, and computed imports have no Rust equivalent. Keep this part in the original language or replace it with an explicit registry.
- **Dynamic typing** (Medium): Values whose shape is checked at runtime need an explicit Rust enum or `serde_json::Value`.
- **Insertion-ordered maps and object keys** (Medium): JS Map, Set and object keys keep insertion order. `HashMap` does not: use `indexmap` wherever order reaches output. With serde_json's `preserve_order`, `Map::remove` swaps the last key into the hole: use `shift_remove` for JS `delete`. Sort with `js::sort` when a comparator can return NaN: the order then depends on V8's algorithm.
- **Exceptions** (Low): Represent source exceptions with `Result`. Preserve the original exception type and message when errors cross the bridge.
- **Async and promises** (Medium): Promises become futures. Bridge with napi-rs `async fn` or `wasm-bindgen-futures`, or keep the async shell in JS and port the sync core.
- **Generators** (Medium): Lazy generators become iterators, or return a collected Vec across the bridge.
- **Class inheritance** (Medium): Class hierarchies become traits plus composition; `instanceof` checks become enums.
- **Reflection and prototypes** (Medium): Proxy, Reflect, Symbol and prototype tricks need a redesign, not a translation.
- **Callback-shaped APIs** (Medium): Function-typed parameters and methods cross the bridge on every call. Keep boundaries coarse: pass data in, get data out.
- **Number semantics** (Low): JS numbers are f64; bitwise ops truncate to i32; parseInt is lenient. Pick Rust integer types deliberately. Printing differs: `${n}` gives `1e+21`, `1e-7` and `0` for -0 where Rust's `{}` does not, so use `js::number_to_string`. `Math.round` rounds halves up (-2.5 gives -2), Rust's `round` away from zero: use `js::math_round`. `toFixed` rounds exact halves up ((2.5).toFixed(0) is "3"), Rust's `{:.0}` to even.
- **JSON round-trips** (Low): JSON.stringify key order and number formatting must match `serde_json` output if the result is user-visible.
- **Clock and random numbers** (Low): Results that depend on the time or on random numbers differ on every run, so a plain recording cannot pin them down. Record with `record --pin-clock` (TS/JS with the napi bridge, Python): `Date.now()`, `new Date()` and `Math.random` (`time.time`, `datetime.now` and `random`) then return fixed values during record, diff and gate, and the port reads the same ones from `src/port/pinned.rs` (`now_ms()`, `random()`, a documented mulberry32). Or pass the time and the seed in as parameters.
- **Intl and locale-aware strings** (High): `Intl.Segmenter`, `Intl.Collator`, `normalize` and the `toLocale*` methods run on the engine's ICU data. ICU4X (`icu_segmenter`, `icu_collator`, `icu_normalizer`) covers them, but engines still differ at the edges: V8 splits a katakana compound such as "ドラゴンクエスト" with its CJK dictionary where ICU4X keeps it whole. Record CJK, Thai and accented inputs, and list a difference you accept in `known-diffs.jsonl`.
- **Date parsing** (High): `Date.parse` and `new Date(string)` accept implementation-defined formats: V8 takes `Wed, 25 Nov 2026 10:00:00 GMT`, `May 1, 21` and `Wed Sep 1 2021 08:43:51 (Coordinated Universal Time)`, rolls `2026-02-30` over to 2 March, and reads a date-time without a zone in local time. No crate parses the same set. Port the formats the data really holds, and test them with a generator of date strings, not only the recorded cases: dates inside other encodings rarely come out of `record` or `fuzz`.
- **URL and encoding APIs** (Medium): `new URL` and `URLSearchParams` follow the WHATWG URL standard: the `url` crate does too (`host` with a default port dropped, IDNA to Punycode, `query_pairs` for `searchParams`). `atob` validates its input before decoding, `TextDecoder` replaces bad UTF-8 and drops a leading BOM, `btoa` takes Latin-1: port each exactly, and record malformed inputs.
- **State outside the arguments (globals, environment)** (Medium): A function that reads or changes a module, package or global variable, or reads the environment, does not depend on its arguments alone: a port owns a second copy of the variable (other code of the source module no longer sees its changes) and a recording holds this machine's value. `bridge` keeps such an export in the source language; port it together with the state, or pass the state in as a parameter.
