//! 一次 OD Next 运行的流式协议入口。
//!
//! 一比一移植上游 `apps/daemon/src/strategies/od-next/protocol.ts`：
//! 旧机器块过滤 -> production marker 流式解析 -> 可见文本累积。

use crate::legacy_filter::LegacyBlockFilter;
use crate::marker_stream::ProductionMarkerStream;

/// 上游 `OdNextReply`：本轮对外暴露的两个结论。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OdNextReply {
    /// 去掉控制行与机器块之后的可见文本。
    pub visible_text: String,
    /// 是否出现合法且位于末行的 production marker。
    pub production_ready: bool,
}

/// 一次运行的流式协议对象，对应上游 `createOdNextRunProtocol` 的返回值。
pub struct OdNextRunProtocol {
    marker: ProductionMarkerStream,
    filter: LegacyBlockFilter,
    visible_text: String,
    buffered_trusted: bool,
}

impl OdNextRunProtocol {
    /// 用本轮 production key 构造。
    pub fn new(production_key: impl Into<String>) -> Self {
        Self {
            marker: ProductionMarkerStream::new(production_key),
            filter: LegacyBlockFilter::default(),
            visible_text: String::new(),
            buffered_trusted: true,
        }
    }

    /// 喂入增量，返回本次应该展示的可见增量。
    pub fn push(&mut self, delta: &str, assistant_text: bool) -> String {
        self.buffered_trusted &= assistant_text;
        let filtered = self.filter.push(delta, false);
        let visible = self.marker.push(&filtered, false, self.buffered_trusted);
        if !self.filter.buffered() {
            self.buffered_trusted = true;
        }
        self.visible_text.push_str(&visible);
        visible
    }

    /// 结束本轮，返回解析结论与最后的可见增量。
    pub fn finish(&mut self) -> (OdNextReply, String) {
        let filtered = self.filter.push("", true);
        let visible_tail = self.marker.push(&filtered, true, self.buffered_trusted);
        self.visible_text.push_str(&visible_tail);
        let reply = OdNextReply {
            production_ready: self.marker.ready() && !self.visible_text.trim().is_empty(),
            visible_text: self.visible_text.clone(),
        };
        (reply, visible_tail)
    }
}
