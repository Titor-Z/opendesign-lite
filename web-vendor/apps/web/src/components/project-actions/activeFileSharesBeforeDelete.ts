import type { WorkspaceCollabContext } from '@open-design/contracts';
import { currentWorkspaceAccountGeneration, workspaceProjectHeaders } from '../../collab/workspace-identity';
import { isProjectShareHistory } from '../share/useProjectShareHistory';

/** Read only the exact HTML files targeted by a destructive file operation.
 * Unknown/unauthorized responses must never be presented as zero active links. */
export async function activeFileSharesBeforeDelete(
  projectId: string,
  filePaths: readonly string[],
  context: WorkspaceCollabContext | null | undefined,
): Promise<number | null> {
  const htmlPaths = new Set(filePaths.filter(path => /\.html?$/i.test(path)));
  if (htmlPaths.size === 0) return null;
  // od-patch: LM-002 无工作区身份时分享数返回 0，不抛错（见 docs/LocalModifications.md）
  // 本地单机构建没有工作区身份，也就不可能存在任何公开分享链接：
  // 返回 0（事实）而不是抛错。上游抛错会让删 HTML 文件也被拦下。
  // 偏差登记：rust/REPLAY.md 与 parity/replay-guard.mjs。
  if (!context) return 0;
  const generation = currentWorkspaceAccountGeneration();
  const response = await fetch(`/api/projects/${encodeURIComponent(projectId)}/share-state`, {
    cache: 'no-store', headers: workspaceProjectHeaders(context),
  });
  const history: unknown = response.ok ? await response.json() : null;
  if (generation !== currentWorkspaceAccountGeneration() || !isProjectShareHistory(history, projectId)) {
    throw new Error('share-state unavailable or account changed');
  }
  return history.publications.filter(row => row.status === 'active' && htmlPaths.has(row.sourceFilePath)).length;
}
