//! The production turn: exactly what the host sends once a plan's marker
//! settles.
//!
//! Ported from `packages/contracts/src/prompts/chat-turn-host-protocol.ts`,
//! `prompts/od-next-production-marker.ts`, `prompts/od-next-prompt-bundle.ts`,
//! `api/done-marker.ts`, `api/next-step-marker.ts` and
//! `api/artifact-focus-marker.ts`, plus
//! `apps/daemon/src/strategies/od-next/marker-continuation.ts` for the order.
//! `parity/turn-harness.ts` prints the upstream strings to diff against.

/// `renderDoneMarker`: the marker's opening tag is the only place it is written.
fn render_done_marker(key: &str) -> String {
    format!("<od-done key=\"{}\"/>", encode_xml_attribute(key))
}

/// `encodeXmlAttribute` in `next-step-marker.ts`.
fn encode_xml_attribute(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// `escapeXmlAttribute` in `od-next-prompt-bundle.ts` (apostrophes included).
fn escape_xml_attribute(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// `renderNextStepMarkerExample`.
fn render_next_step_marker_example(key: &str, suggestions: &[&str]) -> String {
    let safe_key = encode_xml_attribute(key);
    suggestions
        .iter()
        .map(|suggestion| {
            format!(
                "<od-next key=\"{safe_key}\" value=\"{}\"/>",
                encode_xml_attribute(suggestion)
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// `renderArtifactFocusMarkerExample`.
fn render_artifact_focus_marker_example(key: &str, open: Option<&str>, show: &[&str]) -> String {
    let mut attributes = vec![format!("key=\"{key}\"")];
    if let Some(open) = open {
        attributes.push(format!("open=\"{open}\""));
    }
    if !show.is_empty() {
        attributes.push(format!("show=\"{}\"", show.join(", ")));
    }
    format!("<od-focus {}/>", attributes.join(" "))
}

/// `normalizePromptLocale`: blank and English mean "no locale rule".
fn normalize_prompt_locale(locale: Option<&str>) -> Option<String> {
    let normalized = locale.map(str::trim).unwrap_or("");
    if normalized.is_empty() || normalized.eq_ignore_ascii_case("en") {
        return None;
    }
    Some(normalized.to_string())
}

/// `promptLanguageName`.
fn prompt_language_name(locale: &str) -> &str {
    match locale {
        "zh-CN" => "Simplified Chinese",
        "zh-TW" => "Traditional Chinese",
        other => other,
    }
}

/// `PROMPT_LOCALE_EXEMPT_TERMS_SENTENCE`.
const PROMPT_LOCALE_EXEMPT_TERMS_SENTENCE: &str = "Keep brand names, code, and technical identifiers as-is, and honor an explicit user request for a different output language.";

/// `nextStepLanguageRule`.
fn next_step_language_rule(locale: Option<&str>) -> String {
    let Some(normalized) = normalize_prompt_locale(locale) else {
        return "Write them in the language the user is speaking, and keep each under 120 characters.".to_string();
    };
    format!(
        "Write all three in {}: the OpenDesign UI locale for this run is `{normalized}`, and these three lines are user-visible chat prose, not machine-readable values. The markers above show the marker format only, not the output language.\n{}\nKeep each under 120 characters.",
        prompt_language_name(&normalized),
        PROMPT_LOCALE_EXEMPT_TERMS_SENTENCE,
    )
}

/// `odNextStageGate` for the `od_next_production` policy.
fn production_gate() -> String {
    [
        "OD Next host handoff gate:",
        "Use the three keyed host protocols below when the requested work is done and the actual deliverables have been written.",
        "If work is blocked, failed, canceled, or awaiting an essential answer, omit all three protocols. Describe any remaining gaps in normal prose; no structured state declaration is required.",
    ]
    .join("\n")
}

/// `renderArtifactFocusInstruction`.
fn render_artifact_focus_instruction(key: &str) -> String {
    if key.is_empty() {
        return String::new();
    }
    let open = render_artifact_focus_marker_example(key, Some("index.html"), &[]);
    let show = render_artifact_focus_marker_example(key, None, &["index.html", "report.md"]);
    [
        "Artifact focus:".to_string(),
        "The moment a file this turn created OR changed has real content in it — not while it is still empty, and not held back until the end of the turn — emit one marker naming it:".to_string(),
        open,
        "That switches the preview to it right then. Opening a file that is still empty reads as a bug to the user; waiting until the last sidecar asset is written leaves them watching a blank pane for minutes.".to_string(),
        format!("Separately, name this turn's deliverables — the files that deserve a result card in the conversation — on the same marker or on a later one: {show}"),
        "Only the deliverables. A page plus its stylesheet, its scripts, and a dozen images is ONE deliverable: name the page.".to_string(),
        "Changing an existing file is delivering it. A turn that only edited `index.html` and created nothing still declares `index.html`. \"Did I create this file\" is not the question — \"what should the user look at now\" is.".to_string(),
        "`show` NARROWS: it cuts this turn's file list down to what matters. Declare nothing and the host answers for you — it keeps the pages, documents and images this turn wrote and drops the stylesheets, scripts, icons and data files — which is a worse answer than yours whenever the turn touched more than one real deliverable, and no answer at all on a turn whose every written file was one of those dependencies. Nothing becomes unreachable either way: every file stays in the project file list.".to_string(),
        "Paths are relative to the project root, and `open` must be a file this turn wrote. Emit the marker again to change your mind: the last value of each attribute wins, and `open` and `show` are independent of each other.".to_string(),
        format!("This turn's key is {key}: copy it verbatim, never reuse an earlier one, and never invent one."),
        "The marker is protocol, not prose: do not mention it, do not explain it, and do not wrap it in a code fence.".to_string(),
    ]
    .join("\n")
}

/// `renderChatTurnHostProtocolInstructions(key, 'od_next_production', locale)`.
pub fn render_host_protocol(key: &str, locale: Option<&str>) -> String {
    if key.is_empty() {
        return String::new();
    }
    let done_marker = [
        "Turn completion marker:".to_string(),
        format!("This turn's key is {key}."),
        "When you finish working and are about to write the part the user actually reads — your answer, summary, or delivery note — emit exactly one marker immediately before it:".to_string(),
        render_done_marker(key),
        "Everything before the marker is filed as working narration into a collapsed execution log; everything after it is shown to the user directly. Emit it at most once, and only when the work is done.".to_string(),
        "The key is different every turn: copy the one above verbatim, never reuse an earlier one, and never invent one.".to_string(),
        "Skip the marker when you are ending the turn with a <question-form> or an <artifact> block — those already close the working phase on their own.".to_string(),
        "The marker is protocol, not prose: do not mention it, do not explain it, and do not wrap it in a code fence (a fenced marker is deliberately ignored).".to_string(),
    ]
    .join("\n");
    let next_steps = [
        "Follow-up suggestions:".to_string(),
        "As the very last thing in this turn — after your summary, delivery note, or <artifact> block — emit exactly three self-closing follow-up markers:".to_string(),
        render_next_step_marker_example(
            key,
            &[
                "Add an orders list page",
                "Switch the product cards to a two-column layout",
                "Add a dark mode",
            ],
        ),
        "Rules: exactly three markers, one suggestion in each value attribute, no bullets, no numbering, no trailing punctuation, and no paired opening/closing tag.".to_string(),
        "Each line is a concrete next action on what THIS turn actually produced, worded so the user could send it verbatim as their next message — not a topic, not a question, not an offer of help.".to_string(),
        next_step_language_rule(locale),
        format!("This turn's key is {key}: copy it verbatim, never reuse an earlier one, and never invent one."),
        "Skip all three markers when the turn produced nothing to iterate on — a greeting, a plain answer, a turn ending in a <question-form> — or when you have no useful suggestion. Omitting them is fine; padding them with filler is not.".to_string(),
        "The markers are protocol, not prose: do not mention them, do not explain them, and do not wrap them in a code fence.".to_string(),
    ]
    .join("\n");
    let artifact_focus = render_artifact_focus_instruction(key);
    [production_gate(), done_marker, next_steps, artifact_focus]
        .into_iter()
        .filter(|section| !section.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n---\n\n")
}

/// `cdata` in `od-next-prompt-bundle.ts`.
fn cdata(value: &str) -> String {
    format!("<![CDATA[{}]]>", value.replace("]]>", "]]]]><![CDATA[>"))
}

/// `serializeOdNextRequestTurnV1`.
pub fn compose_request_turn(
    task_execution_id: &str,
    stage: &str,
    task_run_index: u64,
    payload: &str,
) -> String {
    format!(
        "<open_design_request_turn schema=\"open-design.od-next-request-turn/v1\" task_execution_id=\"{}\" stage=\"{stage}\" task_run_index=\"{task_run_index}\">\n  <payload>\n    {}\n  </payload>\n</open_design_request_turn>",
        escape_xml_attribute(task_execution_id),
        cdata(payload),
    )
}

/// `composeOdNextMarkerProductionTurn`: the continuation payload plus the host
/// protocol, wrapped in the request-turn envelope.
pub fn compose_production_turn(
    task_execution_id: &str,
    task_run_index: u64,
    host_protocol_text: &str,
) -> String {
    let payload = format!("{CONTINUATION}\n\n{host_protocol_text}");
    compose_request_turn(task_execution_id, "production", task_run_index, &payload)
}

/// The frozen continuation text from `composeOdNextMarkerProductionTurn`.
const CONTINUATION: &str = "Continue the current session and execute the plan from the preceding
response within the user's latest explicit requirements and exclusions.
Use the language of the user's latest request for all user-facing text,
including the first progress update. This English host instruction does not
change the user's language. Do not narrate internal Skill IDs, routing,
provider parameters, shell commands, or runtime workspace paths. Mention
technical details only when the user needs them to use or assess the result.
For ordinary design requests, describe results in plain language instead of
listing CSS properties, framework internals, or implementation attributes.
If the user asked only for a plan, the preceding plan or continuation instruction
does not authorize artifact creation: provide the requested plan and stop.
Drop any unrequested wrapper, export, or extra deliverable from that plan.
Keep source files and assets necessary to produce the requested outputs.
Use the already loaded deliverable Skills and documented tool help for commands
and input shapes. Work within this project and its authorized references; do not
search Open Design's application source, other projects, or credentials to
reverse-engineer a tool. If a documented call fails, use its actual error and
help to correct the input; report an unavailable capability rather than inventing it.
Preserve non-conflicting requirements, assumptions, and design direction. This is the production turn; do not re-plan or request
confirmation of the accepted plan. Use the tools actually available, and choose
native subagents only when useful and supported. No structured plan, capability
proof, Runtime State, or hash is required. Do not emit od-production-ready again.
If an essential new question prevents work, ask it plainly through question-form.
Finish with a concise description of files actually produced and any remaining
gaps. Once the requested outputs exist, deliver without adding unrequested
syntax checks, validation scripts, screenshots, playback, or review loops.
Waiting for generation, rendering a requested final format, and registering a
live artifact are still production. A user's explicit request for testing takes
precedence; do not claim testing or playback that did not occur.
The sole default exception is the Core-authorized bounded check during actual
user-requested video-motion production; it does not apply to a loaded helper,
plan-only response, interactive animation, or unrelated follow-up.
Never claim that a plan, a tool invocation, or an absent file is delivery.";

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "5e819e50c013db87";

    #[test]
    fn markers_use_the_upstream_tags() {
        let host = render_host_protocol(KEY, None);
        assert!(host.contains(&format!("<od-done key=\"{KEY}\"/>")));
        assert!(host.contains(&format!(
            "<od-next key=\"{KEY}\" value=\"Add a dark mode\"/>"
        )));
        assert!(host.contains(&format!("<od-focus key=\"{KEY}\" open=\"index.html\"/>")));
        assert!(host.contains(&format!(
            "<od-focus key=\"{KEY}\" show=\"index.html, report.md\"/>"
        )));
    }

    #[test]
    fn chinese_locale_names_itself() {
        let host = render_host_protocol(KEY, Some("zh-CN"));
        assert!(host.contains("Write all three in Simplified Chinese: the OpenDesign UI locale for this run is `zh-CN`"));
        assert!(!render_host_protocol(KEY, Some("en")).contains("Simplified Chinese"));
    }

    #[test]
    fn production_turn_is_a_request_turn() {
        let host = render_host_protocol(KEY, None);
        let turn = compose_production_turn("task-1", 1, &host);
        assert!(turn.starts_with(
            "<open_design_request_turn schema=\"open-design.od-next-request-turn/v1\" task_execution_id=\"task-1\" stage=\"production\" task_run_index=\"1\">"
        ));
        assert!(turn.contains("<![CDATA[Continue the current session"));
        assert!(turn.ends_with("</open_design_request_turn>"));
        // The payload may name the marker ("Do not emit od-production-ready
        // again"), but it must never carry the request-gate control line.
        assert!(!turn.contains("<od-production-ready key="));
    }
}
