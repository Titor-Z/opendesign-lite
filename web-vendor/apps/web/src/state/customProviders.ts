// od-patch: LM-029 自定义提供方：把用户自建的厂商并入内置厂商候选集。
//
// 上游的「厂商」是写死的常量数组（`state/config.ts` 的 `KNOWN_PROVIDERS`），
// 且被 7 个协议绑死：不属于这 7 个协议的服务只能用 `value: ''` 的空选项手填，
// 不保存、不复用、不可命名。
//
// 这里把「用户自建的厂商」做成一份可持久化的条目（名称 / 协议 / Base URL /
// 模型清单 / 可选 API Key），并在读取侧与内置条目合并成同一候选集——
// 调用方（欢迎界面、设置页）不需要知道某个厂商来自内置还是用户。
//
// 设计约束（为什么不新增第 8 个协议）：daemon 侧的连通性测试与模型发现
// （`/api/test/connection`、`providers/provider-models.ts`）只认 `ApiProtocol`
// 的取值，允许「自定义协议」等于加一条没人实现的传输通道。

import type { ApiProtocol } from '../types';
import type { KnownProvider } from './config';
import { randomUUID } from '../utils/uuid';

/** 用户自建厂商的一条记录（存在 `AppConfig.customProviders` 里）。 */
export interface CustomProviderPreset {
  /** 稳定 id，用于编辑与删除时定位；不参与任何网络请求。 */
  id: string;
  /** 展示名（厂商下拉里的一行文字）。 */
  label: string;
  /** 协议类型。必须落在 `ApiProtocol` 内——它决定请求形状与测试路径。 */
  protocol: ApiProtocol;
  /** 接口根地址，例如 `https://api.example.com/v1`。 */
  baseUrl: string;
  /** 该厂商下用户会用到的模型 id 列表（首项作为默认选中）。 */
  models: string[];
  /** 可选的默认 API Key：选中该条目时预填到协议槽位，方便多厂商来回切。 */
  apiKey?: string;
  /** 可选的 API 版本号，仅 azure 协议使用。 */
  apiVersion?: string;
}

/** 自定义条目的 id 前缀，用于区分「来自用户的厂商」与内置厂商。 */
const CUSTOM_PROVIDER_ID_PREFIX = 'custom:';

/** 判断某个 id 是否属于自定义厂商。 */
export function isCustomProviderId(id: string): boolean {
  return id.startsWith(CUSTOM_PROVIDER_ID_PREFIX);
}

/** 生成一个新的自定义厂商 id。 */
export function newCustomProviderId(): string {
  return `${CUSTOM_PROVIDER_ID_PREFIX}${randomUUID()}`;
}

/**
 * 新建一条空白草稿（默认落在当前协议下），供对话框「新增」按钮使用。
 * 默认名留空，让必填校验能拦住没命名的条目。
 */
export function emptyCustomProviderDraft(protocol: ApiProtocol): CustomProviderPreset {
  return {
    id: newCustomProviderId(),
    label: '',
    protocol,
    baseUrl: '',
    models: [],
  };
}

/**
 * 解析用户输入的模型清单：逗号（中英文）、换行、空格分隔都接受。
 * 去空、去重、保序——重复项会让下拉里出现两个一样的选项。
 */
export function parseModelList(text: string): string[] {
  const seen = new Set<string>();
  const models: string[] = [];
  for (const raw of text.split(/[,，\n\r]+/u)) {
    const model = raw.trim();
    if (!model || seen.has(model)) continue;
    seen.add(model);
    models.push(model);
  }
  return models;
}

/** 把模型清单还原成输入框用的文本（每行一个，便于阅读与编辑）。 */
export function formatModelList(models: readonly string[]): string {
  return models.join('\n');
}

/** Base URL 是否是可用的 http(s) 绝对地址。 */
export function isValidBaseUrl(baseUrl: string): boolean {
  try {
    const parsed = new URL(baseUrl.trim());
    return parsed.protocol === 'http:' || parsed.protocol === 'https:';
  } catch {
    return false;
  }
}

/**
 * 条目是否可以被保存。
 *
 * 只有 Base URL 必填：本地自建网关常常不需要 Key（`requiresApiKey` 语义），
 * 模型清单也可以留空（用户仍可在下拉里临时输入模型 id）。
 */
export function isCustomProviderValid(preset: CustomProviderPreset): boolean {
  return preset.label.trim().length > 0 && isValidBaseUrl(preset.baseUrl);
}

/**
 * 把自定义条目转成与内置条目同构的 `KnownProvider`。
 *
 * 复用同一个类型，调用方就不必为「自定义」写第二套分支：
 * 厂商下拉、默认模型（`preferredModels[0]`）、Key 控制台链接都走原有逻辑。
 */
export function toKnownProvider(preset: CustomProviderPreset): KnownProvider {
  return {
    label: preset.label.trim() || preset.baseUrl.trim(),
    protocol: preset.protocol,
    baseUrl: preset.baseUrl.trim(),
    preferredModels: preset.models,
    customId: preset.id,
  };
}

/**
 * 合并候选集：自定义条目排在前面。
 *
 * 顺序有意义——`findProviderByBaseUrl` 取首个命中，用户显式添加的条目
 * 应当在同 URL 撞车时压过内置条目（否则「我加的厂商」永远选不中）。
 */
export function mergeProviderCatalog(
  builtIn: readonly KnownProvider[],
  custom: readonly CustomProviderPreset[] | undefined,
): KnownProvider[] {
  const customProviders = (custom ?? []).map(toKnownProvider);
  return [...customProviders, ...builtIn];
}

/** 取某个协议下的候选集（协议条切换时用）。 */
export function providersForProtocol(
  catalog: readonly KnownProvider[],
  protocol: ApiProtocol,
): KnownProvider[] {
  return catalog.filter((provider) => provider.protocol === protocol);
}

/**
 * 按 Base URL 找当前选中的厂商。
 *
 * azure 特殊：内置条目里有一条 `baseUrl === ''` 的代表「部署名直填」，
 * 用户一旦在 Base URL 输入框里写了任何东西就不该再命中它。
 */
export function findProviderByBaseUrl(
  catalog: readonly KnownProvider[],
  protocol: ApiProtocol,
  baseUrl: string | null | undefined,
): KnownProvider | null {
  const target = (baseUrl ?? '').trim();
  return (
    catalog.find(
      (provider) =>
        provider.protocol === protocol &&
        (provider.baseUrl === target ||
          (protocol === 'azure' && provider.baseUrl === '' && target !== '')),
    ) ?? null
  );
}

/** 从候选集里取出对应的自定义条目（非自定义返回 null）。 */
export function customPresetOf(
  provider: KnownProvider | null,
  custom: readonly CustomProviderPreset[] | undefined,
): CustomProviderPreset | null {
  if (!provider?.customId) return null;
  return (custom ?? []).find((preset) => preset.id === provider.customId) ?? null;
}

/**
 * 新增或更新一条自定义厂商。
 *
 * 同协议同 Base URL 视为「同一家」——用户重复添加时按更新处理，
 * 避免下拉里出现两条一模一样、却只有一条能命中 Key 的选项。
 */
export function upsertCustomProvider(
  list: readonly CustomProviderPreset[] | undefined,
  preset: CustomProviderPreset,
): CustomProviderPreset[] {
  const normalized: CustomProviderPreset = {
    ...preset,
    label: preset.label.trim(),
    baseUrl: preset.baseUrl.trim(),
    models: preset.models.map((model) => model.trim()).filter(Boolean),
    apiKey: preset.apiKey?.trim() ? preset.apiKey.trim() : undefined,
    apiVersion: preset.apiVersion?.trim() ? preset.apiVersion.trim() : undefined,
  };
  const current = [...(list ?? [])];
  const index = current.findIndex((item) => item.id === normalized.id);
  if (index >= 0) {
    current[index] = normalized;
    return current;
  }
  const duplicate = current.findIndex(
    (item) => item.protocol === normalized.protocol && item.baseUrl === normalized.baseUrl,
  );
  if (duplicate >= 0) {
    current[duplicate] = { ...normalized, id: current[duplicate]!.id };
    return current;
  }
  return [...current, normalized];
}

/** 删除一条自定义厂商（id 不存在时原样返回）。 */
export function removeCustomProvider(
  list: readonly CustomProviderPreset[] | undefined,
  id: string,
): CustomProviderPreset[] {
  return (list ?? []).filter((item) => item.id !== id);
}

/**
 * 归一化磁盘上读到的字段。
 *
 * 老配置没有这个字段（`undefined`）；被手改过的配置可能混进非法协议或缺字段，
 * 一律丢弃而不是抛错——配置读取失败会让整个应用起不来。
 */
export function normalizeCustomProviders(value: unknown): CustomProviderPreset[] {  if (!Array.isArray(value)) return [];
  const out: CustomProviderPreset[] = [];
  for (const entry of value) {
    if (!entry || typeof entry !== 'object') continue;
    const raw = entry as Partial<CustomProviderPreset>;
    if (typeof raw.protocol !== 'string' || typeof raw.baseUrl !== 'string') continue;
    const label = typeof raw.label === 'string' ? raw.label.trim() : '';
    const baseUrl = raw.baseUrl.trim();
    if (!label && !baseUrl) continue;
    out.push({
      id: typeof raw.id === 'string' && raw.id.trim() ? raw.id.trim() : newCustomProviderId(),
      label: label || baseUrl,
      protocol: raw.protocol as ApiProtocol,
      baseUrl,
      models: Array.isArray(raw.models)
        ? raw.models.filter((model): model is string => typeof model === 'string' && model.trim() !== '')
            .map((model) => model.trim())
        : [],
      apiKey: typeof raw.apiKey === 'string' && raw.apiKey.trim() ? raw.apiKey.trim() : undefined,
      apiVersion:
        typeof raw.apiVersion === 'string' && raw.apiVersion.trim()
          ? raw.apiVersion.trim()
          : undefined,
    });
  }
  return out;
}

/**
 * 自定义厂商清单的域对象（面向对象的入口）。
 *
 * 上面的纯函数是「算法」，这个类是「对象」：把同一份清单上的增删改查与候选集
 * 派生收敛到一个不可变值对象里，调用方不必自己拿着一数组四处传。
 *
 * 为什么不直接给 React 用可变实例：配置存在 `AppConfig`（一份 JSON），
 * 组件每次渲染都从 props 拿值，所以这里的方法一律**返回新实例**，
 * 与 React 的不可变数据流一致，也不会出现“两份真相”。
 */
export class CustomProviderRegistry {
  /** 当前清单（只读）。 */
  readonly presets: readonly CustomProviderPreset[];

  constructor(presets: readonly CustomProviderPreset[] | undefined) {
    this.presets = presets ?? [];
  }

  /** 是否为空（界面据此显示空态文案）。 */
  get isEmpty(): boolean {
    return this.presets.length === 0;
  }

  /** 按 id 取一条。 */
  byId(id: string): CustomProviderPreset | null {
    return this.presets.find((preset) => preset.id === id) ?? null;
  }

  /** 新增或更新一条，返回新实例（调用方负责持久化 `next.presets`）。 */
  upsert(preset: CustomProviderPreset): CustomProviderRegistry {
    return new CustomProviderRegistry(upsertCustomProvider(this.presets, preset));
  }

  /** 删除一条，返回新实例。 */
  remove(id: string): CustomProviderRegistry {
    return new CustomProviderRegistry(removeCustomProvider(this.presets, id));
  }

  /** 与内置厂商合并成同一候选集（自定义优先）。 */
  catalog(builtIn: readonly KnownProvider[]): KnownProvider[] {
    return mergeProviderCatalog(builtIn, this.presets);
  }

  /** 某协议下的候选集。 */
  forProtocol(builtIn: readonly KnownProvider[], protocol: ApiProtocol): KnownProvider[] {
    return providersForProtocol(this.catalog(builtIn), protocol);
  }

  /** 按 Base URL 定位当前选中的厂商（含内置）。 */
  findByBaseUrl(
    builtIn: readonly KnownProvider[],
    protocol: ApiProtocol,
    baseUrl: string | null | undefined,
  ): KnownProvider | null {
    return findProviderByBaseUrl(this.catalog(builtIn), protocol, baseUrl);
  }

  /** 某个已选中厂商对应的自定义条目（内置厂商返回 null）。 */
  presetOf(provider: KnownProvider | null): CustomProviderPreset | null {
    return customPresetOf(provider, this.presets);
  }
}
