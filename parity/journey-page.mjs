// 页面级旅程：逐个访问前端启动时会打到的接口，断言不再是 501。
//
//   node parity/journey-page.mjs
//
// 这不是「接口都存在」的证明，而是「页面初始化不会再撞 501」的证明。
// 实现了的接口返回 200；明确不做的域（见 rust/SURFACE.md）预期仍是 501，
// 单独列出来，避免它们悄悄变成「没人管」。
import { spawn } from 'node:child_process';
import { setTimeout as delay } from 'node:timers/promises';
import { mkdirSync, rmSync } from 'node:fs';
import { binaryPath } from './lib/identity.mjs';

const PORT = Number(process.env.PORT ?? 7499);
const DATA = 'data-journey-page';

rmSync(DATA, { recursive: true, force: true });
mkdirSync(DATA, { recursive: true });

const server = spawn(binaryPath('release'), ['--port', String(PORT), '--data', DATA, '--seed'], {
  stdio: 'ignore',
});

const results = [];
const check = (label, ok, extra = '') => {
  results.push(ok);
  process.stdout.write(`${ok ? 'OK  ' : 'FAIL'} ${label}${extra ? ` — ${extra}` : ''}\n`);
};

// 期望 200 的启动期接口。
const EXPECT_OK = [
  ['GET', '/healthz'],
  ['GET', '/api/health'],
  ['GET', '/api/version'],
  ['GET', '/api/projects'],
  ['GET', '/api/projects/p1'],
  ['GET', '/api/projects/p1/conversations'],
  ['GET', '/api/projects/p1/conversations/c1/messages'],
  ['GET', '/api/templates'],
  ['GET', '/api/mcp/servers'],
  ['GET', '/api/whats-new'],
  // 单机版"空事实"：回答 200 + 空形状，而不是让前端无限重试
  ['GET', '/api/workspace/directory'],
  ['GET', '/api/connectors'],
  ['GET', '/api/connectors/status'],
  ['GET', '/api/app-config'],
  ['GET', '/api/recent-dirs'],
  ['GET', '/api/marketplaces'],
  ['GET', '/api/projects/p1/files'],
  ['GET', '/api/projects/p1/folders'],
  ['GET', '/api/skills'],
  ['GET', '/api/skills/motion-design'],
  ['GET', '/api/agents'],
];

// 仍然欠账的域：这些是真该有、但还没实现的，预期 501。
// 已没有欠账域：所有调用过的端点都实现了。保留空数组以便将来新增。
const EXPECT_501 = [];

try {
  await delay(2000);

  for (const [method, path] of EXPECT_OK) {
    const response = await fetch(`http://127.0.0.1:${PORT}${path}`, { method });
    const text = await response.text();
    check(`${method} ${path} → 200`, response.status === 200, `实际 ${response.status} ${text.slice(0, 40)}`);
  }

  // PUT 配置：设置页必须能存下来。
  {
    const put = await fetch(`http://127.0.0.1:${PORT}/api/app-config`, {
      method: 'PUT',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ agentId: 'pi', accentColor: '#353535' }),
    });
    const putBody = await put.json();
    check('PUT /api/app-config → 200 且回显', put.status === 200 && putBody.config?.agentId === 'pi');
    const readBack = await (await fetch(`http://127.0.0.1:${PORT}/api/app-config`)).json();
    check('写入后 GET 能读回', readBack.config?.agentId === 'pi');
  }

  // POST 也不该再 501（接受并丢弃，避免前端重试风暴）
  {
    const response = await fetch(`http://127.0.0.1:${PORT}/api/observability/event`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ event: 'app_boot' }),
    });
    check('POST /api/observability/event → 200', response.status === 200, `实际 ${response.status}`);
  }

  {
    const stream = await fetch(`http://127.0.0.1:${PORT}/api/agents?stream=1`);
    const contentType = stream.headers.get('content-type') ?? '';
    const text = await stream.text();
    const agentEvents = (text.match(/event: agent/g) ?? []).length;
    check('GET /api/agents?stream=1 是 SSE 且至少 1 个 agent', contentType.includes('text/event-stream') && agentEvents >= 1, `agent 事件 ${agentEvents}`);
    check('SSE 末尾有 done', text.includes('event: done'));
  }

  {
    const r = await fetch(`http://127.0.0.1:${PORT}/api/test/connection`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ mode: 'agent', agentId: 'pi', model: 'default' }),
    });
    const body = await r.json();
    check('POST /api/test/connection（agent）返回 200 且 ok', r.status === 200 && body.ok === true, `phase=${body.diagnostics?.phase} ver=${body.diagnostics?.binaryVersion}`);
  }

  {
    const created = await fetch(`http://127.0.0.1:${PORT}/api/projects`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ id: 'journey-new', name: 'Journey New', conversationId: 'jc1' }),
    });
    const payload = await created.json();
    check('POST /api/projects 建项目', created.status === 201 && payload.project?.id === 'journey-new');
    const after = await (await fetch(`http://127.0.0.1:${PORT}/api/projects`)).json();
    check('新项目出现在列表里', after.projects.some((item) => item.id === 'journey-new'));
    const convs = await (await fetch(`http://127.0.0.1:${PORT}/api/projects/journey-new/conversations`)).json();
    check('请求自带的会话 id 被保留', convs.conversations?.some((item) => item.id === 'jc1'));
  }

  // 删除项目的两条前置：分享状态必须可读、删除必须真删。
  // 这是界面「删除项目」确认框的完整前置（门禁级 bug 必须用旅程序列钉住）。
  {
    const share = await fetch(`http://127.0.0.1:${PORT}/api/projects/journey-new/share-state`);
    const shareBody = await share.json();
    const shareOk = share.status === 200
      && share.headers.get('cache-control') === 'no-store'
      && shareBody.projectId === 'journey-new'
      && shareBody.hasEverShared === false
      && shareBody.bindingExists === shareBody.hasEverShared
      && Array.isArray(shareBody.publications) && shareBody.publications.length === 0;
    check('GET share-state 给「从未分享」事实形状（前端门禁要求）', shareOk, JSON.stringify(shareBody).slice(0, 80));

    const deleted = await fetch(`http://127.0.0.1:${PORT}/api/projects/journey-new`, { method: 'DELETE' });
    check('DELETE 项目 → 200 且 {ok:true}', deleted.status === 200 && (await deleted.json()).ok === true, `实际 ${deleted.status}`);
    const afterDelete = await (await fetch(`http://127.0.0.1:${PORT}/api/projects`)).json();
    check('删除后列表里不再出现', !afterDelete.projects.some((item) => item.id === 'journey-new'));
    const again = await fetch(`http://127.0.0.1:${PORT}/api/projects/journey-new`, { method: 'DELETE' });
    const againBody = await again.json();
    check('再删回 404 PROJECT_NOT_FOUND（幂等语义）', again.status === 404 && againBody.error?.code === 'PROJECT_NOT_FOUND', `实际 ${again.status}`);
  }

  {
    const created = await fetch(`http://127.0.0.1:${PORT}/api/runs`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ projectId: 'p1', conversationId: 'c1', message: 'hello', currentPrompt: 'hello' }),
    });
    const runPayload = await created.json();
    check('POST /api/runs 建运行', created.status === 201 && typeof runPayload.runId === 'string');
    const events = await fetch(`http://127.0.0.1:${PORT}/api/runs/${runPayload.runId}/events`);
    const text = await events.text();
    const names = [...text.matchAll(/event: (\w+)/g)].map((m) => m[1]);
    check('events 是 SSE 且有 start/agent/end',
      (events.headers.get('content-type') ?? '').includes('text/event-stream')
        && names.includes('start') && names.includes('agent') && names.includes('end'),
      names.join(','));
    check('end 事件带 status', text.includes('\"status\":\"succeeded\"'));
  }

  // 端到端：建 run → 用**响应里的 runId** 订阅 events → 收到流式 → 历史正确。
  {
    const created = await fetch(`http://127.0.0.1:${PORT}/api/runs`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({
        projectId: 'p1',
        conversationId: 'c1',
        message: '## user\n之前聊过\n\n## assistant\n聊过的内容\n\n## user\n本轮真实输入',
        currentPrompt: '本轮真实输入',
      }),
    });
    const payload = await created.json();
    // 前端读的是顶层 runId，不是 run.id —— 这条断言就是防那个 bug 回来的。
    check('POST /api/runs 返回顶层 runId', created.status === 201 && typeof payload.runId === 'string');

    const events = await fetch(`http://127.0.0.1:${PORT}/api/runs/${payload.runId}/events`);
    const text = await events.text();
    check('用 runId 订阅 events 有流式文本', text.includes('event: agent') && text.includes('text_delta'), '流式未到达');
    check('end 事件带 succeeded', text.includes('"status":"succeeded"'));

    const history = await (await fetch(`http://127.0.0.1:${PORT}/api/projects/p1/conversations/c1/messages`)).json();
    // bug 3 的根因：把整段 transcript 当本轮输入存库，历史会不断增生 "\## user"。
    const matching = (history.messages ?? [])
      .filter((m) => m.role === 'user' && m.content === '本轮真实输入');
    check('本轮输入只落一条且内容正确',
      matching.length === 1,
      JSON.stringify((history.messages ?? []).filter((m) => m.role === 'user').map((m) => m.content.slice(0, 30))));
    check('没有任何 user 消息被整段 transcript 污染',
      !(history.messages ?? []).some((m) => m.role === 'user' && m.content.includes('## user')));

    // bug 2 的回归：agent 必须在**项目目录**里运行（假 agent 回显进程 cwd）。
    // 真 pi 不回显 cwd，所以这条只在注入 `OD_PI_LAUNCHER` 假 agent 时有意义；
    // 否则跳过而不是报假红。
    if (process.env.OD_PI_LAUNCHER) {
      check('agent 在项目目录运行',
        text.includes('data-journey-page') && text.includes('projects') && text.includes('p1'),
        (text.match(/cwd=\S+/g) ?? []).join(' '));
    } else {
      process.stdout.write('SKIP agent 在项目目录运行（未注入假 agent，真 pi 不回显 cwd）\n');
    }
    const scope = await fetch(`http://127.0.0.1:${PORT}/api/projects/p1/workspace-scope`);
    const scopeBody = await scope.json();
    check('workspace-scope 是 200 且 scope=unbound', scope.status === 200 && scopeBody.scope === 'unbound');
  }

  for (const path of EXPECT_501) {
    const response = await fetch(`http://127.0.0.1:${PORT}${path}`);
    check(`${path} → 501（明确不做）`, response.status === 501, `实际 ${response.status}`);
  }

  const failures = results.filter((ok) => !ok).length;
  process.stdout.write(`\n${results.length - failures} / ${results.length} 通过\n`);
  process.exitCode = failures === 0 ? 0 : 1;
} finally {
  server.kill();
  await delay(300);
  rmSync(DATA, { recursive: true, force: true });
}
