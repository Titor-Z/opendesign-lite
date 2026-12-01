//! 项目显示状态的合成。
//!
//! 一比一移植上游两处小逻辑：
//! * `apps/daemon/src/server.ts` 的 `normalizeProjectDisplayStatus` /
//!   `composeProjectDisplayStatus`
//! * `apps/daemon/src/routes/project/index.ts` 的 `brandAwareProjectStatus`
//!
//! 它们是 `GET /api/projects` 与 `GET /api/projects/:id` 响应的核心，也是
//! 前端列表上那个小圆点颜色的唯一来源。

use serde::{Deserialize, Serialize};

/// 项目显示状态。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectStatus {
    /// 状态值。
    pub value: String,
    /// 最近一次更新时间。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<i64>,
    /// 关联的运行标识。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run_id: Option<String>,
}

impl ProjectStatus {
    /// 只看值的构造。
    pub fn new(value: &str) -> Self {
        ProjectStatus {
            value: value.to_string(),
            updated_at: None,
            run_id: None,
        }
    }
}

/// 上游 `normalizeProjectDisplayStatus`：`starting` / `queued` 都算 `running`。
pub fn normalize_project_display_status(status: &str) -> &str {
    match status {
        "starting" | "queued" => "running",
        other => other,
    }
}

/// 上游 `composeProjectDisplayStatus`。
///
/// 注意判定顺序：先看「已成功但仍在等用户输入」，再谈归一化。反过来写会把
/// `starting` 先变成 `running`，`awaiting_input` 就永远出不来。
pub fn compose_project_display_status(
    base: &ProjectStatus,
    awaiting_input: &dyn Fn(&str) -> bool,
    project_id: &str,
) -> ProjectStatus {
    if base.value == "succeeded" && awaiting_input(project_id) {
        return ProjectStatus {
            value: "awaiting_input".to_string(),
            updated_at: base.updated_at,
            run_id: base.run_id.clone(),
        };
    }
    ProjectStatus {
        value: normalize_project_display_status(&base.value).to_string(),
        updated_at: base.updated_at,
        run_id: base.run_id.clone(),
    }
}

/// 品牌项目的元数据（只取判定需要的字段）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrandMeta {
    /// 品牌侧状态：`ready` / `failed` / `needs_input` / 其它（当作 `extracting`）。
    pub status: String,
    /// 更新时间。
    pub updated_at: i64,
}

/// 上游 `brandAwareProjectStatus`：只有 `not_started` 的项目才借用品牌状态。
pub fn brand_aware_project_status(
    status: &ProjectStatus,
    project_metadata_kind: Option<&str>,
    project_brand_id: Option<&str>,
    brand_meta: Option<&BrandMeta>,
) -> ProjectStatus {
    if status.value != "not_started" {
        return status.clone();
    }
    if project_metadata_kind != Some("brand") {
        return status.clone();
    }
    let Some(brand_id) = project_brand_id else {
        return status.clone();
    };
    if brand_id.is_empty() {
        return status.clone();
    }
    let Some(meta) = brand_meta else {
        return status.clone();
    };
    let mapped = match meta.status.as_str() {
        "ready" => "succeeded",
        "failed" => "failed",
        "needs_input" => "awaiting_input",
        // 'extracting' 与一切未知值都按运行中处理。
        _ => "running",
    };
    ProjectStatus {
        value: mapped.to_string(),
        updated_at: status.updated_at.or(Some(meta.updated_at)),
        run_id: status.run_id.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none(_: &str) -> bool {
        false
    }

    #[test]
    fn starting_and_queued_normalize_to_running() {
        assert_eq!(normalize_project_display_status("starting"), "running");
        assert_eq!(normalize_project_display_status("queued"), "running");
        assert_eq!(normalize_project_display_status("succeeded"), "succeeded");
    }

    #[test]
    fn succeeded_awaiting_input_wins_over_normalization() {
        let base = ProjectStatus {
            value: "succeeded".to_string(),
            updated_at: Some(7),
            run_id: Some("r1".to_string()),
        };
        let status = compose_project_display_status(&base, &|id| id == "p1", "p1");
        assert_eq!(status.value, "awaiting_input");
        // 其余字段原样带过去（上游用 `...baseStatus`）。
        assert_eq!(status.updated_at, Some(7));
        assert_eq!(status.run_id.as_deref(), Some("r1"));
    }

    #[test]
    fn starting_still_reaches_running() {
        let base = ProjectStatus::new("starting");
        assert_eq!(
            compose_project_display_status(&base, &none, "p1").value,
            "running"
        );
    }

    #[test]
    fn awaiting_input_does_not_override_running() {
        let base = ProjectStatus::new("running");
        assert_eq!(
            compose_project_display_status(&base, &|_| true, "p1").value,
            "running"
        );
    }

    #[test]
    fn brand_status_only_for_not_started_brand_projects() {
        let base = ProjectStatus::new("not_started");
        let meta = BrandMeta {
            status: "ready".to_string(),
            updated_at: 42,
        };
        let status = brand_aware_project_status(&base, Some("brand"), Some("b1"), Some(&meta));
        assert_eq!(status.value, "succeeded");
        assert_eq!(status.updated_at, Some(42));

        // 非品牌项目不借用。
        assert_eq!(
            brand_aware_project_status(&base, Some("design"), Some("b1"), Some(&meta)).value,
            "not_started"
        );
        // 已有状态的项目不借用。
        assert_eq!(
            brand_aware_project_status(
                &ProjectStatus::new("running"),
                Some("brand"),
                Some("b1"),
                Some(&meta)
            )
            .value,
            "running"
        );
        // 品牌元数据缺失时保持原样。
        assert_eq!(
            brand_aware_project_status(&base, Some("brand"), Some("b1"), None).value,
            "not_started"
        );
    }

    #[test]
    fn unknown_brand_status_is_running() {
        let meta = BrandMeta {
            status: "extracting".to_string(),
            updated_at: 1,
        };
        let status = brand_aware_project_status(
            &ProjectStatus::new("not_started"),
            Some("brand"),
            Some("b"),
            Some(&meta),
        );
        assert_eq!(status.value, "running");
    }
}
