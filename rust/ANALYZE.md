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

## Whole app

Shape: **server**.

| Entry point | Kind | Found from |
| --- | --- | --- |
| od: `apps/daemon/bin/od.mjs` | cli | package.json `bin` |
| `apps/daemon/scripts/verify-amr-real-vela.mjs` | cli | `#!/usr/bin/env node` at apps/daemon/scripts/verify-amr-real-vela.mjs:1 |
| `apps/daemon/src/cli.ts` | cli | `#!/usr/bin/env node` at apps/daemon/src/cli.ts:1 |
| `apps/daemon/src/integrations/xai-oauth-server.ts` | server | `createServer(` at apps/daemon/src/integrations/xai-oauth-server.ts:180 |
| `apps/daemon/src/media/egress-proxy.ts` | server | `createServer(` at apps/daemon/src/media/egress-proxy.ts:86 |
| `apps/daemon/src/server.ts` | server | `express()` at apps/daemon/src/server.ts:3281 |
| `apps/web/sidecar/server.ts` | server | `.listen(` at apps/web/sidecar/server.ts:651 |
| `apps/web/src/hooks/useEventStream.ts` | server | `.listen(` at apps/web/src/hooks/useEventStream.ts:166 |
| `design-templates/hyperframes/scripts/animation-map.mjs` | cli | `#!/usr/bin/env node` at design-templates/hyperframes/scripts/animation-map.mjs:1 |
| `design-templates/hyperframes/scripts/contrast-report.mjs` | cli | `#!/usr/bin/env node` at design-templates/hyperframes/scripts/contrast-report.mjs:1 |
| `design-templates/last30days/scripts/lib/vendor/bird-search/bird-search.mjs` | cli | `#!/usr/bin/env node` at design-templates/last30days/scripts/lib/vendor/bird-search/bird-search.mjs:1 |
| `mocks/mock-agent.mjs` | cli | `#!/usr/bin/env node` at mocks/mock-agent.mjs:1 |
| `packages/metatool/src/cli.ts` | cli | `#!/usr/bin/env node` at packages/metatool/src/cli.ts:1 |
| `packages/sidecar/src/json-ipc.ts` | server | `.listen(` at packages/sidecar/src/json-ipc.ts:276 |
| `packages/sidecar/src/lifecycle-lock.ts` | server | `createServer(` at packages/sidecar/src/lifecycle-lock.ts:57 |
| `packages/sidecar/src/net.ts` | server | `.listen(` at packages/sidecar/src/net.ts:30 |
| `scripts/backfill-failed-runs-with-artifacts.ts` | cli | `#!/usr/bin/env node` at scripts/backfill-failed-runs-with-artifacts.ts:1 |
| `scripts/bake-community-pets.ts` | cli | `#!/usr/bin/env node` at scripts/bake-community-pets.ts:1 |
| `scripts/bake-html-ppt-examples.mjs` | cli | `#!/usr/bin/env node` at scripts/bake-html-ppt-examples.mjs:1 |
| `scripts/bake-plugin-previews.mjs` | cli | `#!/usr/bin/env node` at scripts/bake-plugin-previews.mjs:1 |
| `scripts/batch-design-system-test.ts` | cli | `#!/usr/bin/env node` at scripts/batch-design-system-test.ts:1 |
| `scripts/import-prompt-templates.mjs` | cli | `#!/usr/bin/env node` at scripts/import-prompt-templates.mjs:1 |
| `scripts/migrate-to-plugins/main.ts` | cli | `#!/usr/bin/env -S node` at scripts/migrate-to-plugins/main.ts:1 |
| `scripts/notebooklm-export-github.ts` | cli | `#!/usr/bin/env node` at scripts/notebooklm-export-github.ts:1 |
| `scripts/plugin-previews-diff.mjs` | cli | `#!/usr/bin/env node` at scripts/plugin-previews-diff.mjs:1 |
| `scripts/plugin-previews-gc.mjs` | cli | `#!/usr/bin/env node` at scripts/plugin-previews-gc.mjs:1 |
| `scripts/scaffold-html-ppt-skills.mjs` | cli | `#!/usr/bin/env node` at scripts/scaffold-html-ppt-skills.mjs:1 |
| `scripts/seed-curated-design-skills.ts` | cli | `#!/usr/bin/env node` at scripts/seed-curated-design-skills.ts:1 |
| `scripts/seed-test-projects.ts` | cli | `#!/usr/bin/env node` at scripts/seed-test-projects.ts:1 |
| `scripts/sync-community-pets.ts` | cli | `#!/usr/bin/env node` at scripts/sync-community-pets.ts:1 |
| `scripts/sync-design-systems.ts` | cli | `#!/usr/bin/env node` at scripts/sync-design-systems.ts:1 |
| `scripts/sync-hyperframes-skill.mjs` | cli | `#!/usr/bin/env node` at scripts/sync-hyperframes-skill.mjs:1 |
| `scripts/sync-litellm-models.ts` | cli | `#!/usr/bin/env node` at scripts/sync-litellm-models.ts:1 |
| `scripts/verify-media-models.mjs` | cli | `#!/usr/bin/env node` at scripts/verify-media-models.mjs:1 |
| `skills/web-clone/scripts/asset-harvest.mjs` | cli | `#!/usr/bin/env node` at skills/web-clone/scripts/asset-harvest.mjs:1 |
| `skills/web-clone/scripts/audit-clone.mjs` | cli | `#!/usr/bin/env node` at skills/web-clone/scripts/audit-clone.mjs:1 |
| `skills/web-clone/scripts/compare-recon.mjs` | cli | `#!/usr/bin/env node` at skills/web-clone/scripts/compare-recon.mjs:1 |
| `skills/web-clone/scripts/dna-scaffold.mjs` | cli | `#!/usr/bin/env node` at skills/web-clone/scripts/dna-scaffold.mjs:1 |
| `skills/web-clone/scripts/init-clone.mjs` | cli | `#!/usr/bin/env node` at skills/web-clone/scripts/init-clone.mjs:1 |
| `skills/web-clone/scripts/interaction-probe.mjs` | cli | `#!/usr/bin/env node` at skills/web-clone/scripts/interaction-probe.mjs:1 |
| `skills/web-clone/scripts/mirror-site.mjs` | cli | `#!/usr/bin/env node` at skills/web-clone/scripts/mirror-site.mjs:1 |
| `skills/web-clone/scripts/network-capture.mjs` | cli | `#!/usr/bin/env node` at skills/web-clone/scripts/network-capture.mjs:1 |
| `skills/web-clone/scripts/od-preview-rewrite.mjs` | cli | `#!/usr/bin/env node` at skills/web-clone/scripts/od-preview-rewrite.mjs:1 |
| `skills/web-clone/scripts/recon-site.mjs` | cli | `#!/usr/bin/env node` at skills/web-clone/scripts/recon-site.mjs:1 |
| `skills/web-clone/scripts/route-crawl.mjs` | cli | `#!/usr/bin/env node` at skills/web-clone/scripts/route-crawl.mjs:1 |
| `skills/web-clone/scripts/sourcemap-hunt.mjs` | cli | `#!/usr/bin/env node` at skills/web-clone/scripts/sourcemap-hunt.mjs:1 |
| `skills/web-clone/scripts/visual-diff.mjs` | cli | `#!/usr/bin/env node` at skills/web-clone/scripts/visual-diff.mjs:1 |
| `tools/dev/bin/tools-dev.mjs` | cli | `#!/usr/bin/env node` at tools/dev/bin/tools-dev.mjs:1 |
| `tools/pack/bin/tools-pack.mjs` | cli | `#!/usr/bin/env node` at tools/pack/bin/tools-pack.mjs:1 |
| `tools/release/bin/tools-release.mjs` | cli | `#!/usr/bin/env node` at tools/release/bin/tools-release.mjs:1 |
| `tools/serve/bin/tools-serve.mjs` | cli | `#!/usr/bin/env node` at tools/serve/bin/tools-serve.mjs:1 |
| `tools/serve/src/collab-cloud-fixture.ts` | server | `.listen(` at tools/serve/src/collab-cloud-fixture.ts:90 |
| `tools/serve/src/release-storage-fixture.ts` | server | `.listen(` at tools/serve/src/release-storage-fixture.ts:34 |
| `tools/serve/src/updater-fixture.ts` | server | `.listen(` at tools/serve/src/updater-fixture.ts:56 |

### Every dependency

| Dependency | Declared | Used by | Rust | Fit | Note |
| --- | --- | --- | --- | --- | --- |
| `jszip` | yes | 8 | ? | unknown |  |
| `electron` | no | 6 | ? | unknown |  |
| `remotion` | yes | 4 | ? | unknown |  |
| `@ffmpeg-installer/ffmpeg` | yes | 3 | ? | unknown |  |
| `@typescript/native` | no | 3 | ? | unknown |  |
| `motion` | yes | 3 | ? | unknown |  |
| `next` | yes | 3 | ? | unknown |  |
| `@electron/rebuild` | yes | 2 | ? | unknown |  |
| `@excalidraw/excalidraw` | yes | 2 | ? | unknown |  |
| `micromark` | yes | 2 | ? | unknown |  |
| `micromark-extension-gfm` | yes | 2 | ? | unknown |  |
| `tar` | yes | 2 | ? | unknown |  |
| `@anthropic-ai/sdk` | yes | 1 | ? | unknown |  |
| `@deepseek-ai/dsh-agent` | yes | 1 | ? | unknown |  |
| `@deepseek-ai/dsh-cmdline` | yes | 1 | ? | unknown |  |
| `@deepseek-ai/dsh-llm` | yes | 1 | ? | unknown |  |
| `@deepseek-ai/dsh-session` | yes | 1 | ? | unknown |  |
| `@lexical/react` | yes | 1 | ? | unknown |  |
| `@lexical/utils` | yes | 1 | ? | unknown |  |
| `@modelcontextprotocol/sdk` | yes | 1 | ? | unknown |  |
| `@opentelemetry/api` | yes | 1 | ? | unknown |  |
| `@steipete/sweet-cookie` | no | 1 | ? | unknown |  |
| `@xterm/addon-fit` | yes | 1 | ? | unknown |  |
| `@xterm/xterm` | yes | 1 | ? | unknown |  |
| `blake3-wasm` | yes | 1 | ? | unknown |  |
| `dompurify` | yes | 1 | ? | unknown |  |
| `htmlparser2` | yes | 1 | ? | unknown |  |
| `jspdf` | yes | 1 | ? | unknown |  |
| `kiwi-schema` | yes | 1 | ? | unknown |  |
| `lexical` | yes | 1 | ? | unknown |  |
| `node-pty` | yes | 1 | ? | unknown |  |
| `pdf-lib` | yes | 1 | ? | unknown |  |
| `postcss` | yes | 1 | ? | unknown |  |
| `posthog-js` | yes | 1 | ? | unknown |  |
| `posthog-node` | yes | 1 | ? | unknown |  |
| `pptxgenjs` | yes | 1 | ? | unknown |  |
| `prom-client` | yes | 1 | ? | unknown |  |
| `resedit` | yes | 1 | ? | unknown |  |
| `shiki` | yes | 1 | ? | unknown |  |
| `thinking-orbs` | yes | 1 | ? | unknown |  |
| `three` | yes | 1 | ? | unknown |  |
| `@deepseek-ai/cordis` | yes | 0 | ? | unknown |  |
| `@deepseek-ai/cordis-plugin-loader` | yes | 0 | ? | unknown |  |
| `@deepseek-ai/dsh-agent-default-model` | yes | 0 | ? | unknown |  |
| `@deepseek-ai/dsh-invariants` | yes | 0 | ? | unknown |  |
| `@electron/notarize` | yes | 0 | ? | unknown |  |
| `@formkit/auto-animate` | yes | 0 | ? | unknown |  |
| `@powerformer/vela-cli` | yes | 0 | ? | unknown |  |
| `electron-builder` | yes | 0 | ? | unknown |  |
| `gsap` | yes | 0 | ? | unknown |  |
| `hyperframes` | yes | 0 | ? | unknown |  |
| `lucide-react` | yes | 0 | ? | unknown |  |
| `openai` | yes | 0 | ? | unknown |  |
| `parse5` | yes | 0 | ? | unknown |  |
| `react` | yes | 0 | ? | unknown |  |
| `react-dom` | yes | 0 | ? | unknown |  |
| `zod` | yes | 8 | serde, garde | partial | Schemas become types plus validation; error messages will differ. |
| `cheerio` | yes | 7 | scraper | partial |  |
| `cac` (also `commander`) | yes | 5 | clap | partial | clap is strict; minimist and yargs accept what clap rejects: record the argument shapes your CLI really gets. |
| `express` | yes | 3 | axum | partial | Middleware ports by hand. |
| `yaml` | yes | 3 | saphyr, serde_yaml_ng | partial | Parsing is covered. No crate rewrites YAML while keeping comments and layout. |
| `multer` | yes | 1 | multer | partial | parses multipart bodies (axum's Multipart wraps it); storing the files is up to the handler |
| `playwright` (also `puppeteer-core`) | yes | 1 | chromiumoxide | partial | drives Chrome over CDP; the page API differs |
| `better-sqlite3` | yes | 6 | rusqlite | good |  |
| `undici` | yes | 4 | reqwest | good |  |
| `@babel/parser` (also `acorn`) | yes | 1 | oxc | good | oxc-parser is already a binding of the Rust crate. |
| `chokidar` | yes | 1 | notify | good |  |
| `sharp` | yes | 1 | image | good |  |

### Pieces, in port order

- wave 0: `apps/closure/src/fixture.ts` (7 lines)
- wave 0: `apps/closure/src/index.ts` (62 lines)
- wave 0: `apps/daemon/bin/` (12 lines)
- wave 0: `apps/daemon/scripts/` (71 lines)
- wave 0: `apps/daemon/src/agent-protocol/core/` (251 lines)
- wave 0: `apps/daemon/src/agent-protocol/dsh-profile/` (770 lines)
- wave 0: `apps/daemon/src/amr-stderr-filter.ts` (62 lines)
- wave 0: `apps/daemon/src/api-token-auth.ts` (48 lines)
- wave 0: `apps/daemon/src/app-version.ts` (138 lines)
- wave 0: `apps/daemon/src/artifact-focus-marker.ts` (194 lines)
- wave 0: `apps/daemon/src/automation-templates.ts` (319 lines)
- wave 0: `apps/daemon/src/automations/` (58 lines)
- wave 0: `apps/daemon/src/browser-sessions.ts` (167 lines)
- wave 0: `apps/daemon/src/browser/` (174 lines)
- wave 0: `apps/daemon/src/cli-help/` (53 lines)
- wave 0: `apps/daemon/src/codex-archived-rollout-index.ts` (45 lines)
- wave 0: `apps/daemon/src/codex-pets.ts` (188 lines)
- wave 0: `apps/daemon/src/constants.ts` (1 line)
- wave 0: `apps/daemon/src/conversation-fork-title.ts` (34 lines)
- wave 0: `apps/daemon/src/craft.ts` (73 lines)
- wave 0: `apps/daemon/src/cwd-aliases.ts` (117 lines)
- wave 0: `apps/daemon/src/daemon-url.ts` (131 lines)
- wave 0: `apps/daemon/src/desktop-auth.ts` (92 lines)
- wave 0: `apps/daemon/src/diagnostics-client-evidence.ts` (67 lines)
- wave 0: `apps/daemon/src/export-cli-request.ts` (53 lines)
- wave 0: `apps/daemon/src/export-cli-routing.ts` (6 lines)
- wave 0: `apps/daemon/src/genui/` (510 lines)
- wave 0: `apps/daemon/src/github-install-source.ts` (54 lines)
- wave 0: `apps/daemon/src/home-expansion.ts` (17 lines)
- wave 0: `apps/daemon/src/inline-assets.ts` (238 lines)
- wave 0: `apps/daemon/src/installation.ts` (143 lines)
- wave 0: `apps/daemon/src/library-store.ts` (566 lines)
- wave 0: `apps/daemon/src/linked-dirs.ts` (58 lines)
- wave 0: `apps/daemon/src/lint-artifact.ts` (566 lines)
- wave 0: `apps/daemon/src/logging/` (49 lines)
- wave 0: `apps/daemon/src/mcp-agent-install.ts` (402 lines)
- wave 0: `apps/daemon/src/mcp-apps/` (521 lines)
- wave 0: `apps/daemon/src/mcp-config.ts` (1078 lines)
- wave 0: `apps/daemon/src/mcp-install-info.ts` (68 lines)
- wave 0: `apps/daemon/src/mcp-live-artifacts-server.ts` (244 lines)
- wave 0: `apps/daemon/src/mcp-oauth.ts` (436 lines)
- wave 0: `apps/daemon/src/mcp-observability.ts` (293 lines)
- wave 0: `apps/daemon/src/mcp-tokens.ts` (192 lines)
- wave 0: `apps/daemon/src/mcp-workspace-context.ts` (91 lines)
- wave 0: `apps/daemon/src/media-adapters/` (368 lines)
- wave 0: `apps/daemon/src/native-folder-dialog.ts` (65 lines)
- wave 0: `apps/daemon/src/next-step-marker.ts` (167 lines)
- wave 0: `apps/daemon/src/orbit-agent-summary.ts` (33 lines)
- wave 0: `apps/daemon/src/origin-validation.ts` (222 lines)
- wave 0: `apps/daemon/src/panel-grammar-strip.ts` (43 lines)
- wave 0: `apps/daemon/src/project-ignored-dirs.ts` (36 lines)
- wave 0: `apps/daemon/src/project-root.ts` (21 lines)
- wave 0: `apps/daemon/src/projects/` (8 lines)
- wave 0: `apps/daemon/src/public-asset-fetch.ts` (111 lines)
- wave 0: `apps/daemon/src/qa/` (379 lines)
- wave 0: `apps/daemon/src/question-form-detect.ts` (9 lines)
- wave 0: `apps/daemon/src/redact.ts` (132 lines)
- wave 0: `apps/daemon/src/registry/` (609 lines)
- wave 0: `apps/daemon/src/role-marker-guard.ts` (69 lines)
- wave 0: `apps/daemon/src/route-registration-guard.ts` (42 lines)
- wave 0: `apps/daemon/src/routines.ts` (590 lines)
- wave 0: `apps/daemon/src/run-result.ts` (26 lines)
- wave 0: `apps/daemon/src/run-retry-policy.ts` (239 lines)
- wave 0: `apps/daemon/src/skill-catalog-scope.ts` (35 lines)
- wave 0: `apps/daemon/src/static-spa.ts` (29 lines)
- wave 0: `apps/daemon/src/title-marker.ts` (93 lines)
- wave 0: `apps/daemon/src/tool-loop-guard.ts` (221 lines)
- wave 0: `apps/daemon/src/tool-tokens.ts` (251 lines)
- wave 0: `apps/daemon/src/tools-connectors-cli.ts` (2622 lines)
- wave 0: `apps/daemon/src/tools-deliverable-syntax-cli.ts` (136 lines)
- wave 0: `apps/daemon/src/tools-design-systems-cli.ts` (140 lines)
- wave 0: `apps/daemon/src/tools-live-artifacts-cli.ts` (278 lines)
- wave 0: `apps/daemon/src/user-facing-agent-label.ts` (13 lines)
- wave 0: `apps/daemon/src/workspace-contract.ts` (120 lines)
- wave 0: `apps/desktop/src/main/`, `apps/desktop/src/main/updater/`, tangled: one piece (13684 lines)
- wave 0: `apps/packaged/src/config.ts` (206 lines)
- wave 0: `apps/packaged/src/errors.ts` (8 lines)
- wave 0: `apps/packaged/src/obsolete-installed-outer.ts` (179 lines)
- wave 0: `apps/packaged/src/prewarm.ts` (200 lines)
- wave 0: `apps/packaged/src/protocol.ts` (309 lines)
- wave 0: `apps/packaged/src/share-viewer.ts` (14 lines)
- wave 0: `apps/packaged/src/startup-telemetry.ts` (473 lines)
- wave 0: `apps/packaged/src/window-title.ts` (12 lines)
- wave 0: `apps/packaged/src/windows-lifecycle.ts` (59 lines)
- wave 0: `apps/packaged/src/workspace-team.ts` (22 lines)
- wave 0: `apps/web/public/` (31 lines)
- wave 0: `apps/web/sidecar/` (1007 lines)
- wave 0: `apps/web/src/components/home-hero/pixel-scan/` (452 lines)
- wave 0: `apps/web/src/components/share-to-community/` (24 lines)
- wave 0: `apps/web/src/components/use-everywhere/` (551 lines)
- wave 0: `apps/web/src/design-system-auto-prompt.ts` (5 lines)
- wave 0: `apps/web/src/edit-mode/` (2101 lines)
- wave 0: `apps/web/src/features/` (1 line)
- wave 0: `apps/web/src/first-party-external-link.ts` (11 lines)
- wave 0: `apps/web/src/message-center-client.ts` (122 lines)
- wave 0: `apps/web/src/motion.ts` (85 lines)
- wave 0: `apps/web/src/quickSwitcherRecents.ts` (23 lines)
- wave 0: `apps/web/src/types.ts` (482 lines)
- wave 0: `clipper/` (4807 lines)
- wave 0: `design-templates/html-ppt-zhangzara-creative-mode/assets/` (467 lines)
- wave 0: `design-templates/html-ppt-zhangzara-editorial-tri-tone/assets/` (467 lines)
- wave 0: `design-templates/html-ppt-zhangzara-neo-grid-bold/assets/` (467 lines)
- wave 0: `design-templates/html-ppt-zhangzara-peoples-platform/assets/` (467 lines)
- wave 0: `design-templates/html-ppt-zhangzara-pin-and-paper/assets/` (467 lines)
- wave 0: `design-templates/html-ppt-zhangzara-pink-script/assets/` (467 lines)
- wave 0: `design-templates/html-ppt-zhangzara-soft-editorial/assets/` (467 lines)
- wave 0: `design-templates/html-ppt-zhangzara-stencil-tablet/assets/` (467 lines)
- wave 0: `design-templates/html-ppt/assets/` (773 lines)
- wave 0: `design-templates/html-ppt/assets/animations/` (81 lines)
- wave 0: `design-templates/html-ppt/assets/animations/fx/` (979 lines)
- wave 0: `design-templates/hyperframes/scripts/` (1007 lines)
- wave 0: `design-templates/last30days/scripts/lib/vendor/bird-search/lib/` (1804 lines)
- wave 0: `design-templates/open-design-landing/` (233 lines)
- wave 0: `docs/design/chat-mirror/` (1217 lines)
- wave 0: `figma-plugin/` (227 lines)
- wave 0: `mocks/lib/` (878 lines)
- wave 0: `mocks/scripts/lib/` (77 lines)
- wave 0: `packages/agui-adapter/src/types.ts` (57 lines)
- wave 0: `packages/components/src/class-names.ts` (3 lines)
- wave 0: `packages/components/src/modal-stack.ts` (81 lines)
- wave 0: `packages/contracts/src/amr-endpoint-binding.ts` (57 lines)
- wave 0: `packages/contracts/src/comment-target-title.ts` (49 lines)
- wave 0: `packages/contracts/src/common.ts` (25 lines)
- wave 0: `packages/contracts/src/critique.ts` (267 lines)
- wave 0: `packages/contracts/src/design-systems/` (690 lines)
- wave 0: `packages/contracts/src/execution-profile.ts` (6 lines)
- wave 0: `packages/contracts/src/runtime/` (2441 lines)
- wave 0: `packages/contracts/src/settings-nav.ts` (11 lines)
- wave 0: `packages/contracts/src/tasks.ts` (18 lines)
- wave 0: `packages/contracts/src/touchpoint-component-v2.ts` (673 lines)
- wave 0: `packages/diagnostics/src/contract.ts` (3 lines)
- wave 0: `packages/diagnostics/src/redaction.ts` (48 lines)
- wave 0: `packages/download/src/constants.ts` (12 lines)
- wave 0: `packages/download/src/errors.ts` (23 lines)
- wave 0: `packages/download/src/fs-io.ts` (43 lines)
- wave 0: `packages/download/src/types.ts` (69 lines)
- wave 0: `packages/dsh-runtime/clean.ts` (5 lines)
- wave 0: `packages/dsh-runtime/src/invariant.ts` (8 lines)
- wave 0: `packages/dsh-runtime/src/protocol.ts` (90 lines)
- wave 0: `packages/dsh-runtime/src/startup.ts` (34 lines)
- wave 0: `packages/host/src/protocol.ts` (346 lines)
- wave 0: `packages/launcher-proto/src/artifact.ts`, `packages/launcher-proto/src/host.ts`, `packages/launcher-proto/src/index.ts`, tangled: one piece (718 lines)
- wave 0: `packages/launcher/src/artifact.ts` (50 lines)
- wave 0: `packages/launcher/src/platform.ts` (10 lines)
- wave 0: `packages/launcher/src/types.ts` (24 lines)
- wave 0: `packages/metatool/src/index.ts` (157 lines)
- wave 0: `packages/platform/src/command.ts` (44 lines)
- wave 0: `packages/platform/src/fs.ts` (92 lines)
- wave 0: `packages/platform/src/http.ts` (22 lines)
- wave 0: `packages/platform/src/proxy-env.ts` (322 lines)
- wave 0: `packages/platform/src/toolchain.ts` (167 lines)
- wave 0: `packages/plugin-runtime/src/digest.ts` (27 lines)
- wave 0: `packages/plugin-runtime/src/merge.ts` (78 lines)
- wave 0: `packages/plugin-runtime/src/parsers/` (274 lines)
- wave 0: `packages/plugin-runtime/src/resolve.ts` (123 lines)
- wave 0: `packages/plugin-runtime/src/strategy-package.ts` (91 lines)
- wave 0: `packages/plugin-runtime/src/validate.ts` (72 lines)
- wave 0: `packages/registry-protocol/src/schemas.ts` (147 lines)
- wave 0: `packages/release/src/index.ts` (190 lines)
- wave 0: `packages/sidecar-proto/src/index.ts` (920 lines)
- wave 0: `packages/sidecar/src/ipc-path.ts` (13 lines)
- wave 0: `packages/sidecar/src/json-file.ts` (22 lines)
- wave 0: `packages/sidecar/src/net.ts` (18 lines)
- wave 0: `packages/sidecar/src/stamp.ts` (147 lines)
- wave 0: `packages/sidecar/src/supervisor-exit.ts` (13 lines)
- wave 0: `packages/sidecar/src/types.ts` (98 lines)
- wave 0: `packages/standalone/src/feedback.ts` (54 lines)
- wave 0: `packages/standalone/src/maintenance.ts` (61 lines)
- wave 0: `packages/standalone/src/protocol.ts` (367 lines)
- wave 0: `packages/standalone/src/state-machine.ts` (197 lines)
- wave 0: `scripts/lib/typescript/` (109 lines)
- wave 0: `scripts/migrate-to-plugins/` (909 lines)
- wave 0: `scripts/motion-templates/` (352 lines)
- wave 0: `shells/terminal/runtime/` (1366 lines)
- wave 0: `skills/chat-motion-overlay/assets/remotion-template/src/chatSpec.ts` (17 lines)
- wave 0: `skills/oil-motion/assets/` (958 lines)
- wave 0: `skills/web-clone/scripts/lib/` (646 lines)
- wave 0: `tools/dev/src/cli-args.ts` (39 lines)
- wave 0: `tools/dev/src/config.ts` (175 lines)
- wave 0: `tools/dev/src/data-root.ts` (15 lines)
- wave 0: `tools/dev/src/desktop-auth-gate.ts` (36 lines)
- wave 0: `tools/dev/src/diagnostics.ts` (114 lines)
- wave 0: `tools/dev/src/local-env.ts` (165 lines)
- wave 0: `tools/dev/src/sidecar-client.ts` (98 lines)
- wave 0: `tools/dev/src/vela-runtime.ts` (33 lines)
- wave 0: `tools/pack/resources/` (948 lines)
- wave 0: `tools/pack/resources/mac/` (164 lines)
- wave 0: `tools/pack/src/cache/` (535 lines)
- wave 0: `tools/pack/src/config/` (451 lines)
- wave 0: `tools/pack/src/node-pty-runtime.ts` (103 lines)
- wave 0: `tools/pack/src/package-source-hash.ts` (36 lines)
- wave 0: `tools/pack/src/prebundle-runtime-dependencies.ts` (7 lines)
- wave 0: `tools/pack/src/resources/` (263 lines)
- wave 0: `tools/pack/src/vela-cli.ts` (340 lines)
- wave 0: `tools/release/src/catalog/`, `tools/release/src/release-note/`, `tools/release/src/storage/`, tangled: one piece (5627 lines)
- wave 0: `tools/release/src/metadata/` (911 lines)
- wave 0: `tools/release/src/notifications/` (1354 lines)
- wave 0: `tools/release/src/report/` (256 lines)
- wave 0: `tools/serve/src/collab-cloud-fixture.ts` (289 lines)
- wave 0: `tools/serve/src/release-storage-fixture.ts` (138 lines)
- wave 0: `tools/serve/src/updater-fixture.ts` (346 lines)
- wave 1: `apps/daemon/src/agent-protocol/pi-rpc/` (503 lines)
- wave 1: `apps/daemon/src/claude-diagnostics.ts` (222 lines)
- wave 1: `apps/daemon/src/codex-rollout-usage.ts` (123 lines)
- wave 1: `apps/daemon/src/community-pets-sync.ts` (259 lines)
- wave 1: `apps/daemon/src/daemon-paths.ts` (141 lines)
- wave 1: `apps/daemon/src/handoff-cli.ts` (167 lines)
- wave 1: `apps/daemon/src/library-tokens.ts` (105 lines)
- wave 1: `apps/daemon/src/library.ts` (342 lines)
- wave 1: `apps/daemon/src/mcp-bootstrap.ts` (292 lines)
- wave 1: `apps/daemon/src/mcp-brief.ts` (633 lines)
- wave 1: `apps/daemon/src/sandbox-mode.ts` (175 lines)
- wave 1: `apps/daemon/src/telemetry-environment.ts` (18 lines)
- wave 1: `apps/packaged/src/paths.ts` (105 lines)
- wave 1: `apps/web/src/i18n/locales/` (107250 lines)
- wave 1: `apps/web/src/produced-files.ts` (8 lines)
- wave 1: `design-systems/_schema/` (337 lines)
- wave 1: `design-templates/last30days/scripts/lib/vendor/bird-search/bird-search.mjs` (115 lines)
- wave 1: `design-templates/open-design-landing-deck/` (68 lines)
- wave 1: `design-templates/open-design-landing/scripts/` (1107 lines)
- wave 1: `mocks/` (122 lines)
- wave 1: `packages/agui-adapter/src/encode.ts` (181 lines)
- wave 1: `packages/contracts/src/agent-tools/` (109 lines)
- wave 1: `packages/contracts/src/analytics/`, `packages/contracts/src/analytics/events/`, `packages/contracts/src/api/`, `packages/contracts/src/artifacts/`, `packages/contracts/src/errors.ts`, `packages/contracts/src/plugins/`, tangled: one piece (16597 lines)
- wave 1: `packages/diagnostics/src/sources.ts` (161 lines)
- wave 1: `packages/download/src/store.ts` (79 lines)
- wave 1: `packages/download/src/target.ts` (90 lines)
- wave 1: `packages/dsh-runtime/src/index.ts` (453 lines)
- wave 1: `packages/host/src/detection.ts` (74 lines)
- wave 1: `packages/host/src/normalize.ts` (93 lines)
- wave 1: `packages/launcher/src/lifecycle.ts` (366 lines)
- wave 1: `packages/launcher/src/platforms/macos/` (291 lines)
- wave 1: `packages/metatool/src/cli.ts` (16 lines)
- wave 1: `packages/platform/src/process.ts` (626 lines)
- wave 1: `packages/plugin-runtime/src/adapters/` (234 lines)
- wave 1: `packages/plugin-runtime/src/pipeline-fallback.ts` (28 lines)
- wave 1: `packages/registry-protocol/src/backend.ts` (29 lines)
- wave 1: `packages/sidecar/src/adopted-supervisor.ts` (13 lines)
- wave 1: `packages/sidecar/src/json-ipc.ts` (333 lines)
- wave 1: `packages/sidecar/src/lifecycle-lock.ts` (69 lines)
- wave 1: `packages/sidecar/src/paths.ts` (148 lines)
- wave 1: `packages/sidecar/src/port.ts` (60 lines)
- wave 1: `packages/sidecar/src/process-tree.ts` (60 lines)
- wave 1: `packages/standalone/src/blob.ts` (215 lines)
- wave 1: `scripts/lib/guard/` (179 lines)
- wave 1: `skills/web-clone/scripts/` (2547 lines)
- wave 1: `tools/dev/bin/` (9 lines)
- wave 1: `tools/dev/src/shared-ports.ts` (63 lines)
- wave 1: `tools/pack/bin/` (9 lines)
- wave 1: `tools/pack/src/dom-to-pptx-resource.ts` (8 lines)
- wave 1: `tools/pack/src/launcher/` (244 lines)
- wave 1: `tools/pack/src/updates/` (99 lines)
- wave 1: `tools/pack/src/versioning/` (23 lines)
- wave 1: `tools/release/bin/` (9 lines)
- wave 1: `tools/release/src/index.ts` (124 lines)
- wave 1: `tools/serve/bin/` (9 lines)
- wave 1: `tools/serve/src/index.ts` (130 lines)
- wave 2: `apps/daemon/src/agent-companion-setup.ts`, `apps/daemon/src/agent-protocol/`, `apps/daemon/src/agent-protocol/acp/`, `apps/daemon/src/agents.ts`, `apps/daemon/src/analytics.ts`, `apps/daemon/src/app-config.ts`, `apps/daemon/src/artifacts/`, `apps/daemon/src/automation-ingestions.ts`, `apps/daemon/src/automation-proposals.ts`, `apps/daemon/src/brands/`, `apps/daemon/src/brands/engine/`, `apps/daemon/src/brands/engine/artifacts/`, `apps/daemon/src/byok-tools.ts`, `apps/daemon/src/chat-artifacts/`, `apps/daemon/src/codex-config-normalize.ts`, `apps/daemon/src/collab/`, `apps/daemon/src/connectionTest.ts`, `apps/daemon/src/connectors/`, `apps/daemon/src/copilot-stream.ts`, `apps/daemon/src/critique/`, `apps/daemon/src/critique/parsers/`, `apps/daemon/src/db.ts`, `apps/daemon/src/deploy.ts`, `apps/daemon/src/deploy/`, `apps/daemon/src/design-systems/`, `apps/daemon/src/http/`, `apps/daemon/src/integrations/`, `apps/daemon/src/langfuse-bridge.ts`, `apps/daemon/src/langfuse-trace.ts`, `apps/daemon/src/library-install.ts`, `apps/daemon/src/library-sync.ts`, `apps/daemon/src/live-artifacts/`, `apps/daemon/src/media/`, `apps/daemon/src/memory-connectors.ts`, `apps/daemon/src/memory-extractions.ts`, `apps/daemon/src/memory-llm.ts`, `apps/daemon/src/memory-rules.ts`, `apps/daemon/src/memory-verify.ts`, `apps/daemon/src/memory.ts`, `apps/daemon/src/metrics/`, `apps/daemon/src/migration/`, `apps/daemon/src/observability/`, `apps/daemon/src/plugins/`, `apps/daemon/src/plugins/atoms/`, `apps/daemon/src/project-design-token-suggestions.ts`, `apps/daemon/src/project-file-versions.ts`, `apps/daemon/src/project-locations.ts`, `apps/daemon/src/projects.ts`, `apps/daemon/src/prompt-telemetry.ts`, `apps/daemon/src/prompts/`, `apps/daemon/src/reasoning-egress.ts`, `apps/daemon/src/routes/`, `apps/daemon/src/routes/project/`, `apps/daemon/src/run-analytics-observability.ts`, `apps/daemon/src/run-artifact-fs.ts`, `apps/daemon/src/run-deliverable-validation.ts`, `apps/daemon/src/run-diagnostics.ts`, `apps/daemon/src/run-failure-classification.ts`, `apps/daemon/src/run-lifecycle-tracer.ts`, `apps/daemon/src/run-tool-bundle.ts`, `apps/daemon/src/runtimes/`, `apps/daemon/src/runtimes/defs/`, `apps/daemon/src/server-context.ts`, `apps/daemon/src/services/`, `apps/daemon/src/skills.ts`, `apps/daemon/src/skills/`, `apps/daemon/src/storage/`, `apps/daemon/src/strategies/`, `apps/daemon/src/strategies/od-next/`, `apps/daemon/src/terminals.ts`, `apps/daemon/src/tools/`, `apps/daemon/src/trace-object-manifest.ts`, tangled: one piece (190964 lines)
- wave 2: `apps/daemon/src/mcp-managed-registration.ts` (52 lines)
- wave 2: `apps/packaged/src/launch.ts` (156 lines)
- wave 2: `apps/packaged/src/launcher-after-quit.ts` (318 lines)
- wave 2: `apps/packaged/src/launcher-runtime.ts` (630 lines)
- wave 2: `apps/packaged/src/logging.ts` (195 lines)
- wave 2: `apps/packaged/src/sidecars.ts` (852 lines)
- wave 2: `apps/web/src/onboarding/` (348 lines)
- wave 2: `design-templates/open-design-landing-deck/scripts/` (909 lines)
- wave 2: `packages/agui-adapter/src/index.ts` (2 lines)
- wave 2: `packages/components/src/index.ts` (16 lines)
- wave 2: `packages/contracts/src/observability/` (1165 lines)
- wave 2: `packages/contracts/src/prompts/` (4281 lines)
- wave 2: `packages/contracts/src/sse/` (317 lines)
- wave 2: `packages/diagnostics/src/agent-logs.ts` (117 lines)
- wave 2: `packages/diagnostics/src/automatic.ts` (148 lines)
- wave 2: `packages/diagnostics/src/manifest.ts` (87 lines)
- wave 2: `packages/download/src/lock.ts` (81 lines)
- wave 2: `packages/download/src/manifest.ts` (93 lines)
- wave 2: `packages/download/src/prune.ts` (44 lines)
- wave 2: `packages/download/src/registry.ts` (48 lines)
- wave 2: `packages/host/src/actions.ts` (275 lines)
- wave 2: `packages/launcher/src/index.ts` (15 lines)
- wave 2: `packages/platform/src/index.ts` (60 lines)
- wave 2: `packages/plugin-runtime/src/index.ts` (11 lines)
- wave 2: `packages/registry-protocol/src/index.ts` (2 lines)
- wave 2: `packages/sidecar/src/bootstrap.ts` (63 lines)
- wave 2: `packages/sidecar/src/client.ts` (371 lines)
- wave 2: `packages/sidecar/src/process-retirement.ts` (103 lines)
- wave 2: `packages/standalone/src/store.ts` (326 lines)
- wave 2: `skills/chat-motion-overlay/assets/remotion-template/src/index.ts` (3 lines)
- wave 2: `tools/dev/src/index.ts` (1105 lines)
- wave 2: `tools/pack/src/mac/`, `tools/pack/src/web-sourcemaps.ts`, `tools/pack/src/workspace-build.ts`, tangled: one piece (2622 lines)
- wave 3: `apps/daemon/src/agent-protocol/codex-app-server/` (1122 lines)
- wave 3: `apps/daemon/src/agent-session-resume.ts` (320 lines)
- wave 3: `apps/daemon/src/automation-routine-evolution.ts` (108 lines)
- wave 3: `apps/daemon/src/brand-routes.ts` (821 lines)
- wave 3: `apps/daemon/src/codex-cli.ts` (150 lines)
- wave 3: `apps/daemon/src/deck-export.ts` (173 lines)
- wave 3: `apps/daemon/src/diagnostics-export.ts` (401 lines)
- wave 3: `apps/daemon/src/document-preview.ts` (284 lines)
- wave 3: `apps/daemon/src/figma/` (564 lines)
- wave 3: `apps/daemon/src/mcp.ts` (3216 lines)
- wave 3: `apps/daemon/src/memory-cleanup.ts` (76 lines)
- wave 3: `apps/daemon/src/orbit.ts` (553 lines)
- wave 3: `apps/daemon/src/pdf-export.ts` (99 lines)
- wave 3: `apps/daemon/src/project-watchers.ts` (159 lines)
- wave 3: `apps/daemon/src/research/` (231 lines)
- wave 3: `apps/daemon/src/resource-cli.ts` (13 lines)
- wave 3: `apps/daemon/src/routes/plugins/` (1549 lines)
- wave 3: `apps/daemon/src/run-html-version-snapshots.ts` (120 lines)
- wave 3: `apps/daemon/src/transcript-export.ts` (381 lines)
- wave 3: `apps/packaged/src/download-attribution.ts` (190 lines)
- wave 3: `apps/packaged/src/headless-runtime.ts` (266 lines)
- wave 3: `apps/packaged/src/payload-desktop-launch.ts` (73 lines)
- wave 3: `apps/web/src/api-attachment-context.ts` (235 lines)
- wave 3: `apps/web/src/artifacts/` (2085 lines)
- wave 3: `apps/web/src/comments.ts` (564 lines)
- wave 3: `apps/web/src/comments/` (345 lines)
- wave 3: `apps/web/src/components/Theater/state/` (425 lines)
- wave 3: `apps/web/src/runtime/chat/` (3482 lines)
- wave 3: `apps/web/src/state/` (4753 lines)
- wave 3: `packages/contracts/src/examples.ts` (304 lines)
- wave 3: `packages/diagnostics/src/zip.ts` (55 lines)
- wave 3: `packages/download/src/remove.ts` (52 lines)
- wave 3: `packages/download/src/transfer.ts` (191 lines)
- wave 3: `packages/host/src/index.ts` (98 lines)
- wave 3: `packages/sidecar/src/generation.ts` (334 lines)
- wave 3: `packages/sidecar/src/supervisor.ts` (184 lines)
- wave 3: `packages/standalone/src/bootloader-handoff.ts` (301 lines)
- wave 3: `packages/standalone/src/garbage.ts` (66 lines)
- wave 3: `scripts/` (12796 lines)
- wave 3: `tools/pack/src/linux.ts` (1106 lines)
- wave 3: `tools/pack/src/win/` (5574 lines)
- wave 4: `apps/daemon/src/artifacts-cli.ts` (139 lines)
- wave 4: `apps/daemon/src/design/` (1128 lines)
- wave 4: `apps/daemon/src/import-export-routes.ts` (1891 lines)
- wave 4: `apps/daemon/src/mcp-routes.ts` (408 lines)
- wave 4: `apps/daemon/src/native-session-recovery.ts` (180 lines)
- wave 4: `apps/packaged/src/headless.ts` (116 lines)
- wave 4: `apps/packaged/src/managed-headless.ts` (117 lines)
- wave 4: `packages/contracts/src/index.ts` (124 lines)
- wave 4: `packages/diagnostics/src/index.ts` (43 lines)
- wave 4: `packages/download/src/run.ts` (126 lines)
- wave 4: `packages/host/src/testing.ts` (150 lines)
- wave 4: `packages/sidecar/src/operations.ts` (543 lines)
- wave 4: `packages/standalone/src/launcher.ts`, `packages/standalone/src/shell-update.ts`, tangled: one piece (365 lines)
- wave 4: `tools/pack/src/index.ts` (256 lines)
- wave 5: `apps/daemon/src/route-context-contract.ts` (55 lines)
- wave 5: `apps/packaged/src/index.ts` (511 lines)
- wave 5: `packages/download/src/managed-download.ts` (38 lines)
- wave 5: `packages/sidecar/src/index.ts` (80 lines)
- wave 5: `packages/standalone/src/shared-lifecycle.ts` (270 lines)
- wave 5: `packages/standalone/src/update.ts` (143 lines)
- wave 6: `apps/daemon/src/daemon-startup.ts`, `apps/daemon/src/server.ts`, tangled: one piece (15439 lines)
- wave 6: `packages/download/src/copy.ts` (93 lines)
- wave 6: `packages/standalone/src/index.ts` (12 lines)
- wave 7: `apps/daemon/src/cli.ts` (11715 lines)
- wave 7: `apps/daemon/src/sidecar/` (799 lines)
- wave 7: `packages/download/src/index.ts` (20 lines)

### Decisions for the user

**D1** (shape): The app is a server, entered through od (apps/daemon/bin/od.mjs), apps/daemon/scripts/verify-amr-real-vela.mjs, apps/daemon/src/cli.ts, apps/daemon/src/integrations/xai-oauth-server.ts, apps/daemon/src/media/egress-proxy.ts, apps/daemon/src/server.ts, apps/web/sidecar/server.ts, apps/web/src/hooks/useEventStream.ts, design-templates/hyperframes/scripts/animation-map.mjs, design-templates/hyperframes/scripts/contrast-report.mjs, design-templates/last30days/scripts/lib/vendor/bird-search/bird-search.mjs, mocks/mock-agent.mjs, packages/metatool/src/cli.ts, packages/sidecar/src/json-ipc.ts, packages/sidecar/src/lifecycle-lock.ts, packages/sidecar/src/net.ts, scripts/backfill-failed-runs-with-artifacts.ts, scripts/bake-community-pets.ts, scripts/bake-html-ppt-examples.mjs, scripts/bake-plugin-previews.mjs, scripts/batch-design-system-test.ts, scripts/import-prompt-templates.mjs, scripts/migrate-to-plugins/main.ts, scripts/notebooklm-export-github.ts, scripts/plugin-previews-diff.mjs, scripts/plugin-previews-gc.mjs, scripts/scaffold-html-ppt-skills.mjs, scripts/seed-curated-design-skills.ts, scripts/seed-test-projects.ts, scripts/sync-community-pets.ts, scripts/sync-design-systems.ts, scripts/sync-hyperframes-skill.mjs, scripts/sync-litellm-models.ts, scripts/verify-media-models.mjs, skills/web-clone/scripts/asset-harvest.mjs, skills/web-clone/scripts/audit-clone.mjs, skills/web-clone/scripts/compare-recon.mjs, skills/web-clone/scripts/dna-scaffold.mjs, skills/web-clone/scripts/init-clone.mjs, skills/web-clone/scripts/interaction-probe.mjs, skills/web-clone/scripts/mirror-site.mjs, skills/web-clone/scripts/network-capture.mjs, skills/web-clone/scripts/od-preview-rewrite.mjs, skills/web-clone/scripts/recon-site.mjs, skills/web-clone/scripts/route-crawl.mjs, skills/web-clone/scripts/sourcemap-hunt.mjs, skills/web-clone/scripts/visual-diff.mjs, tools/dev/bin/tools-dev.mjs, tools/pack/bin/tools-pack.mjs, tools/release/bin/tools-release.mjs, tools/serve/bin/tools-serve.mjs, tools/serve/src/collab-cloud-fixture.ts, tools/serve/src/release-storage-fixture.ts, tools/serve/src/updater-fixture.ts. Port every entry point, in that shape?

> Yes: an axum front door (`app front-door`) takes the server over first

**D2** (keep apps/web/app/): apps/web/app/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D3** (keep apps/web/app/[[...slug]]/): apps/web/app/[[...slug]]/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D4** (keep apps/web/app/desktop-pet/): apps/web/app/desktop-pet/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D5** (keep apps/web/src/App.tsx): apps/web/src/App.tsx stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D6** (keep apps/web/src/analytics/): apps/web/src/analytics/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D7** (keep apps/web/src/campaigns/): apps/web/src/campaigns/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D8** (keep apps/web/src/collab/): apps/web/src/collab/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D9** (keep apps/web/src/components/): apps/web/src/components/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D10** (keep apps/web/src/components/Theater/): apps/web/src/components/Theater/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D11** (keep apps/web/src/components/Theater/hooks/): apps/web/src/components/Theater/hooks/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D12** (keep apps/web/src/components/byok/): apps/web/src/components/byok/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D13** (keep apps/web/src/components/chat/): apps/web/src/components/chat/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D14** (keep apps/web/src/components/chat/primitives/): apps/web/src/components/chat/primitives/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D15** (keep apps/web/src/components/composer/): apps/web/src/components/composer/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D16** (keep apps/web/src/components/design-files/): apps/web/src/components/design-files/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D17** (keep apps/web/src/components/entry-nav-rail/): apps/web/src/components/entry-nav-rail/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D18** (keep apps/web/src/components/home-hero/): apps/web/src/components/home-hero/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D19** (keep apps/web/src/components/pet/): apps/web/src/components/pet/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D20** (keep apps/web/src/components/plugin-details/): apps/web/src/components/plugin-details/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D21** (keep apps/web/src/components/plugins-home/): apps/web/src/components/plugins-home/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D22** (keep apps/web/src/components/plugins-home/cards/): apps/web/src/components/plugins-home/cards/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D23** (keep apps/web/src/components/project-actions/): apps/web/src/components/project-actions/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D24** (keep apps/web/src/components/share/): apps/web/src/components/share/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D25** (keep apps/web/src/components/workspace/): apps/web/src/components/workspace/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D26** (keep apps/web/src/hooks/): apps/web/src/hooks/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D27** (keep apps/web/src/i18n/): apps/web/src/i18n/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D28** (keep apps/web/src/lib/): apps/web/src/lib/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D29** (keep apps/web/src/media/): apps/web/src/media/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D30** (keep apps/web/src/observability/): apps/web/src/observability/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D31** (keep apps/web/src/providers/): apps/web/src/providers/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D32** (keep apps/web/src/router.ts): apps/web/src/router.ts stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D33** (keep apps/web/src/runtime/): apps/web/src/runtime/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D34** (keep apps/web/src/utils/): apps/web/src/utils/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D35** (keep packages/components/src/button.tsx): packages/components/src/button.tsx stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D36** (keep packages/components/src/dialog.tsx): packages/components/src/dialog.tsx stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D37** (keep packages/components/src/form-controls.tsx): packages/components/src/form-controls.tsx stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D38** (keep packages/components/src/primitives.tsx): packages/components/src/primitives.tsx stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D39** (keep packages/components/src/visually-hidden.tsx): packages/components/src/visually-hidden.tsx stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D40** (keep plugins/_official/video-templates/frame-data-rollup/source/): plugins/_official/video-templates/frame-data-rollup/source/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D41** (keep plugins/community/g2-design-system-ui-kit-mqgbmh2w/components/): plugins/community/g2-design-system-ui-kit-mqgbmh2w/components/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D42** (keep skills/chat-motion-overlay/assets/remotion-template/src/Root.tsx): skills/chat-motion-overlay/assets/remotion-template/src/Root.tsx stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D43** (keep skills/chat-motion-overlay/assets/remotion-template/src/components/): skills/chat-motion-overlay/assets/remotion-template/src/components/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D44** (blocked apps/daemon/bin/): apps/daemon/bin/ is blocked: Uses dynamic code (eval, code built at runtime or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D45** (blocked apps/daemon/scripts/): apps/daemon/scripts/ is blocked: Uses dynamic code (eval, code built at runtime or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D46** (blocked apps/web/sidecar/): apps/web/sidecar/ is blocked: Uses dynamic code (eval, code built at runtime or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D47** (blocked design-templates/hyperframes/scripts/): design-templates/hyperframes/scripts/ is blocked: Uses dynamic code (eval, code built at runtime or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D48** (blocked shells/terminal/runtime/): shells/terminal/runtime/ is blocked: Uses dynamic code (eval, code built at runtime or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D49** (blocked tools/dev/bin/): tools/dev/bin/ is blocked: Uses dynamic code (eval, code built at runtime or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D50** (blocked tools/dev/src/vela-runtime.ts): tools/dev/src/vela-runtime.ts is blocked: Uses dynamic code (eval, code built at runtime or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D51** (blocked tools/pack/bin/): tools/pack/bin/ is blocked: Uses dynamic code (eval, code built at runtime or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D52** (blocked tools/pack/src/config/): tools/pack/src/config/ is blocked: Uses dynamic code (eval, code built at runtime or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D53** (blocked tools/pack/src/vela-cli.ts): tools/pack/src/vela-cli.ts is blocked: Uses dynamic code (eval, code built at runtime or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D54** (blocked tools/release/bin/): tools/release/bin/ is blocked: Uses dynamic code (eval, code built at runtime or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D55** (blocked tools/release/src/catalog/): tools/release/src/catalog/ is blocked: Uses dynamic code (eval, code built at runtime or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D56** (blocked tools/serve/bin/): tools/serve/bin/ is blocked: Uses dynamic code (eval, code built at runtime or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D57** (dependency jszip): Which crate replaces jszip (used by 8 units)?

> Research it against primary sources into rust/research/jszip.md before porting what uses it

**D58** (dependency electron): Which crate replaces electron (used by 6 units)?

> Research it against primary sources into rust/research/electron.md before porting what uses it

**D59** (dependency remotion): Which crate replaces remotion (used by 4 units)?

> Research it against primary sources into rust/research/remotion.md before porting what uses it

**D60** (dependency @ffmpeg-installer/ffmpeg): Which crate replaces @ffmpeg-installer/ffmpeg (used by 3 units)?

> Research it against primary sources into rust/research/@ffmpeg-installer-ffmpeg.md before porting what uses it

**D61** (dependency @typescript/native): Which crate replaces @typescript/native (used by 3 units)?

> Research it against primary sources into rust/research/@typescript-native.md before porting what uses it

**D62** (dependency motion): Which crate replaces motion (used by 3 units)?

> Research it against primary sources into rust/research/motion.md before porting what uses it

**D63** (dependency next): Which crate replaces next (used by 3 units)?

> Research it against primary sources into rust/research/next.md before porting what uses it

**D64** (dependency @electron/rebuild): Which crate replaces @electron/rebuild (used by 2 units)?

> Research it against primary sources into rust/research/@electron-rebuild.md before porting what uses it

**D65** (dependency @excalidraw/excalidraw): Which crate replaces @excalidraw/excalidraw (used by 2 units)?

> Research it against primary sources into rust/research/@excalidraw-excalidraw.md before porting what uses it

**D66** (dependency micromark): Which crate replaces micromark (used by 2 units)?

> Research it against primary sources into rust/research/micromark.md before porting what uses it

**D67** (dependency micromark-extension-gfm): Which crate replaces micromark-extension-gfm (used by 2 units)?

> Research it against primary sources into rust/research/micromark-extension-gfm.md before porting what uses it

**D68** (dependency tar): Which crate replaces tar (used by 2 units)?

> Research it against primary sources into rust/research/tar.md before porting what uses it

**D69** (dependency @anthropic-ai/sdk): Which crate replaces @anthropic-ai/sdk (used by 1 unit)?

> Research it against primary sources into rust/research/@anthropic-ai-sdk.md before porting what uses it

**D70** (dependency @deepseek-ai/dsh-agent): Which crate replaces @deepseek-ai/dsh-agent (used by 1 unit)?

> Research it against primary sources into rust/research/@deepseek-ai-dsh-agent.md before porting what uses it

**D71** (dependency @deepseek-ai/dsh-cmdline): Which crate replaces @deepseek-ai/dsh-cmdline (used by 1 unit)?

> Research it against primary sources into rust/research/@deepseek-ai-dsh-cmdline.md before porting what uses it

**D72** (dependency @deepseek-ai/dsh-llm): Which crate replaces @deepseek-ai/dsh-llm (used by 1 unit)?

> Research it against primary sources into rust/research/@deepseek-ai-dsh-llm.md before porting what uses it

**D73** (dependency @deepseek-ai/dsh-session): Which crate replaces @deepseek-ai/dsh-session (used by 1 unit)?

> Research it against primary sources into rust/research/@deepseek-ai-dsh-session.md before porting what uses it

**D74** (dependency @lexical/react): Which crate replaces @lexical/react (used by 1 unit)?

> Research it against primary sources into rust/research/@lexical-react.md before porting what uses it

**D75** (dependency @lexical/utils): Which crate replaces @lexical/utils (used by 1 unit)?

> Research it against primary sources into rust/research/@lexical-utils.md before porting what uses it

**D76** (dependency @modelcontextprotocol/sdk): Which crate replaces @modelcontextprotocol/sdk (used by 1 unit)?

> Research it against primary sources into rust/research/@modelcontextprotocol-sdk.md before porting what uses it

**D77** (dependency @opentelemetry/api): Which crate replaces @opentelemetry/api (used by 1 unit)?

> Research it against primary sources into rust/research/@opentelemetry-api.md before porting what uses it

**D78** (dependency @steipete/sweet-cookie): Which crate replaces @steipete/sweet-cookie (used by 1 unit)?

> Research it against primary sources into rust/research/@steipete-sweet-cookie.md before porting what uses it

**D79** (dependency @xterm/addon-fit): Which crate replaces @xterm/addon-fit (used by 1 unit)?

> Research it against primary sources into rust/research/@xterm-addon-fit.md before porting what uses it

**D80** (dependency @xterm/xterm): Which crate replaces @xterm/xterm (used by 1 unit)?

> Research it against primary sources into rust/research/@xterm-xterm.md before porting what uses it

**D81** (dependency blake3-wasm): Which crate replaces blake3-wasm (used by 1 unit)?

> Research it against primary sources into rust/research/blake3-wasm.md before porting what uses it

**D82** (dependency dompurify): Which crate replaces dompurify (used by 1 unit)?

> Research it against primary sources into rust/research/dompurify.md before porting what uses it

**D83** (dependency htmlparser2): Which crate replaces htmlparser2 (used by 1 unit)?

> Research it against primary sources into rust/research/htmlparser2.md before porting what uses it

**D84** (dependency jspdf): Which crate replaces jspdf (used by 1 unit)?

> Research it against primary sources into rust/research/jspdf.md before porting what uses it

**D85** (dependency kiwi-schema): Which crate replaces kiwi-schema (used by 1 unit)?

> Research it against primary sources into rust/research/kiwi-schema.md before porting what uses it

**D86** (dependency lexical): Which crate replaces lexical (used by 1 unit)?

> Research it against primary sources into rust/research/lexical.md before porting what uses it

**D87** (dependency node-pty): Which crate replaces node-pty (used by 1 unit)?

> Research it against primary sources into rust/research/node-pty.md before porting what uses it

**D88** (dependency pdf-lib): Which crate replaces pdf-lib (used by 1 unit)?

> Research it against primary sources into rust/research/pdf-lib.md before porting what uses it

**D89** (dependency postcss): Which crate replaces postcss (used by 1 unit)?

> Research it against primary sources into rust/research/postcss.md before porting what uses it

**D90** (dependency posthog-js): Which crate replaces posthog-js (used by 1 unit)?

> Research it against primary sources into rust/research/posthog-js.md before porting what uses it

**D91** (dependency posthog-node): Which crate replaces posthog-node (used by 1 unit)?

> Research it against primary sources into rust/research/posthog-node.md before porting what uses it

**D92** (dependency pptxgenjs): Which crate replaces pptxgenjs (used by 1 unit)?

> Research it against primary sources into rust/research/pptxgenjs.md before porting what uses it

**D93** (dependency prom-client): Which crate replaces prom-client (used by 1 unit)?

> Research it against primary sources into rust/research/prom-client.md before porting what uses it

**D94** (dependency resedit): Which crate replaces resedit (used by 1 unit)?

> Research it against primary sources into rust/research/resedit.md before porting what uses it

**D95** (dependency shiki): Which crate replaces shiki (used by 1 unit)?

> Research it against primary sources into rust/research/shiki.md before porting what uses it

**D96** (dependency thinking-orbs): Which crate replaces thinking-orbs (used by 1 unit)?

> Research it against primary sources into rust/research/thinking-orbs.md before porting what uses it

**D97** (dependency three): Which crate replaces three (used by 1 unit)?

> Research it against primary sources into rust/research/three.md before porting what uses it

**D98** (dependency @deepseek-ai/cordis): Which crate replaces @deepseek-ai/cordis (declared, no unit imports it)?

> Research it against primary sources into rust/research/@deepseek-ai-cordis.md before porting what uses it

**D99** (dependency @deepseek-ai/cordis-plugin-loader): Which crate replaces @deepseek-ai/cordis-plugin-loader (declared, no unit imports it)?

> Research it against primary sources into rust/research/@deepseek-ai-cordis-plugin-loader.md before porting what uses it

**D100** (dependency @deepseek-ai/dsh-agent-default-model): Which crate replaces @deepseek-ai/dsh-agent-default-model (declared, no unit imports it)?

> Research it against primary sources into rust/research/@deepseek-ai-dsh-agent-default-model.md before porting what uses it

**D101** (dependency @deepseek-ai/dsh-invariants): Which crate replaces @deepseek-ai/dsh-invariants (declared, no unit imports it)?

> Research it against primary sources into rust/research/@deepseek-ai-dsh-invariants.md before porting what uses it

**D102** (dependency @electron/notarize): Which crate replaces @electron/notarize (declared, no unit imports it)?

> Research it against primary sources into rust/research/@electron-notarize.md before porting what uses it

**D103** (dependency @formkit/auto-animate): Which crate replaces @formkit/auto-animate (declared, no unit imports it)?

> Research it against primary sources into rust/research/@formkit-auto-animate.md before porting what uses it

**D104** (dependency @powerformer/vela-cli): Which crate replaces @powerformer/vela-cli (declared, no unit imports it)?

> Research it against primary sources into rust/research/@powerformer-vela-cli.md before porting what uses it

**D105** (dependency electron-builder): Which crate replaces electron-builder (declared, no unit imports it)?

> Research it against primary sources into rust/research/electron-builder.md before porting what uses it

**D106** (dependency gsap): Which crate replaces gsap (declared, no unit imports it)?

> Research it against primary sources into rust/research/gsap.md before porting what uses it

**D107** (dependency hyperframes): Which crate replaces hyperframes (declared, no unit imports it)?

> Research it against primary sources into rust/research/hyperframes.md before porting what uses it

**D108** (dependency lucide-react): Which crate replaces lucide-react (declared, no unit imports it)?

> Research it against primary sources into rust/research/lucide-react.md before porting what uses it

**D109** (dependency openai): Which crate replaces openai (declared, no unit imports it)?

> Research it against primary sources into rust/research/openai.md before porting what uses it

**D110** (dependency parse5): Which crate replaces parse5 (declared, no unit imports it)?

> Research it against primary sources into rust/research/parse5.md before porting what uses it

**D111** (dependency react): Which crate replaces react (declared, no unit imports it)?

> Research it against primary sources into rust/research/react.md before porting what uses it

**D112** (dependency react-dom): Which crate replaces react-dom (declared, no unit imports it)?

> Research it against primary sources into rust/research/react-dom.md before porting what uses it

**D113** (dependency zod): zod maps to serde, garde only in part (used by 8 units; Schemas become types plus validation; error messages will differ). Use it?

> Use serde, garde, and record cases for the behavior it does not cover

**D114** (dependency cheerio): cheerio maps to scraper only in part (used by 7 units). Use it?

> Use scraper, and record cases for the behavior it does not cover

**D115** (dependency cac): cac maps to clap only in part (used by 5 units; clap is strict; minimist and yargs accept what clap rejects: record the argument shapes your CLI really gets). Use it?

> Use clap, and record cases for the behavior it does not cover

**D116** (dependency express): express maps to axum only in part (used by 3 units; Middleware ports by hand). Use it?

> Use axum, and record cases for the behavior it does not cover

**D117** (dependency yaml): yaml maps to saphyr, serde_yaml_ng only in part (used by 3 units; Parsing is covered. No crate rewrites YAML while keeping comments and layout). Use it?

> Use saphyr, serde_yaml_ng, and record cases for the behavior it does not cover

**D118** (dependency multer): multer maps to multer only in part (used by 1 unit; parses multipart bodies (axum's Multipart wraps it); storing the files is up to the handler). Use it?

> Use multer, and record cases for the behavior it does not cover

**D119** (dependency playwright): playwright maps to chromiumoxide only in part (used by 1 unit; drives Chrome over CDP; the page API differs). Use it?

> Use chromiumoxide, and record cases for the behavior it does not cover

**D120** (tangled units): apps/desktop/src/main/, apps/desktop/src/main/updater/ import each other (13684 lines). Port them as one piece?

> Yes: one piece in wave 0, no glue between its parts

**D121** (tangled units): packages/launcher-proto/src/artifact.ts, packages/launcher-proto/src/host.ts, packages/launcher-proto/src/index.ts import each other (718 lines). Port them as one piece?

> Yes: one piece in wave 0, no glue between its parts

**D122** (tangled units): tools/release/src/catalog/, tools/release/src/release-note/, tools/release/src/storage/ import each other (5627 lines). Port them as one piece?

> Yes: one piece in wave 0, no glue between its parts

**D123** (tangled units): packages/contracts/src/analytics/, packages/contracts/src/analytics/events/, packages/contracts/src/api/, packages/contracts/src/artifacts/, packages/contracts/src/errors.ts, packages/contracts/src/plugins/ import each other (16597 lines). Port them as one piece?

> Yes: one piece in wave 1, no glue between its parts

**D124** (tangled units): apps/daemon/src/agent-companion-setup.ts, apps/daemon/src/agent-protocol/, apps/daemon/src/agent-protocol/acp/, apps/daemon/src/agents.ts, apps/daemon/src/analytics.ts, apps/daemon/src/app-config.ts, apps/daemon/src/artifacts/, apps/daemon/src/automation-ingestions.ts, apps/daemon/src/automation-proposals.ts, apps/daemon/src/brands/, apps/daemon/src/brands/engine/, apps/daemon/src/brands/engine/artifacts/, apps/daemon/src/byok-tools.ts, apps/daemon/src/chat-artifacts/, apps/daemon/src/codex-config-normalize.ts, apps/daemon/src/collab/, apps/daemon/src/connectionTest.ts, apps/daemon/src/connectors/, apps/daemon/src/copilot-stream.ts, apps/daemon/src/critique/, apps/daemon/src/critique/parsers/, apps/daemon/src/db.ts, apps/daemon/src/deploy.ts, apps/daemon/src/deploy/, apps/daemon/src/design-systems/, apps/daemon/src/http/, apps/daemon/src/integrations/, apps/daemon/src/langfuse-bridge.ts, apps/daemon/src/langfuse-trace.ts, apps/daemon/src/library-install.ts, apps/daemon/src/library-sync.ts, apps/daemon/src/live-artifacts/, apps/daemon/src/media/, apps/daemon/src/memory-connectors.ts, apps/daemon/src/memory-extractions.ts, apps/daemon/src/memory-llm.ts, apps/daemon/src/memory-rules.ts, apps/daemon/src/memory-verify.ts, apps/daemon/src/memory.ts, apps/daemon/src/metrics/, apps/daemon/src/migration/, apps/daemon/src/observability/, apps/daemon/src/plugins/, apps/daemon/src/plugins/atoms/, apps/daemon/src/project-design-token-suggestions.ts, apps/daemon/src/project-file-versions.ts, apps/daemon/src/project-locations.ts, apps/daemon/src/projects.ts, apps/daemon/src/prompt-telemetry.ts, apps/daemon/src/prompts/, apps/daemon/src/reasoning-egress.ts, apps/daemon/src/routes/, apps/daemon/src/routes/project/, apps/daemon/src/run-analytics-observability.ts, apps/daemon/src/run-artifact-fs.ts, apps/daemon/src/run-deliverable-validation.ts, apps/daemon/src/run-diagnostics.ts, apps/daemon/src/run-failure-classification.ts, apps/daemon/src/run-lifecycle-tracer.ts, apps/daemon/src/run-tool-bundle.ts, apps/daemon/src/runtimes/, apps/daemon/src/runtimes/defs/, apps/daemon/src/server-context.ts, apps/daemon/src/services/, apps/daemon/src/skills.ts, apps/daemon/src/skills/, apps/daemon/src/storage/, apps/daemon/src/strategies/, apps/daemon/src/strategies/od-next/, apps/daemon/src/terminals.ts, apps/daemon/src/tools/, apps/daemon/src/trace-object-manifest.ts import each other (190964 lines). Port them as one piece?

> Yes: one piece in wave 2, no glue between its parts

**D125** (tangled units): tools/pack/src/mac/, tools/pack/src/web-sourcemaps.ts, tools/pack/src/workspace-build.ts import each other (2622 lines). Port them as one piece?

> Yes: one piece in wave 2, no glue between its parts

**D126** (tangled units): packages/standalone/src/launcher.ts, packages/standalone/src/shell-update.ts import each other (365 lines). Port them as one piece?

> Yes: one piece in wave 4, no glue between its parts

**D127** (tangled units): apps/daemon/src/daemon-startup.ts, apps/daemon/src/server.ts import each other (15439 lines). Port them as one piece?

> Yes: one piece in wave 6, no glue between its parts

