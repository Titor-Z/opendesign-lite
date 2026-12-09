// 取代上游 apps/web/app/[[...slug]]/client-app.tsx（Next 壳）与 app/layout.tsx。
//
// 顺序必须与上游一致：
//   layout.tsx  → 先导入全部根级 CSS，再包两层 Provider（I18n / Analytics）
//   client-app  → 错误处理器 → 可观测性 → 滚动接管 → 滚动实验，最后挂 App
//
// 少导一个 CSS 就是「页面没样式」；少包一层 Provider，部分文案与埋点会抛错。
// 上游 layout.tsx 的导入清单（逐条对照，不要删减）：
//   @excalidraw/excalidraw/index.css
//   ../src/index.css
//   ../src/styles/home/index.css
//   ../src/components/TestCampaignModal.module.css
//   ../src/components/HoverTouchpointOverlay.module.css
//   ../src/components/ProductionCampaignBadge.module.css
//   ../src/components/OnboardingWelcome.module.css
import '@excalidraw/excalidraw/index.css';
import '../../web-vendor/apps/web/src/index.css';
import '../../web-vendor/apps/web/src/styles/home/index.css';
import '../../web-vendor/apps/web/src/components/TestCampaignModal.module.css';
import '../../web-vendor/apps/web/src/components/HoverTouchpointOverlay.module.css';
import '../../web-vendor/apps/web/src/components/ProductionCampaignBadge.module.css';
import '../../web-vendor/apps/web/src/components/OnboardingWelcome.module.css';

import { createRoot } from 'react-dom/client';
import { Component, type ReactNode } from 'react';

import { installErrorHandlers } from '../../web-vendor/apps/web/src/analytics/error-tracking';
import { AnalyticsProvider } from '../../web-vendor/apps/web/src/analytics/provider';
import { MatrixLoader } from '../../web-vendor/apps/web/src/components/MatrixLoader';
import { I18nProvider } from '../../web-vendor/apps/web/src/i18n';
import { installWebObservability } from '../../web-vendor/apps/web/src/observability/install';
import { installChatScrollExperiments } from '../../web-vendor/apps/web/src/runtime/chat-scroll-experiments';
import { installChatScrollTakeover } from '../../web-vendor/apps/web/src/runtime/chat-scroll-takeover';

installErrorHandlers();
installWebObservability();
installChatScrollTakeover();
installChatScrollExperiments();

const container = document.getElementById('root');
if (container === null) {
  throw new Error('缺少 #root 容器');
}

const root = createRoot(container);

/** 兜底错误边界：任何渲染异常都不应该变成白屏。 */
interface CrashBoundaryState {
  message: string;
}

class CrashBoundary extends Component<{ children: ReactNode }, CrashBoundaryState> {
  state: CrashBoundaryState = { message: '' };

  static getDerivedStateFromError(error: unknown): CrashBoundaryState {
    return { message: error instanceof Error ? error.message : String(error) };
  }

  componentDidCatch(error: unknown): void {
    // 保留原始错误到控制台，方便与 logs/client-diagnostics.jsonl 对时。
    console.error('[od] render crashed', error);
  }

  render(): ReactNode {
    if (!this.state.message) return this.props.children;
    return (
      <div className="od-loading-shell" style={{ padding: 24, fontFamily: 'system-ui, sans-serif' }}>
        <p>页面出错了。</p>
        <p style={{ opacity: 0.6, fontSize: 12, whiteSpace: 'pre-wrap' }}>{this.state.message}</p>
        <button type="button" onClick={() => window.location.reload()}>重新加载</button>
      </div>
    );
  }
}

/** 与上游 layout.tsx 相同的两层 Provider 包裹。 */
function Shell({ children }: { children: React.ReactNode }) {
  return (
    <I18nProvider>
      <AnalyticsProvider>
        <CrashBoundary>{children}</CrashBoundary>
      </AnalyticsProvider>
    </I18nProvider>
  );
}

root.render(
  <Shell>
    <div className="od-loading-shell">
      <MatrixLoader />
      <span>Loading OpenDesign…</span>
    </div>
  </Shell>,
);

// App 单独异步加载：与上游 dynamic(..., { ssr: false }) 等价。
//
// 关键差别（曾经的真 bug）：上游用 Next 的 `dynamic()`，它自带 chunk 加载失败
// 处理；我们手写 `import()` 时只写了 `.then()`，于是**任何一次**动态导入失败
// （重建后旧页面引用旧 chunk、瞬时网络错误、缓存过期）都会让这里永远不落地，
// 页面停在 loading 壳上——用户看到的就是白屏，且没有错误提示。
// 下面补三层：退避重试 → 会话内硬刷新一次 → 可读错误页。
const RELOAD_GUARD_KEY = 'od:chunk-reload-at';

async function loadApp(attempt = 0): Promise<void> {
  try {
    const { App } = await import('../../web-vendor/apps/web/src/App');
    root.render(
      <Shell>
        <App />
      </Shell>,
    );
  } catch (error) {
    if (attempt < 2) {
      await new Promise((resolve) => setTimeout(resolve, 300 * (attempt + 1)));
      return loadApp(attempt + 1);
    }
    // 最后手段：刷新一次，换掉指向已不存在 chunk 的那份 HTML。
    // 用会话级时间戳限流，避免刷新风暴。
    const last = Number(sessionStorage.getItem(RELOAD_GUARD_KEY) ?? '0');
    if (Date.now() - last > 10_000) {
      sessionStorage.setItem(RELOAD_GUARD_KEY, String(Date.now()));
      location.reload();
      return;
    }
    // 仍然失败：给出可读错误，而不是永远白屏。
    root.render(
      <Shell>
        <div className="od-loading-shell" style={{ padding: 24, fontFamily: 'system-ui, sans-serif' }}>
          <p>应用加载失败，请刷新页面重试。</p>
          <p style={{ opacity: 0.6, fontSize: 12 }}>
            {error instanceof Error ? error.message : String(error)}
          </p>
        </div>
      </Shell>,
    );
  }
}

void loadApp();
