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
/// 额外的可执行目录（`;` 分隔），探测 CLI 时的最后一道逃生口。
pub const EXTRA_PATH_ENV: &str = "OD_EXTRA_PATH";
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
    // 多个 shell 的结果都合并：登录非交互 shell 读不到 `~/.zshrc`，
    // 而 `-i`（交互）才能读到它——bun 安装器正是把 PATH 写在那里。
    for from_shell in login_shell_paths() {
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
///
/// od-patch: LM-030 补齐 bun / npm-global / volta / deno / asdf / mise。
/// 上游只靠 PATH，但「用户用的是 bun 而不是 npm」这类现实必须靠兜底目录兜住：
/// bun 默认全局安装到 `~/.bun/bin`，而它的 PATH 导出写在 `~/.zshrc`（交互式），
/// 从 Dock 启动的应用读不到。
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
            // bun 的全局安装目录（`bun add -g` / `bun install -g`）。
            out.push(home.join(".bun").join("bin"));
        }
        out.extend(package_manager_bin_dirs(home.as_deref()));
        return out;
    }
    if cfg!(target_os = "windows") {
        // npm 全局安装目录与「用户级程序」目录：GUI 启动时常常不在 PATH 里。
        for key in ["APPDATA", "LOCALAPPDATA"] {
            if let Ok(value) = std::env::var(key) {
                let base = PathBuf::from(value);
                out.push(base.join("npm"));
                out.push(base.join("Programs"));
                // pnpm 的全局 bin 目录。
                out.push(base.join("pnpm"));
            }
        }
        if let Some(home) = home.as_ref() {
            out.push(home.join(".local").join("bin"));
        }
        out.extend(package_manager_bin_dirs(home.as_deref()));
        return out;
    }
    // Linux 与其它 unix。
    out.extend(["/usr/local/bin", "/usr/bin", "/bin", "/usr/local/sbin"]
        .into_iter()
        .map(PathBuf::from));
    if let Some(home) = home.as_ref() {
        out.push(home.join(".local").join("bin"));
    }
    out.extend(package_manager_bin_dirs(home.as_deref()));
    out
}

/// 三平台通用的 JS 工具链全局 bin 目录。
///
/// 这些都是「`<pm> install -g` 把可执行文件放在哪儿」的标准位置；
/// 先读各自的安装变量（`BUN_INSTALL`），再回落到主目录下的规范路径。
fn package_manager_bin_dirs(home: Option<&Path>) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    // 显式豁免：用户可以把任意目录塞进 `PATH`（`;` 分隔），
    // 兜住本文件的启发式没盖到的情况（自己编译的二进制、非标准安装位置）。
    if let Some(extra) = env_value(EXTRA_PATH_ENV) {
        out.extend(std::env::split_paths(&extra));
    }
    // bun 自己的安装变量优先级最高：`BUN_INSTALL=<dir>` → `<dir>/bin`。
    if let Some(bun_install) = env_value("BUN_INSTALL") {
        out.push(PathBuf::from(bun_install).join("bin"));
    }
    let Some(home) = home else { return out };
    let relatives: [&[&str]; 7] = [
        &[".bun", "bin"],
        &[".bun", "install", "global", "bin"],
        &[".npm-global", "bin"],
        &[".volta", "bin"],
        &[".deno", "bin"],
        &[".asdf", "shims"],
        // mise 的 shim 目录（`mise activate` 装出来的二进制都在这里）。
        &[".local", "share", "mise", "shims"],
    ];
    for parts in relatives {
        out.push(parts.iter().fold(home.to_path_buf(), |path, part| path.join(part)));
    }
    out
}

/// 从登录 shell 读 `PATH`；读不到就返回空列表。
///
/// od-patch: LM-030 为什么不是只读一次登录 shell：
/// - `-l`（登录）只读 `.zprofile` / `.zlogin`，**不读** `.zshrc`；
/// - bun 安装器把 `export PATH="$BUN_INSTALL/bin:$PATH"` 写进 `~/.zshrc`（交互式）；
/// - 于是从 Dock 启动的应用里 `~/.bun/bin` 永远不在 PATH 上。
/// 因此按「能读到最多东西」的顺序多档尝试，并**合并**结果。
/// `-i` 有挂死风险（rc 文件里可能有交互提示），每档都加超时保护。
///
/// 注意：**不按平台 cfg 掉整个函数**。Windows 上它只会拿到空候选表而不做事，
/// 但代码仍然被编译——这样类型错误在 Windows 上就能被发现。上一版把这段
/// 用 cfg 包起来，结果 `&["-ilc", command]` 返回临时值引用这种错只在
/// Linux CI 上暴露（E0515，5 处）。
fn login_shell_paths() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (shell, flags) in login_shell_candidates() {
        if !Path::new(shell).is_file() {
            continue;
        }
        let mut command = std::process::Command::new(shell);
        command.args(&flags);
        let Some(output) = run_with_timeout(command, SHELL_PROBE_TIMEOUT) else {
            continue;
        };
        let Some(path) = parse_shell_path_output(&output) else {
            continue;
        };
        if !out.contains(&path) {
            out.push(path);
        }
    }
    out
}

/// 单档 shell 探测的超时（交互式 shell 可能停在提示符上，不能无限等）。
const SHELL_PROBE_TIMEOUT: std::time::Duration = std::time::Duration::from_millis(1500);

/// 探测用的命令：`printf` 前先打一个标记，rc 文件里的噪声输出可以被丢掉。
const SHELL_PATH_PROBE_COMMAND: &str = "printf '\\n__OD_PATH__%s' \"$PATH\"";

/// 依次尝试的 shell 与参数（排在前面的优先）。
///
/// 返回**拥有所有权的参数表**：写成 `&["-ilc", command]` 会引用临时数组，
/// 函数返回时就悬垂了（E0515）。
fn login_shell_candidates() -> Vec<(&'static str, Vec<&'static str>)> {
    let command = SHELL_PATH_PROBE_COMMAND;
    if cfg!(target_os = "macos") {
        // macOS 默认 zsh：先试「交互 + 登录」（能读 `.zshrc`），再试纯登录，
        // 最后试 bash 的口径（有些用户把 PATH 写在 `.bash_profile`）。
        return vec![
            ("/bin/zsh", vec!["-ilc", command]),
            ("/bin/zsh", vec!["-lc", command]),
            ("/bin/bash", vec!["-lc", command]),
        ];
    }
    if cfg!(target_os = "linux") {
        return vec![
            ("/bin/sh", vec!["-lc", command]),
            ("/bin/bash", vec!["-lc", command]),
        ];
    }
    // Windows 与其它平台没有 POSIX 登录 shell，不需要探测（函数仍参与编译）。
    Vec::new()
}

/// 跑一个子进程并在超时后杀掉；超时、失败或无输出都返回 `None`。
fn run_with_timeout(
    mut command: std::process::Command,
    timeout: std::time::Duration,
) -> Option<String> {
    command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null());
    let mut child = command.spawn().ok()?;
    let deadline = std::time::Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if std::time::Instant::now() >= deadline {
                    // 挂住了：杀掉并放弃这一档，不拖住整个进程启动。
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            Err(_) => return None,
        }
    }
    let output = child.wait_with_output().ok()?;
    Some(String::from_utf8_lossy(&output.stdout).to_string())
}

/// 从探测输出里取出 `PATH`。
///
/// 只认标记之后的那一段：`-i` 会把 rc 文件的输出（提示语、插件日志）
/// 一并打到 stdout，直接 trim 会拿到一堆杂质。
fn parse_shell_path_output(output: &str) -> Option<String> {
    const MARKER: &str = "__OD_PATH__";
    let index = output.rfind(MARKER)? + MARKER.len();
    let path = output[index..].lines().next().unwrap_or_default().trim();
    (!path.is_empty()).then(|| path.to_string())
}

/// 在可用 `PATH` 上查找可执行文件（Windows 依次试 `PATH` 扩展名）。
///
/// od-patch: LM-031 后缀表只在这里维护一份：上游与本地旧代码各自写过一套
/// （`.cmd/.exe` 与按平台分派两种），导致「mac 上漏目录」得改三处。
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

    /// od-patch: LM-030 bun 的全局目录必须在兜底清单里。
    ///
    /// 这是 mac 上「装了但检测不到」的根因：bun 把可执行文件放在 `~/.bun/bin`，
    /// 而登录 shell 读不到写它的 `.zshrc`。
    #[test]
    fn extra_dirs_cover_bun_and_package_managers() {
        let dirs = with_home("/home/tester", extra_dirs);
        let text: Vec<String> = dirs.iter().map(|dir| dir.to_string_lossy().to_string()).collect();
        for expected in [
            "bun/bin",
            "bun/install/global/bin",
            "npm-global/bin",
            "volta/bin",
            "deno/bin",
            "asdf/shims",
            "mise/shims",
        ] {
            assert!(
                text.iter().any(|dir| dir.replace('\\', "/").ends_with(expected)),
                "兜底目录里应该有 {expected}：{text:?}"
            );
        }
    }

    /// `BUN_INSTALL` 指向哪儿，`<dir>/bin` 就跟着进候选清单（自定义安装位置）。
    #[test]
    fn bun_install_env_dir_is_prepended() {
        let dirs = with_env(&[("BUN_INSTALL", Some("/tools/bun"))], || {
            package_manager_bin_dirs(Some(Path::new("/home/tester")))
        });
        assert_eq!(dirs.first(), Some(&PathBuf::from("/tools/bun").join("bin")));
    }

    /// `OD_EXTRA_PATH` 是逃生口：启发式没盖到的目录由用户显式给出。
    ///
    /// 分隔符必须用 `std::env::join_paths`：Windows 是 `;`、unix 是 `:`。
    /// 写死 `;` 会让这个用例在 Linux CI 上挂掉（实测：整串被当成一个路径）。
    #[test]
    fn extra_path_env_dirs_are_included() {
        let joined = std::env::join_paths(["/tools/bin", "/other/bin"])
            .expect("拼接 PATH")
            .to_string_lossy()
            .to_string();
        let dirs = with_env(&[(EXTRA_PATH_ENV, Some(joined.as_str()))], || {
            package_manager_bin_dirs(Some(Path::new("/home/tester")))
        });
        assert!(dirs.contains(&PathBuf::from("/tools/bin")), "{dirs:?}");
        assert!(dirs.contains(&PathBuf::from("/other/bin")), "{dirs:?}");
    }

    /// 探测输出里的脏东西（rc 文件的提示语）必须被丢掉，只取标记之后那一段。
    #[test]
    fn shell_path_output_ignores_noise_before_marker() {
        let output = "Welcome to zsh!\r\n__OD_PATH__/usr/bin:/bin:/Users/x/.bun/bin";
        assert_eq!(
            parse_shell_path_output(output).as_deref(),
            Some("/usr/bin:/bin:/Users/x/.bun/bin")
        );
        assert_eq!(parse_shell_path_output("no marker here"), None);
        assert_eq!(parse_shell_path_output("__OD_PATH__   "), None);
    }

    /// 挂死的子进程必须被超时杀掉，而不是拖住启动流程。
    #[cfg(unix)]
    #[test]
    fn run_with_timeout_kills_a_hung_child() {
        let mut command = std::process::Command::new("/bin/sh");
        command.args(["-c", "sleep 5"]);
        let started = std::time::Instant::now();
        let output = run_with_timeout(command, std::time::Duration::from_millis(100));
        assert_eq!(output, None);
        assert!(started.elapsed() < std::time::Duration::from_secs(3));
    }

    /// 临时把 `HOME` 换成指定值跑一段逻辑（串行测试，不并行访问同一变量）。
    fn with_home<T>(home: &str, run: impl FnOnce() -> T) -> T {
        with_env(&[("OD_HOME", Some(home))], run)
    }
}
