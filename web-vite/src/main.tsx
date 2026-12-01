// 取代上游 apps/web/app/[[...slug]]/client-app.tsx（Next 壳）。
//
// 顺序必须与上游一致：错误处理器 → 可观测性 → 滚动接管 → 滚动实验，最后才挂 App。
// 这几行不是仪式：白屏检测器依赖它们先装好，否则首屏异常会被吞掉。
import { createRoot } from 'react-dom/client';

import { installErrorHandlers } from '../../web-vendor/apps/web/src/analytics/error-tracking';
import { MatrixLoader } from '../../web-vendor/apps/web/src/components/MatrixLoader';
import { installWebObservability } from '../../web-vendor/apps/web/src/observability/install';
import { installChatScrollExperiments } from '../../web-vendor/apps/web/src/runtime/chat-scroll-experiments';
import { installChatScrollTakeover } from '../../web-vendor/apps/web/src/runtime/chat-scroll-takeover';

import '../../web-vendor/apps/web/src/index.css';

installErrorHandlers();
installWebObservability();
installChatScrollTakeover();
installChatScrollExperiments();

const container = document.getElementById('root');
if (container === null) {
  throw new Error('缺少 #root 容器');
}

createRoot(container).render(
  <div className="od-loading-shell">
    <MatrixLoader />
    <span>Loading OpenDesign…</span>
  </div>,
);

// App 单独异步加载：与上游 dynamic(..., { ssr: false }) 等价，也避免把
// 首屏异常算到 index.css 头上。
void import('../../web-vendor/apps/web/src/App').then(({ App }) => {
  createRoot(container).render(<App />);
});
