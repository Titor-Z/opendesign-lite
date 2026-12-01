//! 历史机器块的显示兼容过滤器。
//!
//! 一比一移植上游 `apps/daemon/src/strategies/od-next/protocol.ts` 的
//! `LegacyBlockFilter`：只做展示层清洗，不解析、不校验、不影响控制流。

/// 需要被吞掉的旧协议标签。
const TAGS: [&str; 2] = ["open-design-plan-contract", "open-design-runtime-state"];

/// 超长未闭合开头时的兜底阈值，与上游一致。
const PENDING_LIMIT: usize = 4096;

/// 上游 `LegacyBlockFilter`。
#[derive(Default)]
pub struct LegacyBlockFilter {
    pending: String,
    closing: Option<String>,
}

impl LegacyBlockFilter {
    /// 是否还有未处理完的字节。
    pub fn buffered(&self) -> bool {
        !self.pending.is_empty() || self.closing.is_some()
    }

    /// 喂入增量，返回过滤后的可见文本。
    pub fn push(&mut self, chunk: &str, finish: bool) -> String {
        self.pending.push_str(chunk);
        let mut out = String::new();
        while !self.pending.is_empty() {
            // 已经在某个块内部：直接跳到闭合标签之后。
            if let Some(closing) = self.closing.clone() {
                let lower = self.pending.to_lowercase();
                match lower.find(&closing) {
                    Some(end) => {
                        self.pending = self.pending[end + closing.len()..].to_string();
                        self.closing = None;
                        continue;
                    }
                    None => {
                        self.pending = if finish {
                            String::new()
                        } else {
                            let keep = closing.len().min(self.pending.len());
                            self.pending[self.pending.len() - keep..].to_string()
                        };
                        break;
                    }
                }
            }

            let lower = self.pending.to_lowercase();
            let earliest = TAGS
                .iter()
                .filter_map(|tag| lower.find(&format!("<{tag}")).map(|index| (index, *tag)))
                .min_by_key(|(index, _)| *index);

            match earliest {
                Some((index, tag)) => {
                    out.push_str(&self.pending[..index]);
                    out.push('\n');
                    self.pending = self.pending[index..].to_string();
                    match self.pending.find('>') {
                        Some(end) => {
                            self.pending = self.pending[end + 1..].to_string();
                            self.closing = Some(format!("</{tag}>"));
                        }
                        None => {
                            if finish || self.pending.len() > PENDING_LIMIT {
                                self.closing = Some(format!("</{tag}>"));
                                self.pending.clear();
                            }
                            break;
                        }
                    }
                }
                None => {
                    // 没有命中标签：若不是结束，则把可能是标签前缀的尾巴留住。
                    let hold = if finish {
                        0
                    } else {
                        TAGS.iter()
                            .map(|tag| format!("<{tag}"))
                            .map(|prefix| {
                                (1..prefix.len())
                                    .filter(|n| lower.ends_with(&prefix[..*n]))
                                    .max()
                                    .unwrap_or(0)
                            })
                            .max()
                            .unwrap_or(0)
                    };
                    let keep_from = self.pending.len() - hold;
                    out.push_str(&self.pending[..keep_from]);
                    self.pending = if hold > 0 {
                        self.pending[keep_from..].to_string()
                    } else {
                        String::new()
                    };
                    break;
                }
            }
        }
        out
    }
}
