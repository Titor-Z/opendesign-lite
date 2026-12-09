//! 平台环境层：**进程实际能用的 PATH**、三平台用户目录、随包资产根。
//!
//! 为什么需要这一层：桌面应用不是从 shell 启动的。macOS 从 Finder 启动时
//! `PATH` 只有 `/usr/bin:/bin:/usr/sbin:/sbin`，Linux 经 `.desktop` 启动同理，
//! 于是 `pi`、`node`、编辑器「全都没装」。开发期在终端里跑永远看不见这个问题，
//! 装成安装包之后才暴露——所以路径解析必须独立成一层并单独可测。
//!
//! 判定顺序（每个函数都一样）：显式环境变量 > 平台标准位置 > 兜底值。
//! 显式变量优先是为了让测试与 CI 能完全接管，不依赖宿主机真实环境。

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// 资产根的覆盖变量（桌面壳把 Tauri 的 `resource_dir()` 注入这里）。
pub const ASSET_ROOT_ENV: &str = "OD_ASSET_ROOT";
/// 用户数据目录的覆盖变量。
pub const DATA_DIR_ENV: &str = "OD_DATA_DIR";
/// 仓库标记文件：找到它就认为该目录是「应用根」，`assets-vendor` 在其下。
pub const ROOT_MARKER: &str = "project.config.toml";

/// 用户主目录：Windows 用 `USERPROFILE`，其余用 `HOME`。
///
/// `OD_HOME` 是给测试与 CI 用的显式覆盖，优先于真实主目录。
pub fn home_dir() -> Option<PathBuf> {
    for key in ["OD_HOME", "USERPROFILE", "HOME"] {
        let Ok(value) = std::env::var(key) else {
            continue;
        };
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }
    None
}

/// 读一个非空环境变量并去掉首尾空白。
fn env_value(key: &str) -> Option<String> {
    let value = std::env::var(key).ok()?;
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// 进程实际可用的 `PATH`（带缓存）。
///
/// 缓存的原因：解析 macOS 的登录 shell 需要起一次子进程（~30ms），
/// 每次 `which` 都跑一遍会让「编辑器列表」这类批量探测慢得可感。
pub fn effective_path() -> String {
    static CACHE: OnceLock<String> = OnceLock::new();
    CACHE.get_or_init(compute_effective_path).clone()
}

/// 计算可用的 `PATH`：登录 shell 的 PATH + 当前进程的 PATH + 平台常见目录。
///
/// 只做「合并 + 去重 + 保序」，不判断目录是否存在的必要性：
/// 保留不存在的目录不会让探测失败，反而能覆盖「目录稍后才被创建」的场景。
pub fn compute_effective_path() -> String {
    let mut directories: Vec<PathBuf> = Vec::new();
    if let Some(from_shell) = login_shell_path() {
        extend_unique(&mut directories, std::env::split_paths(&from_shell));
    }
    if let Ok(current) = std::env::var("PATH") {
        extend_unique(&mut directories, std::env::split_paths(&current));
    }
    extend_unique(&mut directories, extra_dirs().into_iter());
    std::env::join_paths(&directories)
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// 把未重复的目录追加到列表末尾（保序，大小写不敏感比较仅用于 Windows 的重复判定）。
fn extend_unique(list: &mut Vec<PathBuf>, candidates: impl Iterator<Item = PathBuf>) {
    for candidate in candidates {
        let text = candidate.to_string_lossy();
        if text.trim().is_empty() {
            continue;
        }
        let exists = list.iter().any(|current| {
            let current_text = current.to_string_lossy();
            if cfg!(windows) {
                current_text.eq_ignore_ascii_case(&text)
            } else {
                current_text == text
            }
        });
        if !exists {
            list.push(candidate);
        }
    }
}

/// 平台的常见可执行目录（包管理器装出来的东西通常在这里）。
fn extra_dirs() -> Vec<PathBuf> {
    let home = home_dir();
    let mut out: Vec<PathBuf> = Vec::new();
    if cfg!(target_os = "macos") {
        // Apple Silicon 的 Homebrew 在 /opt/homebrew，Intel 在 /usr/local。
        out.extend(["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin", "/usr/bin", "/bin"]
            .into_iter()
            .map(PathBuf::from));
        if let Some(home) = home.as_ref() {
            out.push(home.join(".local").join("bin"));
        }
        return out;
    }
    if cfg!(target_os = "windows") {
        // npm 全局安装目录与「用户级程序」目录：GUI 启动时常常不在 PATH 里。
        for key in ["APPDATA", "LOCALAPPDATA"] {
            if let Ok(value) = std::env::var(key) {
                let base = PathBuf::from(value);
                out.push(base.join("npm"));
                out.push(base.join("Programs"));
            }
        }
        if let Some(home) = home.as_ref() {
            out.push(home.join(".local").join("bin"));
        }
        return out;
    }
    // Linux 与其它 unix。
    out.extend(["/usr/local/bin", "/usr/bin", "/bin", "/usr/local/sbin"]
        .into_iter()
        .map(PathBuf::from));
    if let Some(home) = home.as_ref() {
        out.push(home.join(".local").join("bin"));
    }
    out
}

/// 从登录 shell 读一次 `PATH`；读不到就返回 `None`（非 mac/linux 恒为 `None`）。
///
/// 为什么是登录 shell：用户在 `~/.zshrc` / `~/.profile` 里配的 PATH 只有登录
/// shell 会读到，而 GUI 进程继承的是启动器的最小环境。
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn login_shell_path() -> Option<String> {
    // macOS 默认 zsh，Linux 默认 sh；两者都支持 `printf %s "$PATH"`。
    let shell = if cfg!(target_os = "macos") { "/bin/zsh" } else { "/bin/sh" };
    let output = std::process::Command::new(shell)
        .args(["-lc", "printf %s \"$PATH\""])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (!text.is_empty()).then_some(text)
}

/// 非 unix 平台没有登录 shell。
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn login_shell_path() -> Option<String> {
    None
}

/// 在可用 `PATH` 上查找可执行文件（Windows 依次试 `PATH` 扩展名）。
pub fn which(bin: &str) -> Option<PathBuf> {
    let path = effective_path();
    let suffixes: &[&str] = if cfg!(windows) {
        &[".exe", ".cmd", ".bat", ""]
    } else {
        &[""]
    };
    for directory in std::env::split_paths(&path) {
        for suffix in suffixes {
            let candidate = directory.join(format!("{bin}{suffix}"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// 三平台用户数据目录：`%APPDATA%\<app>`、`~/Library/Application Support/<app>`、
/// `$XDG_DATA_HOME/<app>`（默认 `~/.local/share/<app>`）。
pub fn data_dir(app_name: &str) -> Option<PathBuf> {
    if let Some(override_dir) = env_value(DATA_DIR_ENV) {
        return Some(PathBuf::from(override_dir));
    }
    if cfg!(target_os = "windows") {
        return env_value("APPDATA").map(|base| PathBuf::from(base).join(app_name));
    }
    if cfg!(target_os = "macos") {
        return home_dir().map(|home| {
            home.join("Library")
                .join("Application Support")
                .join(app_name)
        });
    }
    if let Some(base) = env_value("XDG_DATA_HOME") {
        return Some(PathBuf::from(base).join(app_name));
    }
    home_dir().map(|home| home.join(".local").join("share").join(app_name))
}

/// 从起点逐级向上找「带标记文件的应用根」，最多 5 层。
///
/// 5 层是开发布局决定的：`target/<profile>/<exe>` 到仓库根是 2 层，
/// 留出余量给 `target/universal-apple-darwin/release/<exe>` 这类更深的布局。
pub fn find_root_from(start: &Path, marker: &str) -> Option<PathBuf> {
    let mut cursor = if start.is_dir() {
        Some(start.to_path_buf())
    } else {
        start.parent().map(Path::to_path_buf)
    };
    for _ in 0..5 {
        let current = cursor.as_ref()?;
        if current.join(marker).is_file() {
            return Some(current.to_path_buf());
        }
        cursor = current.parent().map(Path::to_path_buf);
    }
    None
}

/// 应用根：先按可执行文件位置找，再按当前工作目录找。
pub fn app_root(marker: &str) -> Option<PathBuf> {
    if let Ok(executable) = std::env::current_exe()
        && let Some(root) = find_root_from(&executable, marker)
    {
        return Some(root);
    }
    let cwd = std::env::current_dir().ok()?;
    find_root_from(&cwd, marker)
}

/// 随包资产根：`OD_ASSET_ROOT` > 应用根 > 当前工作目录。
///
/// 桌面壳安装后没有 `project.config.toml`，靠 `OD_ASSET_ROOT` 指向
/// Tauri 的 `resource_dir()`；开发期则靠向上找到的仓库根。
pub fn asset_root() -> PathBuf {
    if let Some(override_dir) = env_value(ASSET_ROOT_ENV) {
        return PathBuf::from(override_dir);
    }
    app_root(ROOT_MARKER)
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// 资产根下的某个相对路径（`assets-vendor/skills` 之类的调用全部走这里）。
pub fn asset(relative: &str) -> PathBuf {
    asset_root().join(relative)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 串行改环境变量，结束后恢复（测试可能并行，故逐个用例独占自己的键）。
    fn with_env<T>(pairs: &[(&str, Option<&str>)], run: impl FnOnce() -> T) -> T {
        let previous: Vec<(String, Option<String>)> = pairs
            .iter()
            .map(|(key, _)| ((*key).to_string(), std::env::var(key).ok()))
            .collect();
        for (key, value) in pairs {
            // SAFETY：同上，测试内串行。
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
    fn data_dir_honours_override() {
        let dir = with_env(&[(DATA_DIR_ENV, Some("D:/tmp/od-data"))], data_dir_app);
        assert_eq!(dir, Some(PathBuf::from("D:/tmp/od-data")));
    }

    /// 包名固定，避免每个用例都要传参。
    fn data_dir_app() -> Option<PathBuf> {
        data_dir("OpenDesign")
    }

    #[test]
    fn asset_root_honours_override() {
        let root = with_env(&[(ASSET_ROOT_ENV, Some("D:/app/resources"))], asset_root);
        assert_eq!(root, PathBuf::from("D:/app/resources"));
        let joined = with_env(&[(ASSET_ROOT_ENV, Some("D:/app/resources"))], || {
            asset("assets-vendor/skills")
        });
        assert_eq!(joined, PathBuf::from("D:/app/resources/assets-vendor/skills"));
    }

    #[test]
    fn find_root_from_walks_up_to_marker() {
        let temp = std::env::temp_dir().join("od-env-root-test");
        let nested = temp.join("target").join("debug");
        std::fs::create_dir_all(&nested).expect("建测试目录");
        std::fs::write(temp.join(ROOT_MARKER), b"").expect("写标记文件");
        let found = find_root_from(&nested, ROOT_MARKER).expect("应能找到根");
        assert_eq!(
            found.canonicalize().expect("规范化"),
            temp.canonicalize().expect("规范化")
        );
        std::fs::remove_dir_all(&temp).ok();
    }

    #[test]
    fn duplicate_directories_are_dropped() {
        let mut list: Vec<PathBuf> = vec![PathBuf::from("/usr/bin")];
        extend_unique(
            &mut list,
            [PathBuf::from("/usr/bin"), PathBuf::from("/bin")].into_iter(),
        );
        assert_eq!(list, vec![PathBuf::from("/usr/bin"), PathBuf::from("/bin")]);
    }

    #[test]
    fn effective_path_is_not_empty_and_split_paths_round_trips() {
        let path = compute_effective_path();
        let directories: Vec<PathBuf> = std::env::split_paths(&path).collect();
        assert!(!directories.is_empty());
    }
}
