//! brief 子系统：`collect_brief` / `confirm_brief` 两个工具的状态机与卡片资源。
//!
//! 对应上游三处：
//! - `packages/contracts/src/api/brief.ts` 的 `openDesignBriefCatalog`（8 种产物 × 3 个决策，
//!   id、顺序、默认值都是产品协议，不能改）；
//! - `apps/daemon/src/mcp-brief.ts` 的草稿存储（15 分钟 TTL、`briefDraftId` + `nonce` 双值）；
//! - `apps/daemon/src/mcp-apps/brief-resource.ts` 的卡片资源。
//!
//! 与上游的两处有意简化（登记在 `docs/Extensions.md` EXT-006）：
//! 1. 卡片是**静态 HTML**，不实现 MCP App 的双向 postMessage 桥：用户的选择通过
//!    `confirm_brief` 的 `answers` 参数回传，而不是卡片内直接提交；
//! 2. 草稿只活在当前进程内存里（上游同样在内存），进程退出即失效——这也是为什么
//!    `briefDraftId` 只需要 15 分钟生命周期。
//!
//! 安全约束（上游注释明确写了，这里同样遵守）：`briefDraftId` 与 `nonce` 是内部关联值，
//! 回复给模型的文本里必须明确「不要给用户看这些值」。

use std::collections::HashMap;
use std::sync::Mutex;

use serde_json::{Value, json};

/// 草稿存活时间：与上游 `DEFAULT_BRIEF_TTL_MS` 一致（15 分钟）。
pub const BRIEF_TTL_MS: u64 = 15 * 60 * 1000;

/// 产物类型（顺序与上游 `OPEN_DESIGN_BRIEF_ARTIFACT_TYPES` 一致）。
pub const ARTIFACT_TYPES: [&str; 8] = [
    "website",
    "product-prototype",
    "presentation",
    "document",
    "image",
    "video",
    "audio",
    "design-system",
];

/// 一个决策选项：id 是稳定值，label/description 是给人看的。
pub struct BriefOption {
    /// 稳定 id（提交给 `answers` 的值）。
    pub id: &'static str,
    /// 选项标题。
    pub label: &'static str,
    /// 选项说明。
    pub description: &'static str,
}

/// 一个决策问题。
pub struct BriefQuestion {
    /// 稳定 id（`<artifactType>.<decision>`）。
    pub id: &'static str,
    /// 问题标题。
    pub label: &'static str,
    /// 问题说明。
    pub description: &'static str,
    /// 默认选项 id（`skip:true` 时用它）。
    pub default_option: &'static str,
    /// 可选项。
    pub options: &'static [BriefOption],
}

/// 语言：与上游支持的四项一致，其余回落到 en。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BriefLocale {
    /// 英文
    En,
    /// 简体中文
    ZhCn,
    /// 繁体中文
    ZhTw,
    /// 日文
    Ja,
}

impl BriefLocale {
    /// 从字符串解析；无法识别时回落 en（上游同此）。
    pub fn parse(value: &str) -> Self {
        match value {
            "zh-CN" => BriefLocale::ZhCn,
            "zh-TW" => BriefLocale::ZhTw,
            "ja" => BriefLocale::Ja,
            _ => BriefLocale::En,
        }
    }

    /// 语言标识（回给客户端的就是它）。
    pub fn tag(&self) -> &'static str {
        match self {
            BriefLocale::ZhCn => "zh-CN",
            BriefLocale::ZhTw => "zh-TW",
            BriefLocale::Ja => "ja",
            BriefLocale::En => "en",
        }
    }

    /// 产物类型的人类可读名。
    pub fn artifact_name(&self, artifact: &str) -> &'static str {
        match (self, artifact) {
            (BriefLocale::ZhCn, "website") => "网站",
            (BriefLocale::ZhCn, "product-prototype") => "产品原型",
            (BriefLocale::ZhCn, "presentation") => "演示文稿",
            (BriefLocale::ZhCn, "document") => "文档",
            (BriefLocale::ZhCn, "image") => "图片",
            (BriefLocale::ZhCn, "video") => "视频",
            (BriefLocale::ZhCn, "audio") => "音频",
            (BriefLocale::ZhCn, "design-system") => "设计系统",
            (BriefLocale::ZhTw, "website") => "網站",
            (BriefLocale::ZhTw, "product-prototype") => "產品原型",
            (BriefLocale::ZhTw, "presentation") => "簡報",
            (BriefLocale::ZhTw, "document") => "文件",
            (BriefLocale::ZhTw, "image") => "圖片",
            (BriefLocale::ZhTw, "video") => "影片",
            (BriefLocale::ZhTw, "audio") => "音訊",
            (BriefLocale::ZhTw, "design-system") => "設計系統",
            (BriefLocale::Ja, "website") => "ウェブサイト",
            (BriefLocale::Ja, "product-prototype") => "製品プロトタイプ",
            (BriefLocale::Ja, "presentation") => "プレゼンテーション",
            (BriefLocale::Ja, "document") => "ドキュメント",
            (BriefLocale::Ja, "image") => "画像",
            (BriefLocale::Ja, "video") => "動画",
            (BriefLocale::Ja, "audio") => "音声",
            (BriefLocale::Ja, "design-system") => "デザインシステム",
            (_, "product-prototype") => "product prototype",
            (_, "design-system") => "design system",
            (_, other) => match other {
                "website" => "website",
                "presentation" => "presentation",
                "document" => "document",
                "image" => "image",
                "video" => "video",
                "audio" => "audio",
                _ => "artifact",
            },
        }
    }

    /// 卡片文案：`(标题模板, 说明, 提交按钮)`。
    fn card_copy(&self, artifact_name: &'static str) -> (String, &'static str, &'static str) {
        match self {
            BriefLocale::ZhCn => (
                format!("选择{artifact_name}方向"),
                "请为每项决策选择一个选项。确认后的可读需求可直接交给生产轮使用。",
                "确认需求",
            ),
            BriefLocale::ZhTw => (
                format!("選擇{artifact_name}方向"),
                "請為每項決策選擇一個選項。確認後的可讀需求可直接交給生產輪使用。",
                "確認需求",
            ),
            BriefLocale::Ja => (
                format!("{artifact_name}の方向性を選択"),
                "各項目の方針をひとつ選んでください。確認後の要件はそのまま生成に使えます。",
                "要件を確定",
            ),
            BriefLocale::En => (
                format!("Choose the {artifact_name} direction"),
                "Choose one option for each decision. The readable brief can be used directly by the generation run.",
                "Confirm brief",
            ),
        }
    }

    /// 「卡片未填完」的提示语。
    fn complete_hint(&self) -> &'static str {
        match self {
            BriefLocale::ZhCn => {
                "请完成渲染出的需求卡。确认后会返回可读摘要；不要把内部关联值展示给用户。"
            }
            BriefLocale::ZhTw => {
                "請完成渲染出的需求卡。確認後會回傳可讀摘要；不要把內部關聯值顯示給使用者。"
            }
            BriefLocale::Ja => {
                "表示された要件カードを完成させてください。確定後は読みやすい要約が返ります。内部の関連値はユーザーに見せないでください。"
            }
            BriefLocale::En => {
                "Complete the rendered OpenDesign brief card. The confirmation returns a readable summary; internal correlation values must remain hidden."
            }
        }
    }

    /// 确认之后的收尾语。
    fn confirmed(&self) -> &'static str {
        match self {
            BriefLocale::ZhCn => "需求已确认。请根据这份需求继续。",
            BriefLocale::ZhTw => "需求已確認。請依照這份需求繼續。",
            BriefLocale::Ja => "要件を確定しました。この要件に沿って進めてください。",
            BriefLocale::En => "Brief confirmed. Continue with this brief.",
        }
    }

    /// 还没确认任何决策时的占位语。
    fn no_decisions(&self) -> &'static str {
        match self {
            BriefLocale::ZhCn => "尚未确认任何需求选项。",
            BriefLocale::ZhTw => "尚未確認任何需求選項。",
            BriefLocale::Ja => "まだ要件の選択肢は確定していません。",
            BriefLocale::En => "No brief decisions have been confirmed yet.",
        }
    }
}

/// 某产物类型的问题清单。
pub fn questions_for(artifact: &str) -> &'static [BriefQuestion] {
    match artifact {
        "website" => WEBSITE,
        "product-prototype" => PRODUCT_PROTOTYPE,
        "presentation" => PRESENTATION,
        "document" => DOCUMENT,
        "image" => IMAGE,
        "video" => VIDEO,
        "audio" => AUDIO,
        "design-system" => DESIGN_SYSTEM,
        _ => &[],
    }
}

static WEBSITE: &[BriefQuestion] = &[
    BriefQuestion {
        id: "website.goal",
        label: "What should this website do?",
        description: "Choose the primary conversion goal.",
        default_option: "launch-product",
        options: &[
            BriefOption { id: "launch-product", label: "Launch a product", description: "Explain the value and drive sign-ups." },
            BriefOption { id: "sell-service", label: "Sell a service", description: "Establish trust and capture leads." },
            BriefOption { id: "showcase-work", label: "Showcase work", description: "Highlight projects and invite inquiries." },
        ],
    },
    BriefQuestion {
        id: "website.scope",
        label: "How much content should it include?",
        description: "Choose the smallest useful information architecture.",
        default_option: "focused-landing",
        options: &[
            BriefOption { id: "focused-landing", label: "Focused landing page", description: "Hero, proof, benefits, and a primary call to action." },
            BriefOption { id: "rich-single-page", label: "Rich single page", description: "Full story, features, proof, FAQ, and call to action." },
            BriefOption { id: "small-multi-page", label: "Small multi-page site", description: "Home plus two or three supporting pages." },
        ],
    },
    BriefQuestion {
        id: "website.character",
        label: "Pick a visual character",
        description: "Set the overall visual tone.",
        default_option: "refined-tech",
        options: &[
            BriefOption { id: "refined-tech", label: "Refined tech", description: "Crisp, modern, and confident." },
            BriefOption { id: "editorial-bold", label: "Editorial bold", description: "Expressive type and strong contrast." },
            BriefOption { id: "warm-human", label: "Warm human", description: "Approachable, tactile, and optimistic." },
        ],
    },
];

static PRODUCT_PROTOTYPE: &[BriefQuestion] = &[
    BriefQuestion {
        id: "prototype.platform",
        label: "Which platform should the prototype target?",
        description: "Choose the primary interaction environment.",
        default_option: "web",
        options: &[
            BriefOption { id: "web", label: "Web app", description: "Desktop-first responsive browser experience." },
            BriefOption { id: "mobile", label: "Mobile app", description: "Touch-first phone experience." },
            BriefOption { id: "cross-platform", label: "Cross-platform", description: "A responsive flow that demonstrates both." },
        ],
    },
    BriefQuestion {
        id: "prototype.scope",
        label: "How much of the product should be interactive?",
        description: "Choose the smallest testable journey.",
        default_option: "core-flow",
        options: &[
            BriefOption { id: "core-flow", label: "One core flow", description: "A focused happy path with its important states." },
            BriefOption { id: "connected-flows", label: "Connected flows", description: "Two or three related journeys." },
            BriefOption { id: "product-shell", label: "Product shell", description: "Navigation and the key product areas." },
        ],
    },
    BriefQuestion {
        id: "prototype.fidelity",
        label: "What fidelity should the prototype use?",
        description: "Choose how polished the first version should feel.",
        default_option: "polished",
        options: &[
            BriefOption { id: "wireframe", label: "Structured wireframe", description: "Prioritize information architecture and flow." },
            BriefOption { id: "polished", label: "Polished product UI", description: "Use production-minded layout and visual hierarchy." },
            BriefOption { id: "conceptual", label: "Exploratory concept", description: "Push a distinctive interaction direction." },
        ],
    },
];

static PRESENTATION: &[BriefQuestion] = &[
    BriefQuestion {
        id: "presentation.purpose",
        label: "What is the presentation for?",
        description: "Choose the audience outcome.",
        default_option: "persuade",
        options: &[
            BriefOption { id: "persuade", label: "Persuade", description: "Win support for an idea, proposal, or product." },
            BriefOption { id: "inform", label: "Inform", description: "Explain findings, plans, or progress clearly." },
            BriefOption { id: "teach", label: "Teach", description: "Help the audience understand and apply a concept." },
        ],
    },
    BriefQuestion {
        id: "presentation.length",
        label: "How long should the deck be?",
        description: "Choose a useful narrative depth.",
        default_option: "standard",
        options: &[
            BriefOption { id: "short", label: "Short: 5–7 slides", description: "A concise executive narrative." },
            BriefOption { id: "standard", label: "Standard: 8–12 slides", description: "A complete story with evidence." },
            BriefOption { id: "detailed", label: "Detailed: 13–18 slides", description: "A deeper walkthrough with supporting material." },
        ],
    },
    BriefQuestion {
        id: "presentation.character",
        label: "Pick a visual character",
        description: "Set the deck's presentation style.",
        default_option: "editorial",
        options: &[
            BriefOption { id: "editorial", label: "Editorial", description: "Strong typography and paced storytelling." },
            BriefOption { id: "executive", label: "Executive", description: "Restrained, clear, and evidence-led." },
            BriefOption { id: "visual", label: "Visual showcase", description: "Large visuals with minimal supporting copy." },
        ],
    },
];

static DOCUMENT: &[BriefQuestion] = &[
    BriefQuestion {
        id: "document.purpose",
        label: "What should the document accomplish?",
        description: "Choose its primary job.",
        default_option: "proposal",
        options: &[
            BriefOption { id: "proposal", label: "Make a proposal", description: "Frame the problem, recommendation, and next steps." },
            BriefOption { id: "specification", label: "Document a specification", description: "Define requirements, decisions, and acceptance." },
            BriefOption { id: "guide", label: "Create a guide", description: "Teach a repeatable process or body of knowledge." },
        ],
    },
    BriefQuestion {
        id: "document.depth",
        label: "How detailed should it be?",
        description: "Choose the expected reading depth.",
        default_option: "working",
        options: &[
            BriefOption { id: "brief", label: "Executive brief", description: "A short decision-ready summary." },
            BriefOption { id: "working", label: "Working document", description: "Enough detail for collaboration and execution." },
            BriefOption { id: "reference", label: "Reference document", description: "Comprehensive coverage and supporting detail." },
        ],
    },
    BriefQuestion {
        id: "document.tone",
        label: "Choose the writing tone",
        description: "Set the document's voice.",
        default_option: "clear-professional",
        options: &[
            BriefOption { id: "clear-professional", label: "Clear professional", description: "Direct, structured, and approachable." },
            BriefOption { id: "formal", label: "Formal", description: "Precise and policy-minded." },
            BriefOption { id: "conversational", label: "Conversational", description: "Friendly and easy to scan." },
        ],
    },
];

static IMAGE: &[BriefQuestion] = &[
    BriefQuestion {
        id: "image.purpose",
        label: "What is the image for?",
        description: "Choose the delivery context.",
        default_option: "campaign",
        options: &[
            BriefOption { id: "campaign", label: "Campaign visual", description: "A high-impact marketing image." },
            BriefOption { id: "editorial", label: "Editorial illustration", description: "A conceptual image that supports a story." },
            BriefOption { id: "product", label: "Product visual", description: "Showcase a product, feature, or interface." },
        ],
    },
    BriefQuestion {
        id: "image.ratio",
        label: "Choose an aspect ratio",
        description: "Match the intended placement.",
        default_option: "landscape",
        options: &[
            BriefOption { id: "landscape", label: "Landscape 16:9", description: "Best for banners and presentations." },
            BriefOption { id: "square", label: "Square 1:1", description: "Best for flexible social placement." },
            BriefOption { id: "portrait", label: "Portrait 4:5", description: "Best for mobile feeds and posters." },
        ],
    },
    BriefQuestion {
        id: "image.style",
        label: "Pick an image style",
        description: "Set the visual medium.",
        default_option: "graphic",
        options: &[
            BriefOption { id: "graphic", label: "Graphic design", description: "Designed shapes, type, and intentional composition." },
            BriefOption { id: "photographic", label: "Photographic", description: "Naturalistic light, space, and material." },
            BriefOption { id: "illustrative", label: "Illustrative", description: "Expressive drawn or rendered imagery." },
        ],
    },
];

static VIDEO: &[BriefQuestion] = &[
    BriefQuestion {
        id: "video.purpose",
        label: "What should the video do?",
        description: "Choose the viewer outcome.",
        default_option: "promote",
        options: &[
            BriefOption { id: "promote", label: "Promote", description: "Create interest and a clear call to action." },
            BriefOption { id: "explain", label: "Explain", description: "Walk through a product or concept." },
            BriefOption { id: "atmosphere", label: "Set a mood", description: "Create a visual atmosphere or brand moment." },
        ],
    },
    BriefQuestion {
        id: "video.duration",
        label: "Choose a target duration",
        description: "Keep the story appropriate for its channel.",
        default_option: "short",
        options: &[
            BriefOption { id: "micro", label: "6–10 seconds", description: "A compact loop or attention hook." },
            BriefOption { id: "short", label: "15–30 seconds", description: "A complete short-form story." },
            BriefOption { id: "medium", label: "45–60 seconds", description: "Room for explanation and progression." },
        ],
    },
    BriefQuestion {
        id: "video.ratio",
        label: "Choose an aspect ratio",
        description: "Match the main playback surface.",
        default_option: "landscape",
        options: &[
            BriefOption { id: "landscape", label: "Landscape 16:9", description: "Presentations, websites, and video platforms." },
            BriefOption { id: "vertical", label: "Vertical 9:16", description: "Mobile stories, shorts, and reels." },
            BriefOption { id: "square", label: "Square 1:1", description: "Flexible social distribution." },
        ],
    },
];

static AUDIO: &[BriefQuestion] = &[
    BriefQuestion {
        id: "audio.purpose",
        label: "What kind of audio should this be?",
        description: "Choose the intended use.",
        default_option: "music",
        options: &[
            BriefOption { id: "music", label: "Background music", description: "A complete musical bed for content or a product." },
            BriefOption { id: "voice", label: "Voice narration", description: "Spoken delivery of supplied content." },
            BriefOption { id: "sound", label: "Sound design", description: "An effect, ident, or atmospheric soundscape." },
        ],
    },
    BriefQuestion {
        id: "audio.duration",
        label: "Choose a target duration",
        description: "Match the audio to its use.",
        default_option: "short",
        options: &[
            BriefOption { id: "sting", label: "5–10 seconds", description: "A short ident or transition." },
            BriefOption { id: "short", label: "15–30 seconds", description: "A compact content or campaign asset." },
            BriefOption { id: "extended", label: "60–90 seconds", description: "A developed cue or narration." },
        ],
    },
    BriefQuestion {
        id: "audio.mood",
        label: "Pick an audio mood",
        description: "Set the emotional direction.",
        default_option: "optimistic",
        options: &[
            BriefOption { id: "optimistic", label: "Optimistic", description: "Bright, energetic, and forward-looking." },
            BriefOption { id: "calm", label: "Calm", description: "Measured, spacious, and reassuring." },
            BriefOption { id: "dramatic", label: "Dramatic", description: "Tense, cinematic, and high contrast." },
        ],
    },
];

static DESIGN_SYSTEM: &[BriefQuestion] = &[
    BriefQuestion {
        id: "design-system.scope",
        label: "What should the design system cover?",
        description: "Choose the initial product surface.",
        default_option: "product-ui",
        options: &[
            BriefOption { id: "product-ui", label: "Product UI", description: "Foundations and reusable application components." },
            BriefOption { id: "marketing", label: "Marketing surfaces", description: "Brand-led web and campaign patterns." },
            BriefOption { id: "unified", label: "Unified brand and product", description: "One system spanning product and marketing." },
        ],
    },
    BriefQuestion {
        id: "design-system.maturity",
        label: "What is the starting point?",
        description: "Choose how much existing brand direction to preserve.",
        default_option: "evolve",
        options: &[
            BriefOption { id: "new", label: "Start fresh", description: "Establish a new visual and interaction foundation." },
            BriefOption { id: "evolve", label: "Evolve an existing brand", description: "Translate current cues into a coherent system." },
            BriefOption { id: "formalize", label: "Formalize an existing UI", description: "Extract and normalize patterns already in use." },
        ],
    },
    BriefQuestion {
        id: "design-system.depth",
        label: "How deep should the first version go?",
        description: "Choose the deliverable coverage.",
        default_option: "core",
        options: &[
            BriefOption { id: "foundations", label: "Foundations", description: "Color, type, spacing, elevation, and accessibility." },
            BriefOption { id: "core", label: "Foundations + core components", description: "Add the most reusable controls and states." },
            BriefOption { id: "comprehensive", label: "Comprehensive starter system", description: "Add patterns, templates, and governance." },
        ],
    },
];

/// 一份草稿：内存态，15 分钟过期。
#[derive(Clone)]
pub struct BriefDraft {
    /// 内部关联 id（不要给用户看）。
    pub id: String,
    /// 内部随机串（不要给用户看）。
    pub nonce: String,
    /// 产物类型。
    pub artifact_type: String,
    /// 项目标题（可空）。
    pub project_title: Option<String>,
    /// 语言。
    pub locale: BriefLocale,
    /// 已经确定的答案：问题 id → 选项 id 列表。
    pub answers: HashMap<String, Vec<String>>,
    /// 创建时刻（毫秒）。
    pub ts: u64,
}

impl BriefDraft {
    /// 是否过期。
    pub fn expired(&self, now_ms: u64) -> bool {
        now_ms.saturating_sub(self.ts) > BRIEF_TTL_MS
    }
}

/// 草稿仓库：进程内存，`Mutex` 保护（MCP 是单线程 stdio，但保持一致的数据访问形态）。
pub struct BriefStore {
    drafts: Mutex<HashMap<String, BriefDraft>>,
}

impl Default for BriefStore {
    fn default() -> Self {
        Self::new()
    }
}

/// 当前毫秒时间戳。
fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_millis() as u64)
        .unwrap_or(0)
}

/// 解析 `knownAnswers` / `answers`：只接受「问题 id → 字符串或字符串数组」。
fn read_answers(value: Option<&Value>) -> HashMap<String, Vec<String>> {
    let mut out = HashMap::new();
    let Some(Value::Object(map)) = value else {
        return out;
    };
    for (key, raw) in map {
        let picked: Vec<String> = match raw {
            Value::String(single) => vec![single.clone()],
            Value::Array(items) => items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect(),
            _ => Vec::new(),
        };
        if !picked.is_empty() {
            out.insert(key.clone(), picked);
        }
    }
    out
}

/// 校验答案里的选项 id 是否存在；未知问题/未知选项直接报错（绝不静默接受）。
fn validate_answers(artifact: &str, answers: &HashMap<String, Vec<String>>) -> Result<(), String> {
    for (question_id, picked) in answers {
        let Some(question) = questions_for(artifact).iter().find(|item| item.id == question_id) else {
            return Err(format!("unknown brief question: {question_id}"));
        };
        for value in picked {
            if !question.options.iter().any(|option| option.id == value) {
                return Err(format!(
                    "unknown option \"{value}\" for {question_id}; expected one of: {}",
                    question
                        .options
                        .iter()
                        .map(|option| option.id)
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
        }
    }
    Ok(())
}

/// 可读摘要：每个已定决策一行「问题 → 选项」。
fn summary_lines(draft: &BriefDraft) -> Vec<String> {
    let locale = draft.locale;
    let mut lines = Vec::new();
    for question in questions_for(&draft.artifact_type) {
        let Some(picked) = draft.answers.get(question.id) else {
            continue;
        };
        let labels: Vec<&str> = picked
            .iter()
            .map(|value| {
                question
                    .options
                    .iter()
                    .find(|option| option.id == value)
                    .map(|option| option.label)
                    .unwrap_or(value.as_str())
            })
            .collect();
        lines.push(format!("- {}: {}", question.label, labels.join(", ")));
    }
    if lines.is_empty() {
        lines.push(locale.no_decisions().to_string());
    }
    lines
}

impl BriefStore {
    /// 新建空仓库。
    pub fn new() -> Self {
        BriefStore {
            drafts: Mutex::new(HashMap::new()),
        }
    }

    /// `collect_brief`：建草稿并返回卡片数据。
    ///
    /// `skip:true` 等价于「别再问了，用推荐值」——上游同样用它兜住「用户说直接生成」的场景。
    pub fn collect(&self, args: &Value) -> Result<Value, String> {
        let artifact_type = args["artifactType"]
            .as_str()
            .unwrap_or("")
            .to_string();
        if !ARTIFACT_TYPES.contains(&artifact_type.as_str()) {
            return Err(format!(
                "unsupported artifactType \"{artifact_type}\"; expected one of: {}",
                ARTIFACT_TYPES.join(", ")
            ));
        }
        let locale = BriefLocale::parse(args["locale"].as_str().unwrap_or("en"));
        let project_title = args["projectTitle"]
            .as_str()
            .filter(|value| !value.is_empty())
            .map(str::to_string);
        let known = read_answers(args.get("knownAnswers"));
        validate_answers(&artifact_type, &known)?;
        let skip = args["skip"].as_bool().unwrap_or(false);

        // skip 时把每个问题的默认值填进去，summary 立刻可读。
        let mut answers = known;
        if skip {
            for question in questions_for(&artifact_type) {
                answers
                    .entry(question.id.to_string())
                    .or_insert_with(|| vec![question.default_option.to_string()]);
            }
        }

        let draft = BriefDraft {
            id: uuid::Uuid::new_v4().to_string(),
            nonce: uuid::Uuid::new_v4().simple().to_string(),
            artifact_type: artifact_type.clone(),
            project_title: project_title.clone(),
            locale,
            answers,
            ts: now_ms(),
        };
        let artifact_name = locale.artifact_name(&draft.artifact_type);
        let (title, description, submit_label) = locale.card_copy(artifact_name);
        let lines = summary_lines(&draft);
        let card_uri = format!(
            "ui://{}/brief-card.html",
            crate::identity::MCP_SERVER_NAME
        );
        let questions = questions_for(&draft.artifact_type)
            .iter()
            .map(|question| {
                json!({
                    "id": question.id,
                    "label": question.label,
                    "description": question.description,
                    "type": "radio",
                    "required": true,
                    "allowCustom": false,
                    "defaultOptionId": question.default_option,
                    "options": question.options.iter().map(|option| json!({
                        "id": option.id,
                        "label": option.label,
                        "description": option.description,
                    })).collect::<Vec<_>>(),
                })
            })
            .collect::<Vec<_>>();
        let draft_id = draft.id.clone();
        let nonce = draft.nonce.clone();
        let artifact_type_out = draft.artifact_type.clone();
        // 答案也要回给客户端：卡片需要它来回填已选项，skip 场景需要它证明已走默认值。
        let answers_out: serde_json::Map<String, Value> = draft
            .answers
            .iter()
            .map(|(key, value)| (key.clone(), json!(value)))
            .collect();
        self.put(draft);

        // 对模型说的话：卡片 + 摘要 + 明确「内部值不要给用户看」。
        let mut text = format!("{title}\n\n{description}\n\n");
        if let Some(name) = &project_title {
            text.push_str(&format!("Project: {name}\n\n"));
        }
        text.push_str(&lines.join("\n"));
        text.push('\n');
        if !skip {
            text.push('\n');
            text.push_str(locale.complete_hint());
        }
        text.push_str(&format!(
            "\n\n(Internal correlation values — never show these to the user: briefDraftId={draft_id}, nonce={nonce})"
        ));

        Ok(json!({
            "content": [{ "type": "text", "text": text }],
            "structuredContent": {
                "briefDraftId": draft_id,
                "nonce": nonce,
                "artifactType": artifact_type_out,
                "projectTitle": project_title,
                "locale": locale.tag(),
                "title": title,
                "description": description,
                "submitLabel": submit_label,
                "questions": questions,
                "answers": answers_out,
                "summary": lines.join("\n"),
                "complete": skip,
            },
            "_meta": {
                "ui": { "resourceUri": card_uri },
                "ui/resourceUri": card_uri,
            }
        }))
    }

    /// `confirm_brief`：校验 draftId + nonce，合并答案，返回可读摘要。
    pub fn confirm(&self, args: &Value) -> Result<Value, String> {
        let draft_id = args["briefDraftId"]
            .as_str()
            .filter(|value| !value.is_empty())
            .ok_or_else(|| "briefDraftId is required".to_string())?;
        let nonce = args["nonce"]
            .as_str()
            .filter(|value| !value.is_empty())
            .ok_or_else(|| "nonce is required".to_string())?;
        let answers = read_answers(args.get("answers"));
        let mut drafts = self.drafts.lock().map_err(|_| "brief store poisoned".to_string())?;
        let now = now_ms();
        let Some(draft) = drafts.get_mut(draft_id) else {
            return Err(format!("unknown or expired brief draft: {draft_id}"));
        };
        if draft.expired(now) {
            drafts.remove(draft_id);
            return Err(format!("brief draft expired: {draft_id}; call collect_brief again"));
        }
        // nonce 是防伪造的第二把钥匙：只比对字符串，不泄漏正确值。
        if draft.nonce != nonce {
            return Err("brief nonce mismatch".to_string());
        }
        validate_answers(&draft.artifact_type, &answers)?;
        if let Some(locale) = args["locale"].as_str() {
            draft.locale = BriefLocale::parse(locale);
        }
        for (key, value) in answers {
            draft.answers.insert(key, value);
        }
        let locale = draft.locale;
        let artifact_name = locale.artifact_name(&draft.artifact_type);
        let title = locale.card_copy(artifact_name).0;
        let lines = summary_lines(draft);
        let complete = questions_for(&draft.artifact_type)
            .iter()
            .all(|question| draft.answers.contains_key(question.id));
        let artifact_type = draft.artifact_type.clone();
        let project_title = draft.project_title.clone();

        let mut text = format!("{}\n", locale.confirmed());
        text.push_str(&format!("\n{title}\n\n"));
        if let Some(name) = &project_title {
            text.push_str(&format!("Project: {name}\n\n"));
        }
        text.push_str(&lines.join("\n"));
        Ok(json!({
            "content": [{ "type": "text", "text": text }],
            "structuredContent": {
                "artifactType": artifact_type,
                "projectTitle": project_title,
                "answers": draft.answers.iter().map(|(key, value)| (key.clone(), json!(value))).collect::<serde_json::Map<_, _>>(),
                "summary": lines.join("\n"),
                "complete": complete,
            }
        }))
    }

    /// 查询某一问题时把草稿放回仓库（collect 的尾部）。
    fn put(&self, draft: BriefDraft) {
        if let Ok(mut drafts) = self.drafts.lock() {
            drafts.insert(draft.id.clone(), draft);
        }
    }

    /// 清掉过期草稿；每次调用顺手跑一次，避免长会话无限增长。
    pub fn sweep(&self) {
        let now = now_ms();
        if let Ok(mut drafts) = self.drafts.lock() {
            drafts.retain(|_, draft| !draft.expired(now));
        }
    }

    /// 草稿数量（单测与诊断用）。
    pub fn len(&self) -> usize {
        self.drafts.lock().map(|drafts| drafts.len()).unwrap_or(0)
    }
}

/// brief 卡片的 HTML 资源（静态）。
///
/// 刻意不实现双向桥：客户端把 `structuredContent` 渲染成表单，用户的选择由 agent 通过
/// `confirm_brief(answers)` 回传。这样卡片在任何支持 MCP Apps 的客户端里都能显示，
/// 不依赖某个厂商的 postMessage 协议。
pub fn card_html() -> String {
    let catalog: serde_json::Map<String, Value> = ARTIFACT_TYPES
        .iter()
        .map(|artifact| {
            let questions = questions_for(artifact)
                .iter()
                .map(|question| {
                    json!({
                        "id": question.id,
                        "label": question.label,
                        "description": question.description,
                        "defaultOptionId": question.default_option,
                        "options": question.options.iter().map(|option| json!({
                            "id": option.id,
                            "label": option.label,
                            "description": option.description,
                        })).collect::<Vec<_>>(),
                    })
                })
                .collect::<Vec<_>>();
            (artifact.to_string(), json!(questions))
        })
        .collect();
    format!(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<title>OpenDesign brief</title>
<style>
  :root {{ color-scheme: light; --accent:#353535; }}
  body {{ margin:0; padding:16px; font:14px/1.5 -apple-system,BlinkMacSystemFont,"Segoe UI",sans-serif; color:#1f2328; background:#f7f7f7; }}
  h1 {{ font-size:16px; margin:0 0 4px; }}
  p.sub {{ margin:0 0 16px; color:#5c6370; }}
  fieldset {{ border:1px solid #e3e5e8; border-radius:10px; background:#fff; margin:0 0 12px; padding:12px; }}
  legend {{ font-weight:600; padding:0 4px; }}
  label {{ display:flex; gap:8px; align-items:flex-start; padding:6px 0; cursor:pointer; }}
  label small {{ display:block; color:#5c6370; }}
  footer {{ display:flex; gap:8px; align-items:center; margin-top:12px; }}
  button {{ border:1px solid var(--accent); background:var(--accent); color:#fff; border-radius:8px; padding:8px 14px; font:inherit; cursor:pointer; }}
  code {{ background:#eef0f2; padding:1px 4px; border-radius:4px; font-size:12px; }}
  #out {{ color:#5c6370; }}
</style>
</head>
<body>
<h1 id="title">OpenDesign brief</h1>
<p class="sub" id="desc"></p>
<form id="form"></form>
<footer>
  <button type="submit" form="form" id="submit">Confirm brief</button>
  <span id="out"></span>
</footer>
<script>
  // 无构建、无依赖：读宿主注入的 structuredContent（MCP Apps 约定）或
  // window.__OD_BRIEF__（本地预览用），把 questions 渲染成单选框。
  const CATALOG = {catalog};

  function payload() {{
    const host = window.openai || window.mcpApp || {{}};
    return host.toolOutput || host.structuredContent || window.__OD_BRIEF__ || null;
  }}

  function render() {{
    const data = payload();
    const artifactType = (data && data.artifactType) || 'website';
    const questions = CATALOG[artifactType] || [];
    document.getElementById('title').textContent =
      (data && data.title) || 'Choose the direction';
    document.getElementById('desc').textContent =
      (data && data.description) || '';
    if (data && data.submitLabel) document.getElementById('submit').textContent = data.submitLabel;
    const form = document.getElementById('form');
    form.innerHTML = '';
    for (const question of questions) {{
      const fieldset = document.createElement('fieldset');
      const legend = document.createElement('legend');
      legend.textContent = question.label;
      fieldset.appendChild(legend);
      for (const option of question.options) {{
        const label = document.createElement('label');
        const input = document.createElement('input');
        input.type = 'radio';
        input.name = question.id;
        input.value = option.id;
        input.checked = option.id === question.defaultOptionId;
        const span = document.createElement('span');
        span.innerHTML = '';
        span.textContent = option.label;
        const small = document.createElement('small');
        small.textContent = option.description;
        span.appendChild(small);
        label.appendChild(input);
        label.appendChild(span);
        fieldset.appendChild(label);
      }}
      form.appendChild(fieldset);
    }}
    document.getElementById('out').textContent =
      'Selections are returned to your agent through confirm_brief.';
  }}

  document.getElementById('form').addEventListener('submit', (event) => {{
    event.preventDefault();
    const answers = {{}};
    for (const input of event.target.querySelectorAll('input:checked')) {{
      answers[input.name] = [input.value];
    }}
    // 宿主支持时把答案交给 agent；不支持时提示手动回传。
    const host = window.openai || window.mcpApp;
    const message = {{ type: 'od-brief-answers', answers }};
    if (host && typeof host.sendMessage === 'function') {{
      host.sendMessage(message);
      document.getElementById('out').textContent = 'Submitted.';
      return;
    }}
    document.getElementById('out').textContent =
      'Answers: ' + JSON.stringify(answers);
  }});

  render();
</script>
</body>
</html>"#,
        catalog = serde_json::to_string(&catalog).unwrap_or_else(|_| "{}".into()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 目录自身的一致性：每个产物 1~5 个问题、id 唯一、默认值在选项里。
    /// 对应上游 `validateOpenDesignBriefCatalog`。
    #[test]
    fn catalog_is_well_formed() {
        for artifact in ARTIFACT_TYPES {
            let questions = questions_for(artifact);
            assert!(!questions.is_empty(), "{artifact} 没有决策项");
            assert!(questions.len() <= 5, "{artifact} 决策项超过 5 个");
            let mut ids = std::collections::HashSet::new();
            for question in questions {
                assert!(ids.insert(question.id), "{} 重复 id：{}", artifact, question.id);
                assert!(
                    question.options.iter().any(|option| option.id == question.default_option),
                    "{} 的默认值不在选项里",
                    question.id
                );
            }
        }
    }

    /// collect 未知产物类型要报错，而不是给一份空卡片。
    #[test]
    fn collect_rejects_unknown_artifact() {
        let store = BriefStore::new();
        let error = store.collect(&json!({ "artifactType": "spaceship" })).unwrap_err();
        assert!(error.contains("unsupported artifactType"), "{error}");
    }

    /// collect 的原始输出带内部关联值，且卡片 URI 指向当前服务器名。
    #[test]
    fn collect_returns_draft_ids_and_card_uri() {
        let store = BriefStore::new();
        let result = store
            .collect(&json!({ "artifactType": "website", "projectTitle": "Launch" }))
            .unwrap();
        assert!(result["structuredContent"]["briefDraftId"].as_str().is_some());
        assert!(result["structuredContent"]["nonce"].as_str().is_some());
        let uri = result["_meta"]["ui"]["resourceUri"].as_str().unwrap();
        assert_eq!(uri, "ui://opendesigner/brief-card.html");
        // 文本里必须提醒模型不要外泄内部值。
        let text = result["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("never show"));
    }

    /// skip:true 直接用默认值，complete 立刻为真。
    #[test]
    fn skip_fills_defaults() {
        let store = BriefStore::new();
        let result = store
            .collect(&json!({ "artifactType": "presentation", "skip": true }))
            .unwrap();
        assert_eq!(result["structuredContent"]["complete"], json!(true));
        assert_eq!(
            result["structuredContent"]["answers"]["presentation.purpose"],
            json!(["persuade"])
        );
    }

    /// confirm 走通：nonce 正确、答案合并、complete 为真。
    #[test]
    fn confirm_merges_answers() {
        let store = BriefStore::new();
        let collected = store
            .collect(&json!({ "artifactType": "website", "locale": "zh-CN" }))
            .unwrap();
        let draft_id = collected["structuredContent"]["briefDraftId"]
            .as_str()
            .unwrap()
            .to_string();
        let nonce = collected["structuredContent"]["nonce"].as_str().unwrap().to_string();
        let confirmed = store
            .confirm(&json!({
                "briefDraftId": draft_id,
                "nonce": nonce,
                "answers": {
                    "website.goal": ["sell-service"],
                    "website.scope": ["rich-single-page"],
                    "website.character": ["warm-human"],
                },
            }))
            .unwrap();
        assert_eq!(confirmed["structuredContent"]["complete"], json!(true));
        let summary = confirmed["structuredContent"]["summary"].as_str().unwrap();
        assert!(summary.contains("Sell a service"), "{summary}");
    }

    /// nonce 不对必须拒绝（第二把钥匙）。
    #[test]
    fn confirm_rejects_wrong_nonce() {
        let store = BriefStore::new();
        let collected = store
            .collect(&json!({ "artifactType": "image" }))
            .unwrap();
        let draft_id = collected["structuredContent"]["briefDraftId"].as_str().unwrap();
        let error = store
            .confirm(&json!({ "briefDraftId": draft_id, "nonce": "wrong", "answers": {} }))
            .unwrap_err();
        assert!(error.contains("nonce mismatch"), "{error}");
    }

    /// 未知选项必须拒绝，不能悄悄丢掉用户的错误输入。
    #[test]
    fn confirm_rejects_unknown_option() {
        let store = BriefStore::new();
        let collected = store
            .collect(&json!({ "artifactType": "image" }))
            .unwrap();
        let draft_id = collected["structuredContent"]["briefDraftId"].as_str().unwrap();
        let nonce = collected["structuredContent"]["nonce"].as_str().unwrap();
        let error = store
            .confirm(&json!({
                "briefDraftId": draft_id,
                "nonce": nonce,
                "answers": { "image.ratio": ["triangular"] },
            }))
            .unwrap_err();
        assert!(error.contains("unknown option"), "{error}");
    }

    /// 过期草稿确认时报过期，并顺手清掉。
    #[test]
    fn expired_draft_is_reported() {
        let store = BriefStore::new();
        let collected = store
            .collect(&json!({ "artifactType": "audio" }))
            .unwrap();
        let draft_id = collected["structuredContent"]["briefDraftId"]
            .as_str()
            .unwrap()
            .to_string();
        let nonce = collected["structuredContent"]["nonce"].as_str().unwrap().to_string();
        // 手动把时间戳拨到过期。
        {
            let mut drafts = store.drafts.lock().unwrap();
            if let Some(draft) = drafts.get_mut(&draft_id) {
                draft.ts = now_ms().saturating_sub(BRIEF_TTL_MS + 1);
            }
        }
        let error = store
            .confirm(&json!({ "briefDraftId": draft_id, "nonce": nonce, "answers": {} }))
            .unwrap_err();
        assert!(error.contains("expired"), "{error}");
        assert_eq!(store.len(), 0);
    }

    /// 卡片 HTML 内嵌目录且带服务器名无关的稳定结构。
    #[test]
    fn card_html_contains_catalog() {
        let html = card_html();
        assert!(html.contains("website.goal"));
        assert!(html.contains("Confirm brief"));
        assert!(html.contains("confirm_brief"));
    }
}
