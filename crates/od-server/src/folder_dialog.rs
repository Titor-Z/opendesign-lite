//! 原生文件夹选择：`POST /api/dialog/open-folder`。
//!
//! 前端「添加文件夹…」按钮靠它。上游 `server.ts:2789 openNativeFolderDialog()`
//! 逐平台拉起系统对话框：macOS `osascript choose folder`、Linux `zenity`、
//! Windows 走 PowerShell 的 `FolderBrowserDialog`。
//!
//! 接口契约（已录制：
//! * 成功 → `{ path: "D:\\..." }`
//! * 用户取消 → `{ path: null }`
//! * 跨源请求 → 403 `{"error":"Cross-origin requests are not allowed"}`
//!
//! 取舍：这里拉起来的是**本机**对话框，所以只有浏览器与 daemon 同机时才成立。
//! 将来换 Tauri 外壳时，这一层会被 WebView 的原生能力替换（`rust/SURFACE.md` 有记）。

use std::process::Command;
use std::time::Duration;

/// 对话框最长等待时间（与上游一致：120 秒）。
const DIALOG_TIMEOUT: Duration = Duration::from_secs(120);

/// 拉起系统文件夹选择器，返回选中的绝对路径；取消/失败返回 `None`。
pub fn pick_folder() -> Option<String> {
    let output = match std::env::consts::OS {
        "windows" => run(
            "powershell",
            &["-NoProfile", "-Sta", "-Command", WINDOWS_FOLDER_DIALOG],
        ),
        "macos" => run(
            "osascript",
            &[
                "-e",
                "POSIX path of (choose folder with prompt \"Select a folder\")",
            ],
        ),
        "linux" => run(
            "zenity",
            &["--file-selection", "--directory", "--title=Select a folder"],
        ),
        _ => None,
    }?;
    parse_dialog_output(&output)
}

/// Windows 的对话框脚本：选中输出路径，取消输出空行。
///
/// 用 `FolderBrowserDialog`（老而稳，PowerShell 5 就有）；
/// `-Sta` 是 WinForms 对话框的硬要求，否则会抛 "current thread must be set to STA"。
const WINDOWS_FOLDER_DIALOG: &str = r#"
Add-Type -AssemblyName System.Windows.Forms | Out-Null
$dialog = New-Object System.Windows.Forms.FolderBrowserDialog
$dialog.Description = 'Select a folder'
$dialog.ShowNewFolderButton = $true
$result = $dialog.ShowDialog()
if ($result -eq [System.Windows.Forms.DialogResult]::OK) {
  Write-Output $dialog.SelectedPath
}
"#;

/// 执行外部命令并拿 stdout；失败/超时返回 `None`。
///
/// 超时交给子进程自己（PowerShell 弹窗会阻塞到用户操作），这里不做强制 kill：
/// 杀掉会让对话框悬挂，用户反而看不懂。调用方拿到的是「取消/失败」。
fn run(program: &str, args: &[&str]) -> Option<String> {
    let mut child = Command::new(program)
        .args(args)
        // 显式带上平台环境层的 PATH：GUI 进程继承的环境往往只有系统目录。
        .env("PATH", od_env::effective_path())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    // 轮询等待，超过 `DIALOG_TIMEOUT` 就放弃（但不杀进程）。
    let started = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if started.elapsed() > DIALOG_TIMEOUT {
                    return None;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(_) => return None,
        }
    }
    let output = child.wait_with_output().ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).to_string())
}

/// 解析对话框 stdout：取第一条非空行，去掉包裹引号与末尾分隔符。
///
/// 取消时上游返回空输出；某些平台会输出额外提示行，所以只认「看起来像路径」的行。
pub fn parse_dialog_output(raw: &str) -> Option<String> {
    for line in raw.lines() {
        let trimmed = line.trim().trim_matches('"');
        if trimmed.is_empty() {
            continue;
        }
        let looks_like_path =
            trimmed.contains('\\') || trimmed.contains('/') || trimmed.get(1..2) == Some(":");
        if !looks_like_path {
            continue;
        }
        let cleaned = trimmed.trim_end_matches(['/', '\\']);
        if cleaned.is_empty() {
            continue;
        }
        return Some(cleaned.to_string());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_windows_path() {
        assert_eq!(
            parse_dialog_output("D:\\designs\\coffee\r\n").as_deref(),
            Some("D:\\designs\\coffee")
        );
    }

    #[test]
    fn parses_posix_path_and_strips_trailing_slash() {
        assert_eq!(
            parse_dialog_output("/Users/x/Designs/\n").as_deref(),
            Some("/Users/x/Designs")
        );
    }

    #[test]
    fn quoted_output_is_unwrapped() {
        assert_eq!(
            parse_dialog_output("\"C:\\Users\\x\\Music\"\n").as_deref(),
            Some("C:\\Users\\x\\Music")
        );
    }

    /// 取消 = 空输出；杂音行不能被当成路径。
    #[test]
    fn cancel_and_noise_yield_none() {
        assert_eq!(parse_dialog_output(""), None);
        assert_eq!(parse_dialog_output("   \n\n"), None);
        assert_eq!(parse_dialog_output("Select a folder\n"), None);
        // 噪音之后仍然能拿到真正的路径。
        assert_eq!(
            parse_dialog_output("warning: something\n/Users/x/Work\n").as_deref(),
            Some("/Users/x/Work")
        );
    }
}
