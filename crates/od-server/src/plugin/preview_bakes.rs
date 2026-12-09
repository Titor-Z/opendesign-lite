//! 拆包预览注入（对齐 `apps/daemon/src/plugins/plugin-preview-bakes.ts`）。
//!
//! 首页卡片想用「海报 + 悬停播放」而不是实跑一个 HTML 页面，所以列表接口会把
//! `manifest.od.bakedPreview = { poster, video, holdMs? }` 挂到记录上。
//! **这是独立字段**：`od.preview` 原样保留，详情弹窗仍渲染真页面。
//!
//! 片子位置三条优先级（与上游一致）：显式 base URL 覆盖 → 本地有片子走
//! `/api/plugin-previews` → 都没有就走公共 CDN 常量。

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{Map, Value, json};

use super::{PLUGIN_PREVIEWS_ROUTE, PREVIEWS_MANIFEST, PREVIEW_PUBLIC_BASE};

/// 一条拆包预览条目。
#[derive(Debug, Clone)]
pub struct BakedPreview {
    pub poster: String,
    pub video: String,
    pub hold_ms: Option<i64>,
}

/// 读 `plugin-previews/manifest.json` 的 `previews` 表；缺失或损坏返回空。
pub fn load_manifest(path: &Path) -> BTreeMap<String, Value> {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return BTreeMap::new();
    };
    let Ok(parsed) = serde_json::from_str::<Value>(&raw) else {
        return BTreeMap::new();
    };
    parsed
        .get("previews")
        .and_then(Value::as_object)
        .map(|entries| {
            entries
                .iter()
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect()
        })
        .unwrap_or_default()
}

/// 计算某个插件的拆包预览块（`video`/`poster` 缺一不可）。
pub fn baked_preview_block(
    plugin_id: &str,
    previews: &BTreeMap<String, Value>,
    previews_dir: &Path,
) -> Option<BakedPreview> {
    let entry = previews.get(plugin_id)?;
    let video = entry.get("video").and_then(Value::as_str)?;
    let poster = entry.get("poster").and_then(Value::as_str)?;
    let on_disk = previews_dir.join(video).is_file() && previews_dir.join(poster).is_file();
    let base = if on_disk {
        PLUGIN_PREVIEWS_ROUTE.to_string()
    } else {
        preview_base_from_env_or_default()
    };
    Some(BakedPreview {
        poster: format!("{base}/{poster}"),
        video: format!("{base}/{video}"),
        hold_ms: entry.get("holdMs").and_then(Value::as_i64),
    })
}

/// `OD_PLUGIN_PREVIEWS_BASE_URL` 覆盖，否则公共 CDN。
fn preview_base_from_env_or_default() -> String {
    std::env::var("OD_PLUGIN_PREVIEWS_BASE_URL")
        .ok()
        .map(|value| value.trim_end_matches('/').to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| PREVIEW_PUBLIC_BASE.to_string())
}

/// 给一批记录挂 `manifest.od.bakedPreview`（记录本身不被改动）。
pub fn apply_baked_previews(records: &mut [Value], previews_dir: &Path) {
    let previews = load_manifest(&crate::paths::asset(PREVIEWS_MANIFEST));
    if previews.is_empty() {
        return;
    }
    for record in records.iter_mut() {
        let Some(plugin_id) = record.get("id").and_then(Value::as_str).map(str::to_string) else {
            continue;
        };
        let Some(block) = baked_preview_block(&plugin_id, &previews, previews_dir) else {
            continue;
        };
        let Some(manifest) = record.get_mut("manifest").and_then(Value::as_object_mut) else {
            continue;
        };
        let od = manifest
            .entry("od".to_string())
            .or_insert_with(|| Value::Object(Map::new()));
        let Some(od) = od.as_object_mut() else {
            continue;
        };
        let mut baked = Map::new();
        baked.insert("poster".to_string(), json!(block.poster));
        baked.insert("video".to_string(), json!(block.video));
        if let Some(hold_ms) = block.hold_ms {
            baked.insert("holdMs".to_string(), json!(hold_ms));
        }
        od.insert("bakedPreview".to_string(), Value::Object(baked));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 本地有片子走本地路由，没有则走公共 CDN；`holdMs` 可选带出。
    #[test]
    fn picks_base_url_by_local_presence() {
        let temp = std::env::temp_dir().join(format!("od-previews-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(temp.join("demo/abc")).unwrap();
        std::fs::write(temp.join("demo/abc/preview.mp4"), b"x").unwrap();
        std::fs::write(temp.join("demo/abc/poster.jpg"), b"x").unwrap();

        let mut previews = BTreeMap::new();
        previews.insert(
            "demo".to_string(),
            json!({
                "video": "demo/abc/preview.mp4",
                "poster": "demo/abc/poster.jpg",
                "holdMs": 2500
            }),
        );
        let block = baked_preview_block("demo", &previews, &temp).expect("命中");
        assert!(block.video.starts_with(PLUGIN_PREVIEWS_ROUTE));
        assert_eq!(block.hold_ms, Some(2500));

        let mut records = vec![json!({ "id": "demo", "manifest": { "od": { "preview": { "type": "html" } } } })];
        apply_baked_previews(&mut records, &temp);
        // 记录没被替换成「只有 bakedPreview」——原 od.preview 还在。
        assert!(records[0]["manifest"]["od"]["preview"].is_object());
        std::fs::remove_dir_all(&temp).ok();
    }
}
