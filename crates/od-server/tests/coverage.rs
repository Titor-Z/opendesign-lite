//! 路由清单体检：**只做统计，不做门禁**。
//!
//! 曾经的写法断言「上游 418 条里覆盖了多少」，那个分母本身就是错的：
//! 大量路由属于我们明确不做的域（见 `rust/SURFACE.md`）。
//! 现在的口径是「按页面计价」——一个页面需要的调用全通，那页才算完成。
//!
//! 这个测试保留的唯一职责：**上游路由清单一旦重新生成，提醒人复核 SURFACE 与 CALLED**。

use serde_json::Value;

const ROUTES: &str = include_str!("../../../parity/routes.json");

#[test]
fn route_inventory_is_present_and_parsable() {
    let inventory: Value = serde_json::from_str(ROUTES).expect("routes.json 必须是 JSON");
    let total = inventory["uniqueRoutes"].as_u64().expect("uniqueRoutes");
    assert!(total > 400, "上游路由清单看起来不完整：{total}");

    let routes = inventory["routes"].as_array().expect("routes 数组");
    assert!(routes.iter().any(|route| {
        route["path"].as_str() == Some("/api/projects") && route["method"].as_str() == Some("GET")
    }));
}

#[test]
fn surface_doc_covers_every_domain_we_skip() {
    // SURFACE 里列过的域，必须在路由清单里真实存在——避免文档与清单脱节。
    let inventory: Value = serde_json::from_str(ROUTES).expect("routes.json");
    let routes = inventory["routes"].as_array().expect("routes");
    let paths: Vec<&str> = routes
        .iter()
        .filter_map(|route| route["path"].as_str())
        .collect();
    for domain in [
        "/api/workspace",
        "/api/connectors",
        "/api/rout",
        "/api/memory",
    ] {
        assert!(
            paths.iter().any(|path| path.starts_with(domain)),
            "SURFACE 提到的域在清单里找不到：{domain}"
        );
    }
}
