//! 版本与健康检查：`/api/version` 与 `/api/health`。
//!
//! 上游的形状（`apps/daemon/src/app-version.ts` + `server.ts`）：
//!
//! ```text
//! GET /api/version → { version: { version, channel, packaged, platform, arch,
//!                                 capabilities: { slideRenderer } } }
//! GET /api/health  → { ok, version, amrTerminalReporter: { … } }
//! ```
//!
//! 我们的差异只有一处，必须写明：**没有 AMR 终端上报队列**
//! （那是云端上报组件，本地单机版本不存在）。`/api/health` 里那一段我们省略，
//! 而不是填一堆 0 —— 前端读到 `undefined` 会走「没有这个队列」的分支，
//! 读到 0 却会以为「队列是空的、一切正常」。这两者不是一回事。

/// 版本信息。
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppVersionInfo {
    /// 版本号。
    pub version: String,
    /// 发布通道。
    pub channel: String,
    /// 是否打包发布。
    pub packaged: bool,
    /// 平台。
    pub platform: String,
    /// 架构。
    pub arch: String,
}

/// 上游常量：`OD_APP_VERSION` 缺失且没有 package.json 时的兜底。
pub const APP_VERSION_FALLBACK: &str = "0.0.0";

/// 上游 `resolveAppVersionInfo` 的本地位：版本号优先取环境变量，其次编译期版本。
///
/// `channel` 默认 `development`：上游在没有打包也没有 env 时也这么给。
pub fn resolve_version(env_version: Option<&str>, env_channel: Option<&str>) -> AppVersionInfo {
    let version = env_version
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.to_string())
        .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string());
    let channel = env_channel
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.to_string())
        .unwrap_or_else(|| "development".to_string());
    AppVersionInfo {
        version,
        channel,
        packaged: false,
        platform: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
    }
}

/// 从环境变量读版本信息。
pub fn resolve_version_from_env() -> AppVersionInfo {
    let version = std::env::var("OD_APP_VERSION").ok();
    let channel = std::env::var("OD_RELEASE_CHANNEL")
        .ok()
        .or_else(|| std::env::var("OD_APP_CHANNEL").ok());
    resolve_version(version.as_deref(), channel.as_deref())
}

/// `/api/version` 的响应体。
pub fn version_body(info: &AppVersionInfo) -> serde_json::Value {
    serde_json::json!({
        "version": {
            "version": info.version,
            "channel": info.channel,
            "packaged": info.packaged,
            "platform": info.platform,
            "arch": info.arch,
            // 本实现没有幻灯片渲染器；如实报 false，前端据此隐藏导出入口。
            "capabilities": { "slideRenderer": false },
        }
    })
}

/// `/api/health` 的响应体。刻意不含 `amrTerminalReporter`（我们没这个队列）。
pub fn health_body(info: &AppVersionInfo) -> serde_json::Value {
    serde_json::json!({
        "ok": true,
        "version": info.version,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_defaults_to_compiled_version_and_development_channel() {
        let info = resolve_version(None, None);
        assert_eq!(info.version, env!("CARGO_PKG_VERSION"));
        assert_eq!(info.channel, "development");
        assert!(!info.packaged);
    }

    #[test]
    fn env_overrides_win_and_blanks_are_ignored() {
        assert_eq!(
            resolve_version(Some("1.2.3"), Some("stable")).version,
            "1.2.3"
        );
        assert_eq!(
            resolve_version(Some("1.2.3"), Some("stable")).channel,
            "stable"
        );
        assert_eq!(
            resolve_version(Some("   "), Some("  ")).channel,
            "development"
        );
    }

    #[test]
    fn version_body_matches_upstream_shape() {
        let info = resolve_version(Some("9.9.9"), Some("beta"));
        let body = version_body(&info);
        assert_eq!(body["version"]["version"], "9.9.9");
        assert_eq!(body["version"]["channel"], "beta");
        assert_eq!(body["version"]["capabilities"]["slideRenderer"], false);
        assert!(body["version"]["platform"].is_string());
    }

    #[test]
    fn health_body_has_no_amr_reporter_section() {
        let body = health_body(&resolve_version(Some("1.0.0"), None));
        assert_eq!(body["ok"], true);
        assert_eq!(body["version"], "1.0.0");
        // 关键：不返回一个「全 0 的队列」，那会被前端误读成「一切正常」。
        assert!(body.get("amrTerminalReporter").is_none());
    }
}
