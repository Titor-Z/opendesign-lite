# 前端真实调用清单

由 `node parity/called-report.mjs` 生成：日志取自 `logs/missing-calls.jsonl`，
但**状态是现场探测出来的**（日志只提供"前端打过什么"）。

探测目标：http://127.0.0.1:7456

## 仍然未实现（0 组）

| 组 | 日志命中次数 | 现在状态 |
| --- | --- | --- |
| （无） | | |

## 已实现（0 组）

| 组 | 日志命中次数 | 现在状态 |
| --- | --- | --- |
| （无） | | |

## 其他状态（72 组）

非 2xx 且非 501：可能是参数不合法、需要鉴权，或探测方式不适用于该端点。

| 组 | 日志命中次数 | 现在状态 |
| --- | --- | --- |
| `GET /api/nope` | undefined | 0 |
| `GET /favicon.ico` | undefined | 0 |
| `GET /api/workspace/directory` | undefined | 0 |
| `POST /api/active` | undefined | 0 |
| `GET /api/integrations/vela` | undefined | 0 |
| `GET /api/health` | undefined | 0 |
| `GET /api/templates` | undefined | 0 |
| `GET /api/design-systems` | undefined | 0 |
| `GET /api/memory/events` | undefined | 0 |
| `GET /api/skills` | undefined | 0 |
| `GET /api/version` | undefined | 0 |
| `GET /api/recent-dirs` | undefined | 0 |
| `GET /api/media/providers` | undefined | 0 |
| `GET /api/plugins` | undefined | 0 |
| `GET /api/whats-new` | undefined | 0 |
| `GET /api/mcp/servers` | undefined | 0 |
| `GET /api/connectors` | undefined | 0 |
| `GET /api/connectors/status` | undefined | 0 |
| `GET /api/connectors/discovery` | undefined | 0 |
| `GET /api/analytics/config` | undefined | 0 |
| `GET /api/github/open-design` | undefined | 0 |
| `GET /api/codex-pets` | undefined | 0 |
| `GET /api/memory` | undefined | 0 |
| `GET /api/mcp/install-info` | undefined | 0 |
| `PUT /api/app-config` | undefined | 0 |
| `POST /api/observability/event` | undefined | 0 |
| `GET /api/runs` | undefined | 0 |
| `GET /api/marketplaces` | undefined | 0 |
| `GET /api/agents` | undefined | 0 |
| `GET /api/design-templates` | undefined | 0 |
| `GET /api/prompt-templates` | undefined | 0 |
| `GET /api/app-config` | undefined | 0 |
| `GET /api/media/config` | undefined | 0 |
| `GET /api/connectors/composio` | undefined | 0 |
| `GET /api/projects/p1` | undefined | 0 |
| `GET /api/projects/no-such-project` | undefined | 0 |
| `GET /api/live-artifacts` | undefined | 0 |
| `GET /api/project-locations` | undefined | 0 |
| `GET /api/memory/tree` | undefined | 0 |
| `GET /api/memory/extractions` | undefined | 0 |
| `GET /api/mcp/install` | undefined | 0 |
| `GET /api/brands` | undefined | 0 |
| `GET /api/design-systems/application` | undefined | 0 |
| `GET /api/design-systems/airbnb` | undefined | 0 |
| `GET /api/design-systems/agentic` | undefined | 0 |
| `GET /api/design-systems/default` | undefined | 0 |
| `GET /api/design-systems/airtable` | undefined | 0 |
| `GET /api/design-systems/ant` | undefined | 0 |
| `GET /api/design-systems/apple` | undefined | 0 |
| `GET /api/design-systems/claude` | undefined | 0 |
| `GET /api/design-systems/cisco` | undefined | 0 |
| `GET /api/design-systems/canva` | undefined | 0 |
| `GET /api/design-systems/clay` | undefined | 0 |
| `GET /api/design-systems/clean` | undefined | 0 |
| `GET /api/design-systems/bmw` | undefined | 0 |
| `GET /api/design-systems/binance` | undefined | 0 |
| `GET /api/design-systems/cafe` | undefined | 0 |
| `GET /api/design-systems/corporate` | undefined | 0 |
| `GET /api/design-systems/cosmic` | undefined | 0 |
| `GET /api/design-systems/huggingface` | undefined | 0 |
| `GET /api/design-systems/luxury` | undefined | 0 |
| `GET /api/design-systems/mastercard` | undefined | 0 |
| `GET /api/design-systems/paper` | undefined | 0 |
| `GET /api/skills/deck-swiss-international` | undefined | 0 |
| `GET /api/skills/motion-design` | undefined | 0 |
| `POST /api/test/connection` | undefined | 0 |
| `GET /api/projects/dd599b7c-9dd4-4a27-adef-31509a8dff8a` | undefined | 0 |
| `PUT /api/projects/dd599b7c-9dd4-4a27-adef-31509a8dff8a` | undefined | 0 |
| `PATCH /api/projects/dd599b7c-9dd4-4a27-adef-31509a8dff8a` | undefined | 0 |
| `GET /api/projects/3b3b0bcb-62e7-4066-8328-181651a47147` | undefined | 0 |
| `PUT /api/projects/3b3b0bcb-62e7-4066-8328-181651a47147` | undefined | 0 |
| `PATCH /api/projects/3b3b0bcb-62e7-4066-8328-181651a47147` | undefined | 0 |
