import type { CSSProperties, Dispatch, SetStateAction } from 'react';
import { useI18n } from '../i18n';
import {
  ACCENT_SWATCHES,
  resolveAccentColor,
  resolveEffectiveTheme,
  resolveTheme,
} from '../state/appearance';
import { ACCENT_GROUND, contrastRatio, MIN_ACCENT_CONTRAST } from '../state/accent-contrast';
import type { AppConfig, AppTheme } from '../types';

/**
 * 设置 → 通用 → 外观。
 *
 * od-patch: LM-019 上游把这个区块整个删掉了（主题设置被移除、强调色选择器只剩
 * 持久化管线没有 UI）。这里恢复成三态主题 + 两个独立开关 + 9 色色板。
 * 三个开关的语义见 docs/Extensions.md EXT-008 与 docs/Design/DarkMode.md §3。
 *
 * 所有颜色都走 CSS 变量，区块内**没有一个字面色值**：
 * 它是 §9 清扫批次之外的新代码，从写下第一行起就必须守规则。
 */

/** 三态主题的展示顺序与文案键。 */
const THEME_OPTIONS: ReadonlyArray<{ value: AppTheme; labelKey: 'settings.themeSystem' | 'settings.themeLight' | 'settings.themeDark' }> = [
  { value: 'system', labelKey: 'settings.themeSystem' },
  { value: 'light', labelKey: 'settings.themeLight' },
  { value: 'dark', labelKey: 'settings.themeDark' },
];

export interface AppearanceSectionProps {
  cfg: AppConfig;
  setCfg: Dispatch<SetStateAction<AppConfig>>;
}

export function AppearanceSection({ cfg, setCfg }: AppearanceSectionProps) {
  const { t } = useI18n();

  const accentColor = resolveAccentColor(cfg.accentColor);
  const effectiveTheme = resolveEffectiveTheme(resolveTheme(cfg.theme));
  const useDefaultAccent = cfg.useDefaultAccent !== false;
  const autoAdapt = cfg.accentAutoAdapt !== false;

  // 关掉自动适配、又选了对比度不足的颜色时给一行提示。
  // 这里用「用户选框里那个色」而不是派生后的色——提示针对的是用户的选择。
  const lowContrast =
    !useDefaultAccent &&
    !autoAdapt &&
    contrastRatio(accentColor, ACCENT_GROUND[effectiveTheme]) < MIN_ACCENT_CONTRAST;

  /** 只改外观相关的几个字段，其余原样保留。 */
  const update = (patch: Partial<AppConfig>): void => {
    setCfg((current) => ({ ...current, ...patch }));
  };

  return (
    <section className="settings-section appearance-section">
      <div className="appearance-field">
        <span className="settings-general-label">{t('settings.theme')}</span>
        {/* 复用设置页已有的 `seg-control` 分段控件（与「执行模式」「通知声音」同一套），
            不另造一套主题切换控件：同一页里两种分段样式会让人以为是不同的东西。 */}
        <div
          className="seg-control"
          role="group"
          aria-label={t('settings.theme')}
          style={{ '--seg-cols': THEME_OPTIONS.length } as CSSProperties}
        >
          {THEME_OPTIONS.map((option) => {
            const active = resolveTheme(cfg.theme) === option.value;
            return (
              <button
                key={option.value}
                type="button"
                className={`seg-btn${active ? ' active' : ''}`}
                aria-pressed={active}
                onClick={() => update({ theme: option.value })}
              >
                <span className="seg-title">{t(option.labelKey)}</span>
              </button>
            );
          })}
        </div>
      </div>

      <button
        type="button"
        className={`toggle-row${useDefaultAccent ? ' on' : ''}`}
        role="switch"
        aria-checked={useDefaultAccent}
        onClick={() => update({ useDefaultAccent: !useDefaultAccent })}
      >
        <span className="toggle-row-text">
          <span className="toggle-row-label">{t('settings.useDefaultAccent')}</span>
          <span className="toggle-row-hint">{t('settings.useDefaultAccentHint')}</span>
        </span>
        <span className="toggle-row-switch" aria-hidden="true" />
      </button>

      {/* 开关关掉才露出色板：默认配色下摆一排色块只会让人以为要选。 */}
      {useDefaultAccent ? null : (
        <div className="appearance-field">
          <span className="settings-general-label">{t('settings.accentPalette')}</span>
          <div
            className="appearance-swatches"
            role="radiogroup"
            aria-label={t('settings.accentPalette')}
          >
            {ACCENT_SWATCHES.map((color) => {
              const active = accentColor === color;
              return (
                <button
                  key={color}
                  type="button"
                  role="radio"
                  aria-checked={active}
                  aria-label={color}
                  title={color}
                  className={`appearance-swatch${active ? ' is-active' : ''}`}
                  style={{ '--swatch-color': color } as CSSProperties}
                  onClick={() => update({ accentColor: color })}
                >
                  <span className="appearance-swatch-dot" />
                </button>
              );
            })}
          </div>
        </div>
      )}

      <button
        type="button"
        className={`toggle-row${autoAdapt ? ' on' : ''}`}
        role="switch"
        aria-checked={autoAdapt}
        onClick={() => update({ accentAutoAdapt: !autoAdapt })}
      >
        <span className="toggle-row-text">
          <span className="toggle-row-label">{t('settings.accentAutoAdapt')}</span>
          <span className="toggle-row-hint">{t('settings.accentAutoAdaptHint')}</span>
        </span>
        <span className="toggle-row-switch" aria-hidden="true" />
      </button>

      {lowContrast ? (
        <p className="appearance-warning" role="status">
          {t('settings.accentLowContrast')}
        </p>
      ) : null}

      {/* 实时样片：四层（底 / 边 / 正文 / 强调）都用变量，主题与强调色一变自己就跟着变，
          不需要把颜色算进 React state。 */}
      <div className="appearance-preview">
        <span className="appearance-preview-label">{t('settings.appearancePreview')}</span>
        <div className="appearance-preview-card">
          <span className="appearance-preview-title">Aa</span>
          <span className="appearance-preview-text">Aa</span>
          <span className="appearance-preview-accent">{t('settings.appearancePreview')}</span>
        </div>
      </div>
    </section>
  );
}
