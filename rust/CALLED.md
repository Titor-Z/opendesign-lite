# 前端真实调用清单

由 `node parity/called-report.mjs` 根据 `logs/missing-calls.jsonl` 生成。
**这是实现顺序的唯一依据**：只做这里出现的路由，不做的域不碰。

## 已实现

- GET /api/projects
- GET /api/projects/:id
- GET /api/projects/:id/conversations
- GET /api/projects/:projectId/critique/:runId/artifact
- POST /api/projects/:projectId/critique/:runId/interrupt

## 前端调用过但尚未实现（19 组 / 32 次）

| 组 | 次数 |
| --- | --- |
| `GET /api/workspace/directory` | 8 |
| `GET /api/integrations/vela` | 4 |
| `GET /api/connectors` | 3 |
| `GET /api/connectors/status` | 2 |
| `GET /api/nope` | 1 |
| `GET /favicon.ico` | 1 |
| `POST /api/active` | 1 |
| `GET /api/health` | 1 |
| `GET /api/templates` | 1 |
| `GET /api/design-systems` | 1 |
| `GET /api/memory/events` | 1 |
| `GET /api/skills` | 1 |
| `GET /api/version` | 1 |
| `GET /api/recent-dirs` | 1 |
| `GET /api/media/providers` | 1 |
| `GET /api/plugins` | 1 |
| `GET /api/whats-new` | 1 |
| `GET /api/mcp/servers` | 1 |
| `GET /api/connectors/discovery` | 1 |
