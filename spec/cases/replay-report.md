# App replay

Build: `D:/opendesign-lite/target/release/od-server.exe --port 7461 --data D:/opendesign-lite/tmp-replay2`

Passed: 0/5

Fallback rate: not reported by this build

## Distinct differences

| Cases | Id | Where | Kind |
| ---: | --- | --- | --- |
| 5 | `5a448331` | `header etag` | missing key |
| 1 | `056c9568` | `body $.config.telemetry` | missing key |
| 1 | `520b798f` | `body $.version` | value |
| 1 | `973ea6d2` | `body $.version.version` | value |

## Failing cases

### app-config

Arguments: `GET /api/app-config`

at header etag (missing key)

header etag:

```diff
- [..]
(missing)
```

at body $.config.telemetry (missing key)

body:

```diff
- {"config":{"telemetry":{"metrics":true,"content":true}}}
+ {"config":{}}
```

### health

Arguments: `GET /api/health`

at header etag (missing key)

header etag:

```diff
- [..]
(missing)
```

at body $.version, char 2: expected "0.⟨2⟩7.3", got "0.⟨1⟩.0"

body:

```diff
- {"ok":true,"version":"0.27.3","amrTerminalReporter":{"status":"active","pending":0,"delivered":0,"unsupported":0,"terminalFailed":0,"oldestPendingAgeMs":null}}
+ {"ok":true,"version":"0.1.0"}
```

### projects

Arguments: `GET /api/projects`

at header etag (missing key)

header etag:

```diff
- [..]
(missing)
```

### templates

Arguments: `GET /api/templates`

at header etag (missing key)

header etag:

```diff
- [..]
(missing)
```

### version

Arguments: `GET /api/version`

at header etag (missing key)

header etag:

```diff
- [..]
(missing)
```

at body $.version.version, char 2: expected "0.⟨2⟩7.3", got "0.⟨1⟩.0"

body:

```diff
- {"version":{"version":"0.27.3","channel":"development","packaged":false,"platform":"win32","arch":"x64","capabilities":{"slideRenderer":false}}}
+ {"version":{"version":"0.1.0","channel":"development","packaged":false,"platform":"windows","arch":"x86_64","capabilities":{"slideRenderer":false}}}
```
