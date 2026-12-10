// od-patch: LM-029 自定义提供方管理对话框（欢迎界面与设置页共用）。
//
// 上游没有这个界面：它的厂商清单是写死的常量，用户只能从里面挑。
// 这里把「用户自建的厂商」做成可增删改的一等公民：名称 / 协议 / Base URL /
// 模型清单 /（可选）API Key。
//
// 为什么不做成「第 8 种协议」：请求形状由协议决定，daemon 侧的连通性测试与
// 模型发现只认既有 `ApiProtocol` 取值，多一种协议等于多一条没人实现的通道。

import { useEffect, useMemo, useState } from 'react';
import {
  Button,
  Dialog,
  DialogDescription,
  DialogFooter,
  DialogTitle,
} from '@open-design/components';
import { useT } from '../i18n';
import type { ApiProtocol } from '../types';
import { API_PROTOCOL_TABS } from '../state/apiProtocols';
import {
  emptyCustomProviderDraft,
  formatModelList,
  isCustomProviderValid,
  isValidBaseUrl,
  parseModelList,
  removeCustomProvider,
  upsertCustomProvider,
  type CustomProviderPreset,
} from '../state/customProviders';
import styles from './CustomProvidersDialog.module.css';

interface Props {
  open: boolean;
  /** 当前协议：点「新增」时作为默认值，省一次选择。 */
  protocol: ApiProtocol;
  /** 已保存的自定义厂商清单（`cfg.customProviders`）。 */
  providers: readonly CustomProviderPreset[];
  /** 保存后的整份清单（调用方负责持久化到配置）。 */
  onChange: (next: CustomProviderPreset[]) => void;
  onClose: () => void;
}

/** 表单里的脏草稿（模型用一段文本编辑，保存时才解析成数组）。 */
interface DraftState {
  id: string;
  label: string;
  protocol: ApiProtocol;
  baseUrl: string;
  modelsText: string;
  apiKey: string;
  apiVersion: string;
}

/** 把已保存条目还原成表单草稿。 */
function draftFromPreset(preset: CustomProviderPreset): DraftState {
  return {
    id: preset.id,
    label: preset.label,
    protocol: preset.protocol,
    baseUrl: preset.baseUrl,
    modelsText: formatModelList(preset.models),
    apiKey: preset.apiKey ?? '',
    apiVersion: preset.apiVersion ?? '',
  };
}

/** 空白草稿（「新增」按钮）。 */
function draftFromEmpty(protocol: ApiProtocol): DraftState {
  const preset = emptyCustomProviderDraft(protocol);
  return { ...draftFromPreset(preset), id: preset.id };
}

/** 表单草稿 → 待保存条目。 */
function presetFromDraft(draft: DraftState): CustomProviderPreset {
  return {
    id: draft.id,
    label: draft.label,
    protocol: draft.protocol,
    baseUrl: draft.baseUrl,
    models: parseModelList(draft.modelsText),
    apiKey: draft.apiKey.trim() ? draft.apiKey : undefined,
    apiVersion: draft.protocol === 'azure' && draft.apiVersion.trim()
      ? draft.apiVersion
      : undefined,
  };
}

/**
 * 自定义提供方管理对话框。
 *
 * 只有一个表单：编辑既有条目与新增条目共用它（`draft` 的 id 决定是更新还是新增），
 * 避免「列表 + 弹窗 + 再弹窗」的三层结构。
 */
export function CustomProvidersDialog({ open, protocol, providers, onChange, onClose }: Props) {
  const t = useT();
  const [draft, setDraft] = useState<DraftState>(() => draftFromEmpty(protocol));
  const [editing, setEditing] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // 每次打开都回到「新增」态：上一次的编辑残留会让用户误以为在改别的条目。
  useEffect(() => {
    if (!open) return;
    setDraft(draftFromEmpty(protocol));
    setEditing(false);
    setError(null);
  }, [open, protocol]);

  const validationMessage = useMemo(() => {
    if (!draft.label.trim()) return t('settings.customProviderInvalidName');
    if (!isValidBaseUrl(draft.baseUrl)) return t('settings.customProviderInvalidUrl');
    return null;
  }, [draft.label, draft.baseUrl, t]);

  if (!open) return null;

  const startAdd = () => {
    setDraft(draftFromEmpty(protocol));
    setEditing(true);
    setError(null);
  };

  const startEdit = (preset: CustomProviderPreset) => {
    setDraft(draftFromPreset(preset));
    setEditing(true);
    setError(null);
  };

  const cancelEdit = () => {
    setDraft(draftFromEmpty(protocol));
    setEditing(false);
    setError(null);
  };

  const save = () => {
    const preset = presetFromDraft(draft);
    if (!isCustomProviderValid(preset)) {
      setError(validationMessage ?? t('settings.customProviderInvalidName'));
      return;
    }
    onChange(upsertCustomProvider(providers, preset));
    setDraft(draftFromEmpty(protocol));
    setEditing(false);
    setError(null);
  };

  const remove = (preset: CustomProviderPreset) => {
    onChange(removeCustomProvider(providers, preset.id));
    if (draft.id === preset.id) cancelEdit();
  };

  return (
    <Dialog
      className={`modal-confirm ${styles.dialog}`}
      role="dialog"
      onClose={onClose}
      closeOnEscape
      ariaLabelledBy="custom-providers-title"
      data-testid="custom-providers-dialog"
    >
      <DialogTitle id="custom-providers-title">{t('settings.customProvidersTitle')}</DialogTitle>
      <DialogDescription>{t('settings.customProvidersHint')}</DialogDescription>

      <div className={styles.list}>
        {providers.length === 0 ? (
          <p className={styles.empty}>{t('settings.customProvidersEmpty')}</p>
        ) : (
          providers.map((preset) => (
            <div className={styles.row} key={preset.id}>
              <div className={styles.rowMain}>
                <strong>{preset.label}</strong>
                <span className={styles.rowMeta}>
                  {`${preset.protocol} · ${preset.baseUrl}`}
                </span>
                {preset.models.length > 0 ? (
                  <span className={styles.rowMeta}>{preset.models.join(', ')}</span>
                ) : null}
              </div>
              <div className={styles.rowActions}>
                <button type="button" className={styles.linkButton} onClick={() => startEdit(preset)}>
                  {t('settings.customProviderEdit')}
                </button>
                <button type="button" className={styles.linkButton} onClick={() => remove(preset)}>
                  {t('settings.customProviderDelete')}
                </button>
              </div>
            </div>
          ))
        )}
      </div>

      {editing ? (
        <div className={styles.form}>
          <label className={styles.field}>
            <span className={styles.fieldLabel}>{t('settings.customProviderName')}</span>
            <input
              type="text"
              value={draft.label}
              placeholder={t('settings.customProviderNamePlaceholder')}
              onChange={(event) => setDraft((current) => ({ ...current, label: event.target.value }))}
            />
          </label>
          <label className={styles.field}>
            <span className={styles.fieldLabel}>{t('settings.customProviderProtocol')}</span>
            <select
              value={draft.protocol}
              onChange={(event) =>
                setDraft((current) => ({ ...current, protocol: event.target.value as ApiProtocol }))}
            >
              {API_PROTOCOL_TABS.map((tab) => (
                <option key={tab.id} value={tab.id}>{tab.title}</option>
              ))}
            </select>
          </label>
          <label className={styles.field}>
            <span className={styles.fieldLabel}>{t('settings.baseUrl')}</span>
            <input
              type="url"
              inputMode="url"
              value={draft.baseUrl}
              placeholder="https://api.example.com/v1"
              onChange={(event) =>
                setDraft((current) => ({ ...current, baseUrl: event.target.value }))}
            />
          </label>
          {draft.protocol === 'azure' ? (
            <label className={styles.field}>
              <span className={styles.fieldLabel}>{t('settings.apiVersion')}</span>
              <input
                type="text"
                value={draft.apiVersion}
                onChange={(event) =>
                  setDraft((current) => ({ ...current, apiVersion: event.target.value }))}
              />
            </label>
          ) : null}
          <label className={styles.field}>
            <span className={styles.fieldLabel}>{t('settings.customProviderApiKeyOptional')}</span>
            <input
              type="password"
              value={draft.apiKey}
              onChange={(event) =>
                setDraft((current) => ({ ...current, apiKey: event.target.value }))}
            />
            <span className={styles.fieldHint}>{t('settings.customProviderApiKeyHint')}</span>
          </label>
          <label className={`${styles.field} ${styles.fieldWide}`}>
            <span className={styles.fieldLabel}>{t('settings.customProviderModels')}</span>
            <textarea
              rows={4}
              value={draft.modelsText}
              onChange={(event) =>
                setDraft((current) => ({ ...current, modelsText: event.target.value }))}
            />
            <span className={styles.fieldHint}>{t('settings.customProviderModelsHint')}</span>
          </label>
          {error ? <p className={styles.error} role="alert">{error}</p> : null}
          <DialogFooter className={styles.actions}>
            <Button type="button" onClick={cancelEdit}>{t('common.cancel')}</Button>
            <Button type="button" onClick={save} disabled={Boolean(validationMessage)}>
              {t('settings.customProviderSave')}
            </Button>
          </DialogFooter>
        </div>
      ) : (
        <DialogFooter className={styles.actions}>
          <Button type="button" onClick={onClose}>{t('common.cancel')}</Button>
          <Button type="button" onClick={startAdd}>{t('settings.customProvidersAdd')}</Button>
        </DialogFooter>
      )}
    </Dialog>
  );
}
