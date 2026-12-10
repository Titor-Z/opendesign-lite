// 自定义提供方域对象的自检（无框架、无构建，直接跑）。
//
// 为什么用脚本而不是单测框架：本仓前端没有测试运行器，而
// `web-vendor/apps/web/src/state/customProviders.ts` 是**零 UI 依赖**的纯逻辑，
// Node 24 的类型剥离可以直接 import 它（与 `parity/check-dark.mjs` 同一手法）。
// 这样「候选集合并 / 同 URL 去重 / 脏数据归一」这些真正会出错的地方能在 CI 里跑。
//
// 用法：node parity/check-custom-providers.mjs
import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

// Node 的 ESM 解析要求写明扩展名，而仓库源码用的是打包器口径（省略 `.ts`）。
// 这里装一个最小的 resolve 钩子：解析失败且是无扩展名的相对路径时补 `.ts`。
// 只影响本脚本，不改源码里的 import 写法。
registerHooks({
  resolve(specifier, context, nextResolve) {
    try {
      return nextResolve(specifier, context);
    } catch (error) {
      if (error?.code !== 'ERR_MODULE_NOT_FOUND' || !specifier.startsWith('.')) throw error;
      return nextResolve(`${specifier}.ts`, context);
    }
  },
});

const MODULE = path.resolve('web-vendor/apps/web/src/state/customProviders.ts');
const state = await import(pathToFileURL(MODULE).href);

const {
  CustomProviderRegistry,
  emptyCustomProviderDraft,
  isCustomProviderValid,
  isValidBaseUrl,
  normalizeCustomProviders,
  parseModelList,
  upsertCustomProvider,
  removeCustomProvider,
  findProviderByBaseUrl,
} = state;

/** 两个内置厂商（只用得到 label/protocol/baseUrl/preferredModels）。 */
const BUILT_IN = [
  {
    label: 'Anthropic (Claude)',
    protocol: 'anthropic',
    baseUrl: 'https://api.anthropic.com',
    preferredModels: ['claude-sonnet-4-5'],
  },
  {
    label: 'OpenAI',
    protocol: 'openai',
    baseUrl: 'https://api.openai.com/v1',
    preferredModels: ['gpt-4o'],
  },
];

/** 一条典型的自定义厂商（与用户实际会填的形状一致）。 */
function demoPreset(overrides = {}) {
  return {
    id: 'custom:demo',
    label: '我的自建网关',
    protocol: 'openai',
    baseUrl: 'https://gw.example.com/v1',
    models: ['my-model-a', 'my-model-b'],
    apiKey: 'sk-demo',
    ...overrides,
  };
}

let checks = 0;
/** 断言并计数（失败会直接抛错，脚本以非零退出）。 */
function check(name, run) {
  run();
  checks += 1;
  console.log(`  ok  ${name}`);
}

check('模型清单解析接受中英文逗号与换行，并去重去空', () => {
  assert.deepEqual(parseModelList('a, b，c\nb\n\n d '), ['a', 'b', 'c', 'd']);
});

check('Base URL 只接受 http(s) 绝对地址', () => {
  assert.equal(isValidBaseUrl('https://x.example.com/v1'), true);
  assert.equal(isValidBaseUrl('http://127.0.0.1:8080'), true);
  assert.equal(isValidBaseUrl('x.example.com'), false);
  assert.equal(isValidBaseUrl(''), false);
});

check('名称或 URL 缺失即不可保存', () => {
  assert.equal(isCustomProviderValid(demoPreset()), true);
  assert.equal(isCustomProviderValid(demoPreset({ label: '  ' })), false);
  assert.equal(isCustomProviderValid(demoPreset({ baseUrl: 'nope' })), false);
});

check('新增后进入候选集，且排在内置条目之前（同 URL 优先命中用户那条）', () => {
  const registry = new CustomProviderRegistry([]).upsert(demoPreset());
  assert.equal(registry.presets.length, 1);
  const openai = registry.forProtocol(BUILT_IN, 'openai');
  assert.deepEqual(
    openai.map((provider) => provider.label),
    ['我的自建网关', 'OpenAI'],
  );
  // 自定义条目转成 KnownProvider 后，默认模型取清单首项。
  assert.deepEqual(openai[0].preferredModels, ['my-model-a', 'my-model-b']);
  assert.equal(openai[0].customId, 'custom:demo');
});

check('同 id 编辑是原地替换，不会产生第二条', () => {
  const registry = new CustomProviderRegistry([])
    .upsert(demoPreset())
    .upsert(demoPreset({ label: '改过的名字' }));
  assert.equal(registry.presets.length, 1);
  assert.equal(registry.presets[0].label, '改过的名字');
});

check('同协议同 URL 重复添加按更新处理（保留原 id）', () => {
  const registry = new CustomProviderRegistry([]).upsert(demoPreset());
  const merged = upsertCustomProvider(registry.presets, demoPreset({ id: 'custom:other', label: '别名' }));
  assert.equal(merged.length, 1);
  assert.equal(merged[0].id, 'custom:demo');
  assert.equal(merged[0].label, '别名');
});

check('删除只影响目标条目', () => {
  const list = upsertCustomProvider([], demoPreset());
  const second = upsertCustomProvider(list, demoPreset({
    id: 'custom:second',
    baseUrl: 'https://gw2.example.com/v1',
  }));
  const left = removeCustomProvider(second, 'custom:demo');
  assert.deepEqual(left.map((preset) => preset.id), ['custom:second']);
});

check('按 URL 定位：自定义条目能命中，且能取回它自己的 Key', () => {
  const registry = new CustomProviderRegistry([demoPreset()]);
  const provider = registry.findByBaseUrl(BUILT_IN, 'openai', 'https://gw.example.com/v1');
  assert.equal(provider?.label, '我的自建网关');
  assert.equal(registry.presetOf(provider)?.apiKey, 'sk-demo');
  // 内置厂商不该被识别成自定义（否则设置页会给它显示「编辑/删除」）。
  const builtIn = registry.findByBaseUrl(BUILT_IN, 'anthropic', 'https://api.anthropic.com');
  assert.equal(registry.presetOf(builtIn), null);
});

check('协议隔离：同一个 URL 在别的协议下不该命中', () => {
  const registry = new CustomProviderRegistry([demoPreset()]);
  assert.equal(registry.findByBaseUrl(BUILT_IN, 'anthropic', 'https://gw.example.com/v1'), null);
});

check('脏配置被丢弃而不是让应用起不来', () => {
  const normalized = normalizeCustomProviders([
    null,
    'not-an-object',
    { protocol: 'openai' }, // 缺 baseUrl
    { baseUrl: 'https://ok.example.com' }, // 缺 protocol
    { protocol: 'openai', baseUrl: ' https://ok2.example.com ', label: '  ' },
  ]);
  assert.equal(normalized.length, 1);
  assert.equal(normalized[0].baseUrl, 'https://ok2.example.com');
  // 没名字时用 URL 兜底，下拉里才不会出现空白行。
  assert.equal(normalized[0].label, 'https://ok2.example.com');
  assert.match(normalized[0].id, /^custom:/);
});

check('非数组 / 缺字段的旧配置归一成空清单', () => {
  assert.deepEqual(normalizeCustomProviders(undefined), []);
  assert.deepEqual(normalizeCustomProviders({}), []);
  assert.deepEqual(normalizeCustomProviders('[]'), []);
});

check('空白草稿落在当前协议下，且不可直接保存', () => {
  const draft = emptyCustomProviderDraft('google');
  assert.equal(draft.protocol, 'google');
  assert.equal(isCustomProviderValid(draft), false);
  assert.match(draft.id, /^custom:/);
});

check('注册表是不可变值对象：每次变更返回新实例', () => {
  const empty = new CustomProviderRegistry(undefined);
  const filled = empty.upsert(demoPreset());
  assert.equal(empty.isEmpty, true);
  assert.equal(filled.isEmpty, false);
  assert.notEqual(empty, filled);
});

check('findProviderByBaseUrl 的 azure 特殊分支仍成立（空 URL 代表“直填部署名”）', () => {
  const azure = [{
    label: 'Azure OpenAI',
    protocol: 'azure',
    baseUrl: '',
    preferredModels: ['gpt-4o'],
  }];
  // 用户把部署名直接填在 Base URL 输入框里时，仍然算选中了 Azure 预设。
  assert.equal(
    findProviderByBaseUrl(azure, 'azure', 'my-deployment')?.label,
    'Azure OpenAI',
  );
  // 空值也命中（与改动前的 EntryShell/SettingsDialog 判据一致）。
  assert.equal(findProviderByBaseUrl(azure, 'azure', '')?.label, 'Azure OpenAI');
  // 别的协议下不该命中。
  assert.equal(findProviderByBaseUrl(azure, 'openai', 'my-deployment'), null);
});

console.log(`自定义提供方自检通过：${checks} 项`);
