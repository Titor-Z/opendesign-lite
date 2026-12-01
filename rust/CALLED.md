# 前端真实调用清单

由 `node parity/called-report.mjs` 生成：日志取自 `logs/missing-calls.jsonl`，
但**状态是现场探测出来的**（日志只提供"前端打过什么"）。

探测目标：http://127.0.0.1:7456

## 仍然未实现（29 组）

| 组 | 日志命中次数 | 现在状态 |
| --- | --- | --- |
| `GET /api/workspace/directory` | 124 | 501 |
| `GET /api/integrations/vela` | 47 | 501 |
| `GET /api/connectors` | 13 | 501 |
| `POST /api/observability/event` | 12 | 501 |
| `GET /api/connectors/status` | 9 | 501 |
| `POST /api/active` | 7 | 501 |
| `GET /api/plugins` | 7 | 501 |
| `GET /api/design-systems` | 6 | 501 |
| `GET /api/memory/events` | 6 | 501 |
| `GET /api/recent-dirs` | 5 | 501 |
| `GET /api/media/providers` | 5 | 501 |
| `GET /api/analytics/config` | 4 | 501 |
| `PUT /api/app-config` | 4 | 501 |
| `GET /api/skills` | 3 | 501 |
| `GET /api/connectors/discovery` | 3 | 501 |
| `GET /api/github/open-design` | 2 | 501 |
| `GET /api/runs` | 2 | 501 |
| `GET /api/marketplaces` | 2 | 501 |
| `GET /api/nope` | 1 | 501 |
| `GET /favicon.ico` | 1 | 501 |
| `GET /api/codex-pets` | 1 | 501 |
| `GET /api/memory` | 1 | 501 |
| `GET /api/mcp/install-info` | 1 | 501 |
| `GET /api/agents` | 1 | 501 |
| `GET /api/design-templates` | 1 | 501 |
| `GET /api/prompt-templates` | 1 | 501 |
| `GET /api/app-config` | 1 | 501 |
| `GET /api/media/config` | 1 | 501 |
| `GET /api/connectors/composio` | 1 | 501 |

## 已实现（5 组）

| 组 | 日志命中次数 | 现在状态 |
| --- | --- | --- |
| `GET /api/health` | 2 | 200 |
| `GET /api/mcp/servers` | 3 | 200 |
| `GET /api/templates` | 3 | 200 |
| `GET /api/version` | 15 | 200 |
| `GET /api/whats-new` | 3 | 200 |

## 其他状态（0 组）

非 2xx 且非 501：可能是参数不合法、需要鉴权，或探测方式不适用于该端点。

| 组 | 日志命中次数 | 现在状态 |
| --- | --- | --- |
| （无） | | |
