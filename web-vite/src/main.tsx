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

/** 与上游 layout.tsx 相同的两层 Provider 包裹。 */
function Shell({ children }: { children: React.ReactNode }) {
  return (
    <I18nProvider>
      <AnalyticsProvider>{children}</AnalyticsProvider>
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
void import('../../web-vendor/apps/web/src/App').then(({ App }) => {
  root.render(
    <Shell>
      <App />
    </Shell>,
  );
});
