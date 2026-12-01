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
}
