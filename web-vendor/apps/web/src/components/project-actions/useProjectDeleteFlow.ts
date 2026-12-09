import { useCallback, useRef, useState } from 'react';
import type { WorkspaceCollabContext } from '@open-design/contracts';
import type { TrackingProjectCollectionPage } from '@open-design/contracts/analytics';

import { useAnalytics } from '../../analytics/provider';
import { trackWorkspaceProjectActionResult } from '../../analytics/events';
import {
  stableAnalyticsRequestErrorCode,
  workspaceAnalyticsDimensions,
} from '../../analytics/workspace';
import type { Project } from '../../types';
import { useProjectShareHistoryState } from '../share/useProjectShareHistory';
import { currentWorkspaceAccountGeneration } from '../../collab/workspace-identity';

/** Return `false` (or reject) when the daemon refused or the request failed;
 *  anything else means the project is gone. */
export type ProjectDeleteHandler = (id: string) => Promise<boolean | void> | boolean | void;

/**
 * The confirm → request → settle state behind {@link ProjectDeleteConfirmDialog},
 * shared by the project cards and the rail rows so both surfaces delete
 * through one path with one analytics story.
 *
 * `commit` never runs twice for one confirmation (`pending` gates it), and a
 * falsy result keeps the dialog open with `failed` set — a 403 or a dropped
 * request must not close the dialog as if the project were gone
 * (recvqbh189zBY6).
 */
export function useProjectDeleteFlow(input: {
  onDelete?: ProjectDeleteHandler;
  analyticsPage: TrackingProjectCollectionPage;
  workspaceContext: WorkspaceCollabContext | null | undefined;
}) {
  const { onDelete, analyticsPage, workspaceContext } = input;
  const analytics = useAnalytics();
  const [target, setTarget] = useState<Project | null>(null);
  const [pending, setPending] = useState(false);
  const inFlight = useRef(false);
  const [failed, setFailed] = useState(false);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const accountGeneration = currentWorkspaceAccountGeneration();
  const { history, status } = useProjectShareHistoryState(target && workspaceContext ? target.id : undefined, workspaceContext, 'delete-confirmation');
  const shareReadStatus = target && !workspaceContext ? 'ready' : status;
  // od-patch: LM-004 无工作区时 shareReadStatus=ready、activeShareCount=0（见 docs/LocalModifications.md）
  // 本地单机构建没有工作区身份时，分享状态恒为「零分享」（rust/SURFACE.md：
  // 无工作区是事实，不是故障）。上游在这里强制 error，会让删除按钮永久禁用，
  // 项目永远删不掉。最终授权仍由 daemon 的 DELETE 端点负责。
  // 偏差登记：rust/REPLAY.md 与 parity/replay-guard.mjs。
  const activeShareCount = history
    ? history.publications.filter(publication => publication.status === 'active').length
    : workspaceContext ? null : 0;

  const request = useCallback((project: Project) => {
    setFailed(false);
    setErrorMessage(null);
    setTarget(project);
  }, []);

  const cancel = useCallback(() => {
    if (pending) return;
    setTarget(null);
    setFailed(false);
    setErrorMessage(null);
  }, [pending]);

  const commit = useCallback(async () => {
    if (!target || !onDelete || pending || inFlight.current || shareReadStatus !== 'ready' || activeShareCount === null
      || accountGeneration !== currentWorkspaceAccountGeneration()) return;
    inFlight.current = true;
    const startedAt = performance.now();
    const workspaceDimensions = workspaceAnalyticsDimensions(workspaceContext);
    setFailed(false);
    setErrorMessage(null);
    setPending(true);
    try {
      const result = await onDelete(target.id);
      if (result === false) {
        trackWorkspaceProjectActionResult(analytics.track, {
          page_name: analyticsPage,
          area: 'project_collection',
          action: 'delete',
          result: 'failed',
          requested_count: 1,
          succeeded_count: 0,
          failed_count: 1,
          duration_ms: Math.round(performance.now() - startedAt),
          error_code: 'request_failed',
          ...workspaceDimensions,
        });
        setFailed(true);
        return;
      }
      setTarget(null);
      trackWorkspaceProjectActionResult(analytics.track, {
        page_name: analyticsPage,
        area: 'project_collection',
        action: 'delete',
        result: 'success',
        requested_count: 1,
        succeeded_count: 1,
        failed_count: 0,
        duration_ms: Math.round(performance.now() - startedAt),
        ...workspaceDimensions,
      });
    } catch (err) {
      console.warn('[useProjectDeleteFlow] delete project failed:', err);
      setFailed(true);
      setErrorMessage(err instanceof Error ? err.message : null);
      trackWorkspaceProjectActionResult(analytics.track, {
        page_name: analyticsPage,
        area: 'project_collection',
        action: 'delete',
        result: 'failed',
        requested_count: 1,
        succeeded_count: 0,
        failed_count: 1,
        duration_ms: Math.round(performance.now() - startedAt),
        error_code: stableAnalyticsRequestErrorCode(err),
        ...workspaceDimensions,
      });
    } finally {
      inFlight.current = false;
      setPending(false);
    }
  }, [activeShareCount, accountGeneration, analytics.track, analyticsPage, onDelete, pending, shareReadStatus, target, workspaceContext]);

  return { target, pending, failed, errorMessage, activeShareCount, shareReadStatus, request, cancel, commit };
}
