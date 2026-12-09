//! 应用配置：`GET/PUT /api/app-config` 与 `GET /api/recent-dirs`。
//!
//! 上游把偏好存在 `<dataDir>/app-config.json`（`app-config.ts`），响应形状是
//! `{ config }`；`recent-dirs` 从同一文件读 `recentLinkedDirs`，过滤掉已经不存在的
//! 目录，**并把剪枝结果写回**。
//!
//! 与上游的差异（必须写明）：上游的 `writeAppConfig` 对每个 key 有专门的校验与
//! 不可变控制键（如 `installId`）。我们做**顶层键浅合并**：够用、可预测，且不会
//! 假装自己实现了那些逐键规则。

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

/// 配置文件路径。
pub fn config_path(data_dir: &Path) -> PathBuf {
    data_dir.join("app-config.json")
}

/// 读配置：文件缺失或内容损坏都返回空对象（上游同样降级）。
pub fn read_config(data_dir: &Path) -> Value {
    let Ok(raw) = std::fs::read_to_string(config_path(data_dir)) else {
        return json!({});
    };
    match serde_json::from_str::<Value>(&raw) {
        Ok(value) if value.is_object() => value,
        // 损坏的配置不能把服务带崩，也不能把用户设置悄悄清空——读成空对象，
        // 下次写回时才覆盖。
        _ => json!({}),
    }
}

/// 浅合并写回：只覆盖传入的顶层键，其余保持不变。
pub fn write_config(data_dir: &Path, partial: &Value) -> std::io::Result<Value> {
    let mut merged = match read_config(data_dir) {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    if let Some(incoming) = partial.as_object() {
        for (key, value) in incoming {
            merged.insert(key.clone(), value.clone());
        }
    }
    let value = Value::Object(merged);
    std::fs::create_dir_all(data_dir)?;
    std::fs::write(
        config_path(data_dir),
        format!("{}\n", serde_json::to_string_pretty(&value)?),
    )?;
    Ok(value)
}

/// 内置项目位置的固定 id（上游 `BUILT_IN_PROJECT_LOCATION_ID`）。
pub const BUILT_IN_PROJECT_LOCATION_ID: &str = "default";

/// 一个可选的项目位置（上游 `ProjectLocationPrefs`）。
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectLocation {
    /// 稳定 id（用户新增时自动生成）。
    pub id: String,
    /// 展示名。
    pub name: String,
    /// 绝对路径。
    pub path: String,
}

/// 管理目录（内置项目位置）的展示名：用户看得懂的叫法。
const BUILT_IN_LOCATION_NAME: &str = "OpenDesign 项目";

/// `GET /api/project-locations` 的响应：内置项在前 + 用户配置项（录制形状）。
///
/// 内置项的 `path` 是本构建的管理目录（`<data>/projects`），与上游 `.od/projects`
/// 同义；`builtIn: true` 告诉前端它不可删除。
pub fn project_locations(data_dir: &Path) -> Value {
    // 内置项路径必须是**绝对路径**：相对路径会让设置页显示 `data\projects`，
    // 也会和 agent 的 cwd 对不上。默认根是 `$HOME/opendesign`（见 `paths`）。
    let root = crate::paths::absolute(&crate::paths::managed_projects_root(data_dir));
    let built_in = json!({
        "id": BUILT_IN_PROJECT_LOCATION_ID,
        "name": BUILT_IN_LOCATION_NAME,
        "path": root.to_string_lossy(),
        "builtIn": true,
    });
    let mut locations = vec![built_in];
    for location in configured_locations(data_dir) {
        locations.push(json!({
            "id": location.id,
            "name": location.name,
            "path": location.path,
            "builtIn": false,
        }));
    }
    json!({ "locations": locations })
}

/// 读用户配置的项目位置（`app-config.json` 的 `projectLocations`）。
///
/// 丢失或畸形的条目直接忽略：配置是用户可手改的文件，不能因为一行写错
/// 就让整个项目列表报错。
pub fn configured_locations(data_dir: &Path) -> Vec<ProjectLocation> {
    let config = read_config(data_dir);
    let Some(items) = config.get("projectLocations").and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let path = item.get("path")?.as_str()?.trim().to_string();
            if path.is_empty() {
                return None;
            }
            let id = item
                .get("id")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| format!("loc-{}", stable_hash(&path)));
            let name = item
                .get("name")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|text| !text.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| {
                    Path::new(&path)
                        .file_name()
                        .map(|name| name.to_string_lossy().to_string())
                        .unwrap_or_else(|| path.clone())
                });
            Some(ProjectLocation { id, name, path })
        })
        .collect()
}

/// `PUT /api/project-locations`：校验并写回。
///
/// 与上游同语义的最小集：
/// * `locations` 不是数组 → 400 `locations must be an array`（已录制）；
/// * 每项 `path` 必须是绝对路径且目录存在；
/// * 重复路径 → 400 `duplicate project location path`；
/// * 成功回全量（含内置项）与 `removedProjectIds`（本实现恒为空数组）。
pub fn write_project_locations(data_dir: &Path, body: &Value) -> Result<Value, String> {
    let Some(items) = body.get("locations").and_then(Value::as_array) else {
        return Err("locations must be an array".to_string());
    };
    let mut prepared: Vec<Value> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for item in items {
        let Some(path) = item.get("path").and_then(Value::as_str).map(str::trim) else {
            continue;
        };
        if path.is_empty() {
            continue;
        }
        let candidate = Path::new(path);
        if !candidate.is_absolute() {
            return Err("project location path must be absolute".to_string());
        }
        if !candidate.is_dir() {
            return Err(format!("project location does not exist: {path}"));
        }
        let canonical = normalize_absolute_path(candidate)
            .ok_or_else(|| format!("project location does not exist: {path}"))?;
        if seen.contains(&canonical) {
            return Err("duplicate project location path".to_string());
        }
        seen.push(canonical.clone());
        let id = item
            .get("id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("loc-{}", stable_hash(&canonical)));
        let name = item
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| {
                Path::new(&canonical)
                    .file_name()
                    .map(|name| name.to_string_lossy().to_string())
                    .unwrap_or_else(|| canonical.clone())
            });
        prepared.push(json!({ "id": id, "name": name, "path": canonical }));
    }
    write_config(data_dir, &json!({ "projectLocations": prepared }))
        .map_err(|error| error.to_string())?;
    let mut body = project_locations(data_dir);
    if let Some(record) = body.as_object_mut() {
        record.insert("removedProjectIds".to_string(), json!([]));
    }
    Ok(body)
}

/// 把一个路径规范化为可展示、可存的绝对路径。
///
/// Windows 上 `canonicalize()` 会返回 `\\?\C:\...` 的 verbatim 前缀，而上游（Node
/// `realpath`）不会。直接用会把 `\\?\` 写进配置、写进给 agent 的提示词，
/// 也会让字符串比较失效。这里去掉 UNC/verbatim 前缀。
pub fn normalize_absolute_path(path: &Path) -> Option<String> {
    let canonical = path.canonicalize().ok()?;
    let text = canonical.to_string_lossy().to_string();
    let stripped = text
        .strip_prefix("\\\\?\\")
        .or_else(|| text.strip_prefix("//?/"))
        .unwrap_or(&text)
        .to_string();
    Some(stripped)
}

/// 稳定 id：同一路径永远得到同一个 id（不引入新依赖）。
fn stable_hash(text: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:08x}")
}

/// 最近的关联目录：读配置 → 过滤掉不存在的目录 → 有剪枝就写回。
pub fn recent_dirs(data_dir: &Path) -> Vec<String> {
    let config = read_config(data_dir);
    let listed: Vec<String> = config
        .get("recentLinkedDirs")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(|text| text.to_string())
                .collect()
        })
        .unwrap_or_default();
    let existing: Vec<String> = listed
        .iter()
        .filter(|dir| Path::new(dir).is_dir())
        .cloned()
        .collect();
    if existing.len() != listed.len() {
        // 上游在这里写回剪枝结果，避免每次都要重新 stat 一堆死路径。
        let _ = write_config(data_dir, &json!({ "recentLinkedDirs": existing }));
    }
    existing
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("目录");
        dir
    }

    #[test]
    fn missing_config_reads_as_empty_object() {
        let dir = temp("od-cfg-missing");
        assert_eq!(read_config(&dir), json!({}));
    }

    #[test]
    fn corrupt_config_degrades_to_empty_object() {
        let dir = temp("od-cfg-corrupt");
        std::fs::write(config_path(&dir), "{not json").expect("写");
        assert_eq!(read_config(&dir), json!({}));
    }

    #[test]
    fn write_merges_top_level_keys_only() {
        let dir = temp("od-cfg-merge");
        write_config(&dir, &json!({ "a": 1, "nested": { "x": 1 } })).expect("写");
        let updated = write_config(&dir, &json!({ "b": 2 })).expect("写");
        assert_eq!(updated["a"], 1, "未传入的键必须保留");
        assert_eq!(updated["b"], 2);
        assert_eq!(updated["nested"]["x"], 1, "浅合并：嵌套整体保留");
        // 重新读盘确认已落盘。
        assert_eq!(read_config(&dir)["b"], 2);
    }

    #[test]
    fn recent_dirs_drops_missing_paths_and_persists_pruning() {
        let dir = temp("od-cfg-recent");
        let existing = dir.join("exists");
        std::fs::create_dir_all(&existing).expect("子目录");
        let missing = dir.join("gone");
        let existing_text = existing.to_string_lossy().to_string();
        write_config(
            &dir,
            &json!({ "recentLinkedDirs": [existing_text.clone(), missing.to_string_lossy()] }),
        )
        .expect("写");

        let kept = recent_dirs(&dir);
        assert_eq!(kept, vec![existing_text.clone()]);
        // 剪枝结果必须写回，否则每次都要重新 stat 死路径。
        let stored = read_config(&dir)["recentLinkedDirs"].clone();
        assert_eq!(stored.as_array().expect("数组").len(), 1);
        assert_eq!(stored[0], existing_text);
    }

    #[test]
    fn recent_dirs_without_config_is_empty() {
        let dir = temp("od-cfg-recent-empty");
        assert!(recent_dirs(&dir).is_empty());
    }

    /// 默认只有一个内置项目位置，`builtIn: true`，路径是**绝对路径**。
    #[test]
    fn built_in_location_is_first_absolute_and_marked() {
        let dir = temp("od-cfg-loc-default");
        let body = project_locations(&dir);
        let items = body["locations"].as_array().expect("数组");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["id"], "default");
        assert_eq!(items[0]["builtIn"], true);
        let path = items[0]["path"].as_str().expect("路径");
        assert!(
            Path::new(path).is_absolute(),
            "内置位置必须是绝对路径，实际 {path}"
        );
    }

    /// 写回后能读到（路径 canonicalize 与 id 生成都要稳定）。
    #[test]
    fn write_then_read_locations_roundtrips() {
        let dir = temp("od-cfg-loc-rw");
        let folder = dir.join("designs");
        std::fs::create_dir_all(&folder).expect("目录");
        let folder_text = folder.to_string_lossy().to_string();
        let written = write_project_locations(
            &dir,
            &json!({ "locations": [{ "path": folder_text }, { "path": folder_text }] }),
        );
        assert!(written.is_err(), "重复路径必须拒绝");

        let written = write_project_locations(
            &dir,
            &json!({ "locations": [{ "path": folder_text, "name": "设计稿" }] }),
        )
        .expect("写入");
        let items = written["locations"].as_array().expect("数组");
        assert_eq!(items.len(), 2, "内置 + 用户配置");
        assert_eq!(items[1]["name"], "设计稿");
        assert_eq!(items[1]["builtIn"], false);
        // 配置真的落盘了。
        assert_eq!(configured_locations(&dir).len(), 1);
    }

    /// 非数组、相对路径、不存在的目录都必须 400 而不是默默写入。
    #[test]
    fn invalid_locations_are_rejected() {
        let dir = temp("od-cfg-loc-bad");
        assert_eq!(
            write_project_locations(&dir, &json!({ "locations": "nope" })).unwrap_err(),
            "locations must be an array"
        );
        assert!(
            write_project_locations(&dir, &json!({ "locations": [{ "path": "relative" }] }))
                .is_err()
        );
        assert!(
            write_project_locations(
                &dir,
                &json!({ "locations": [{ "path": dir.join("ghost").to_string_lossy() }] })
            )
            .is_err()
        );
    }
}
