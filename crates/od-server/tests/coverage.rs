//! 路由覆盖率回归：覆盖率只许涨，不许跌。
//!
//! `parity/coverage.json` 由 `node parity/coverage.mjs` 生成（上游 418 条路由
//! 里有多少条已经实现并有影子用例）。这个测试把它钉住，避免“搬了一条却忘了
//! 写影子用例”导致的虚报。

use serde_json::Value;

const COVERAGE: &str = include_str!("../../../parity/coverage.json");

#[test]
fn coverage_never_regresses() {
    let coverage: Value = serde_json::from_str(COVERAGE).expect("coverage 必须是 JSON");
    let total = coverage["total"].as_u64().expect("total");
    let covered = coverage["covered"].as_u64().expect("covered");

    // 上游路由总数是事实，变了说明上游版本换了，需要重新评估迁移计划。
    assert_eq!(total, 418, "上游路由数变了，先复核 rust/MAP.md");
    // 当前基线：3 条（artifact、interrupt、healthz 不占上游路由）。
    assert!(covered >= 2, "覆盖率跌破基线：{covered} / {total}");

    let routes: Vec<&str> = coverage["coveredRoutes"]
        .as_array()
        .expect("coveredRoutes")
        .iter()
        .map(|item| item.as_str().expect("字符串"))
        .collect();
    assert!(
        routes
            .iter()
            .any(|route| route.contains("/critique/:runId/artifact")),
        "产物端点必须始终在覆盖列表里"
    );
}
