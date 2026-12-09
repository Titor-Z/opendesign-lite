//! 路径策略：项目根、数据目录的规范化。
//!
//! 为什么需要单独一层：项目根不再是「数据目录下的 projects」，而是**用户主目录**
//! 下的 `opendesign/`（跨平台一致，用户要求）。把它散落在各处会造成
//! 「设置页显示的路径 / agent 的 cwd / 文件树读的路径」三者不一致——
//! 上一轮正是这样让 agent 说「项目目录为空」。
//!
//! 优先级：`OD_PROJECTS_DIR` 环境变量 > `$HOME/opendesign` > `<data>/projects`。
//! 最后一个只是兜底（拿不到 HOME 的极端环境），不是默认行为。

use std::path::{Path, PathBuf};

/// 管理目录名（用户主目录下），取自 `project.config.toml` 的 `server.projectRoot`。
///
/// 不在这里写死字串：默认项目根是身份的一部分（`docs/Identity.md`），
/// 配置改了这里必须跟着改，否则设置页显示的位置会和实际写入位置不一致。
// od-patch: LM-007 默认项目根用 `$HOME/opendesign`，上游用 `<data>/.od/projects`（见 docs/LocalModifications.md）
fn projects_dir_name() -> &'static str {
    std::path::Path::new(crate::identity::DEFAULT_PROJECT_ROOT)
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("opendesign")
}

/// 用户主目录：Windows 用 `USERPROFILE`，其余用 `HOME`。
pub fn home_dir() -> Option<PathBuf> {
    od_env::home_dir()
}

/// 随包资产根（`assets-vendor` 的父目录）。
///
/// 为什么不再是相对 CWD：安装成桌面应用后，从开始菜单/Dock 启动时工作目录
/// 是安装目录或系统目录，不是资源目录；全部资产解析必须走这里。
pub fn asset_root() -> PathBuf {
    od_env::asset_root()
}

/// 资产根下的某个相对路径（`assets-vendor/skills` 之类的调用全部走这里）。
pub fn asset(relative: &str) -> PathBuf {
    od_env::asset(relative)
}

/// 桌面应用的默认数据目录（三平台分派）：
/// Windows `%APPDATA%\<产品名>`、macOS `~/Library/Application Support/<产品名>`、
/// Linux `$XDG_DATA_HOME/<产品名>`。命令行开发模式仍用仓库内的 `data/`。
pub fn default_data_dir() -> Option<PathBuf> {
    od_env::data_dir(crate::identity::PRODUCT_NAME)
}

/// 项目根（新建项目的默认位置）。
///
/// `data_dir` 只在拿不到主目录时作为兜底，保证任何环境下都能起来。
pub fn managed_projects_root(data_dir: &Path) -> PathBuf {
    if let Ok(override_path) = std::env::var("OD_PROJECTS_DIR") {
        let trimmed = override_path.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    match home_dir() {
        Some(home) => home.join(projects_dir_name()),
        None => data_dir.join("projects"),
    }
}

/// 把路径规范成绝对路径（不要求存在）。
///
/// `--data data` 这种相对路径会让设置页显示 `data\projects`，既难看又无法
/// 和 agent 的 cwd 比较；这里统一按当前工作目录展开。
pub fn absolute(path: &Path) -> PathBuf {
    if path.is_absolute() {
        return path.to_path_buf();
    }
    match std::env::current_dir() {
        Ok(cwd) => cwd.join(path),
        Err(_) => path.to_path_buf(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_env<T>(pairs: &[(&str, Option<&str>)], run: impl FnOnce() -> T) -> T {
        let previous: Vec<(String, Option<String>)> = pairs
            .iter()
            .map(|(key, _)| ((*key).to_string(), std::env::var(key).ok()))
            .collect();
        for (key, value) in pairs {
            // SAFETY：测试内串行执行，只影响本进程环境变量。
            unsafe {
                match value {
                    Some(value) => std::env::set_var(key, value),
                    None => std::env::remove_var(key),
                }
            }
        }
        let result = run();
        for (key, value) in previous {
            // SAFETY：同上。
            unsafe {
                match value {
                    Some(value) => std::env::set_var(&key, value),
                    None => std::env::remove_var(&key),
                }
            }
        }
        result
    }

    #[test]
    fn override_wins_over_home() {
        let dir = with_env(
            &[
                ("OD_PROJECTS_DIR", Some("D:/custom/projects")),
                ("USERPROFILE", Some("C:/Users/x")),
            ],
            || managed_projects_root(Path::new("D:/data")),
        );
        assert_eq!(dir, PathBuf::from("D:/custom/projects"));
    }

    #[test]
    fn home_is_the_default() {
        let dir = with_env(
            &[
                ("OD_PROJECTS_DIR", None),
                ("USERPROFILE", Some("C:/Users/x")),
            ],
            || managed_projects_root(Path::new("D:/data")),
        );
        assert_eq!(dir, PathBuf::from("C:/Users/x").join("opendesign"));
    }

    #[test]
    fn falls_back_to_data_dir_without_home() {
        let dir = with_env(
            &[
                ("OD_PROJECTS_DIR", None),
                ("OD_HOME", None),
                ("USERPROFILE", None),
                ("HOME", None),
            ],
            || managed_projects_root(Path::new("D:/data")),
        );
        assert_eq!(dir, PathBuf::from("D:/data").join("projects"));
    }

    #[test]
    fn relative_paths_become_absolute() {
        let absolute = absolute(Path::new("data"));
        assert!(absolute.is_absolute(), "实际：{}", absolute.display());
    }
}
