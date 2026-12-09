//! 插件域（对齐上游 `apps/daemon/src/plugins/*` 与 `packages/plugin-runtime/*`）。
//!
//! 子模块分工：
//!
//! | 模块 | 对应上游 | 职责 |
//! | --- | --- | --- |
//! | `manifest` | `plugin-runtime/{parsers/manifest,adapters/agent-skill,merge}.ts` | manifest 解析、SKILL.md 适配、合并、**键序规范化** |
//! | `record` | `plugins/registry.ts` | 一条已装记录的解析与读写（`installed_plugins`） |
//! | `trust` | `plugins/trust.ts` | trust 默认值与 capability 解析 |
//! | `bundled` | `plugins/bundled.ts` | 启动时的随包插件扫描（内容摘要、崩溃式 prune） |
//! | `preview_bakes` | `plugins/plugin-preview-bakes.ts` | 给列表记录挂 `manifest.od.bakedPreview` |
//! | `marketplaces` | `plugins/{marketplaces,marketplace-seed,persistence}.ts` | 市场目录与 `plugin_marketplaces` |
//! | `schema` | `plugins/persistence.ts` | 插件域 5 张表 |
//!
//! 资产根与上游一致：`plugins/_official`（478 个随包插件）、`plugins/registry`
//! （官方/社区市场种子）。我们放在 `assets-vendor/plugins/` 下，与其它 vendored 资产并列。

pub mod apply;
pub mod bundled;
pub mod installer;
pub mod manifest;
pub mod marketplaces;
pub mod preview_bakes;
pub mod record;
pub mod routes;
pub mod routes_write;
pub mod schema;
pub mod trust;

/// 随包插件根（相对仓库根，与其它 `assets-vendor/*` 一致）。
pub const BUNDLED_PLUGINS_DIR: &str = "assets-vendor/plugins/_official";

/// 市场目录种子根：`official/` 与 `community/` 各一份 marketplace.json。
pub const REGISTRY_DIR: &str = "assets-vendor/plugins/registry";

/// 官方市场的 id（随包插件的 `sourceMarketplaceId`）。
pub const OFFICIAL_MARKETPLACE_ID: &str = "official";

/// 官方市场在 entries 里的名字前缀（`open-design/<plugin-id>`）。
pub const OFFICIAL_ENTRY_PREFIX: &str = "open-design";

/// 社区市场种子文件（上游默认就带这一条，用户开箱可见）。
pub const COMMUNITY_MARKETPLACE_FILE: &str = "community/open-design-marketplace.json";

/// 官方市场种子文件。
pub const OFFICIAL_MARKETPLACE_FILE: &str = "official/open-design-marketplace.json";

/// 拆包预览（baked preview）清单：上游在 `data/plugin-previews/manifest.json`。
pub const PREVIEWS_MANIFEST: &str = "assets-vendor/plugins/plugin-previews/manifest.json";

/// 拆包预览的静态路由（本地有片子时用它）。
pub const PLUGIN_PREVIEWS_ROUTE: &str = "/api/plugin-previews";

/// 拆包预览的公共 CDN 根（本地无片子时的默认，与上游常量一致）。
pub const PREVIEW_PUBLIC_BASE: &str = "https://repo-assets.open-design.ai/plugin-previews";

/// 启动初始化：扫随包插件 → 灌两个种子市场。幂等，可在每次启动跑。
pub fn initialize(connection: &rusqlite::Connection) -> rusqlite::Result<()> {
    let root = routes::bundled_root();
    if !root.is_dir() {
        return Ok(());
    }
    // 快速路径：树没变、库里行数也对得上，就跳过整轮扫描（约 8 秒）。
    // 行数必须一并校验，否则「行被手动删掉」会永远不被恢复。
    let stamp = bundled::tree_stamp(&root);
    let db_rows: i64 = connection.query_row(
        "SELECT COUNT(*) FROM installed_plugins WHERE source_kind = 'bundled'",
        [],
        |row| row.get(0),
    )?;
    if bundled::read_tree_stamp(connection, &root, &stamp)? == Some(db_rows as usize) {
        return Ok(());
    }
    let result = bundled::register_bundled_plugins(connection, &root)?;
    let entries = marketplaces::bundled_entries(&result.registered, &root.display().to_string());
    marketplaces::seed_marketplaces(connection, &crate::paths::asset(REGISTRY_DIR), &entries)?;
    bundled::write_tree_stamp(connection, &root, &stamp, result.registered.len())?;
    println!(
        "[plugins] registered {} bundled plugin(s), pruned {}",
        result.registered.len(),
        result.pruned.len()
    );
    for warning in result.warnings.iter().take(20) {
        println!("[plugins] bundled warn: {warning}");
    }
    Ok(())
}
