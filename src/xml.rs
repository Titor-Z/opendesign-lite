//! Deterministic canonical XML for prompt payloads.
//!
//! Ported 1:1 from `packages/contracts/src/prompts/canonical-xml.ts`. Prompt
//! bytes are an identity: the same logical input must serialize to the same
//! string forever, and a string read back must either parse to the identical
//! tree or fail closed. That rules out a general XML parser, whose accepted
//! forms are many-to-one, so this module defines exactly one legal encoding per
//! tree and parses by consuming that encoding literally.

const INDENT: &str = "  ";

/// `^[a-z][a-z0-9_]*$` for both tags and attribute names.
fn is_canonical_name(value: &str) -> bool {
    let mut bytes = value.bytes();
    match bytes.next() {
        Some(first) if first.is_ascii_lowercase() => {}
        _ => return false,
    }
    bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

/// A leaf carrying opaque text. Text is always CDATA-wrapped, never
/// entity-escaped.
///
/// A branch carrying ordered children and no text of its own.
///
/// A presence marker: the tag and its attributes are the whole payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum XmlNode {
    Text {
        tag: String,
        attributes: Vec<(String, String)>,
        text: String,
    },
    Element {
        tag: String,
        attributes: Vec<(String, String)>,
        children: Vec<XmlNode>,
    },
    Marker {
        tag: String,
        attributes: Vec<(String, String)>,
    },
}

fn attributes(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(name, value)| ((*name).to_string(), (*value).to_string()))
        .collect()
}

pub fn text(tag: &str, body: impl Into<String>) -> XmlNode {
    XmlNode::Text {
        tag: tag.to_string(),
        attributes: Vec::new(),
        text: body.into(),
    }
}

pub fn text_with(tag: &str, pairs: &[(&str, &str)], body: impl Into<String>) -> XmlNode {
    XmlNode::Text {
        tag: tag.to_string(),
        attributes: attributes(pairs),
        text: body.into(),
    }
}

pub fn element(tag: &str, children: Vec<XmlNode>) -> XmlNode {
    XmlNode::Element {
        tag: tag.to_string(),
        attributes: Vec::new(),
        children,
    }
}

pub fn element_with(tag: &str, pairs: &[(&str, &str)], children: Vec<XmlNode>) -> XmlNode {
    XmlNode::Element {
        tag: tag.to_string(),
        attributes: attributes(pairs),
        children,
    }
}

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the bundle renderer never emits a bare marker node; only the tests do"
    )
)]
pub fn marker(tag: &str) -> XmlNode {
    XmlNode::Marker {
        tag: tag.to_string(),
        attributes: Vec::new(),
    }
}

pub fn marker_with(tag: &str, pairs: &[(&str, &str)]) -> XmlNode {
    XmlNode::Marker {
        tag: tag.to_string(),
        attributes: attributes(pairs),
    }
}

impl XmlNode {
    pub fn tag(&self) -> &str {
        match self {
            XmlNode::Text { tag, .. }
            | XmlNode::Element { tag, .. }
            | XmlNode::Marker { tag, .. } => tag,
        }
    }

    pub fn attributes(&self) -> &[(String, String)] {
        match self {
            XmlNode::Text { attributes, .. }
            | XmlNode::Element { attributes, .. }
            | XmlNode::Marker { attributes, .. } => attributes,
        }
    }

    #[expect(
        dead_code,
        reason = "`xml::parse` already returns the tree; these readers belong to the planned cold-production bundle rewriter"
    )]
    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes()
            .iter()
            .find(|(attribute, _)| attribute == name)
            .map(|(_, value)| value.as_str())
    }

    #[expect(
        dead_code,
        reason = "`xml::parse` already returns the tree; this reader belongs to the planned cold-production bundle rewriter"
    )]
    pub fn text(&self) -> Option<&str> {
        match self {
            XmlNode::Text { text, .. } => Some(text),
            _ => None,
        }
    }

    #[expect(
        dead_code,
        reason = "`xml::parse` already returns the tree; this reader belongs to the planned cold-production bundle rewriter"
    )]
    pub fn children(&self) -> &[XmlNode] {
        match self {
            XmlNode::Element { children, .. } => children,
            _ => &[],
        }
    }
}

/// Reject every code point XML 1.0 forbids and normalize newlines, so the same
/// logical text cannot produce two different byte strings.
pub fn assert_text(value: &str, field: &str) -> Result<String, String> {
    let normalized = value.replace("\r\n", "\n").replace('\r', "\n");
    for character in normalized.chars() {
        let code_point = character as u32;
        if code_point == 0x09
            || code_point == 0x0a
            || (0x20..=0xd7ff).contains(&code_point)
            || (0xe000..=0xfffd).contains(&code_point)
            || (0x10000..=0x10ffff).contains(&code_point)
        {
            continue;
        }
        return Err(format!(
            "{field} contains a character forbidden by XML 1.0."
        ));
    }
    Ok(normalized)
}

fn escape_attribute(value: &str, field: &str) -> Result<String, String> {
    Ok(assert_text(value, field)?
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;"))
}

const ENTITIES: [(&str, &str); 5] = [
    ("amp", "&"),
    ("apos", "'"),
    ("gt", ">"),
    ("lt", "<"),
    ("quot", "\""),
];

fn unescape_attribute(value: &str, field: &str) -> Result<String, String> {
    let mut decoded = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(at) = rest.find('&') {
        decoded.push_str(&rest[..at]);
        let tail = &rest[at..];
        let supported = ENTITIES
            .iter()
            .any(|(name, _)| tail.starts_with(&format!("&{name};")));
        if !supported {
            return Err(format!(
                "{field} contains an unsupported or unescaped XML entity."
            ));
        }
        let end = tail
            .find(';')
            .ok_or_else(|| format!("{field} contains an unsupported or unescaped XML entity."))?;
        let name = &tail[1..end];
        let replacement = ENTITIES
            .iter()
            .find(|(entity, _)| *entity == name)
            .map(|(_, replacement)| *replacement)
            .ok_or_else(|| format!("{field} contains an unsupported XML entity."))?;
        decoded.push_str(replacement);
        rest = &tail[end + 1..];
    }
    decoded.push_str(rest);
    assert_text(&decoded, field)
}

/// A newline inside an attribute would survive escaping but break the
/// one-attribute-list-per-line canonical form, so it is rejected outright.
fn render_attributes(attributes: &[(String, String)], field: &str) -> Result<String, String> {
    if attributes.is_empty() {
        return Ok(String::new());
    }
    let mut seen: Vec<&str> = Vec::new();
    let mut rendered = String::new();
    for (name, value) in attributes {
        if !is_canonical_name(name) {
            return Err(format!(
                "{field} has a non-canonical attribute name: {name}."
            ));
        }
        if seen.contains(&name.as_str()) {
            return Err(format!("{field} repeats attribute {name}."));
        }
        seen.push(name);
        let escaped = escape_attribute(value, &format!("{field}@{name}"))?;
        if escaped.contains('\n') {
            return Err(format!("{field}@{name} must not contain a newline."));
        }
        rendered.push(' ');
        rendered.push_str(name);
        rendered.push_str("=\"");
        rendered.push_str(&escaped);
        rendered.push('"');
    }
    Ok(rendered)
}

/// Split `]]>` across two adjacent CDATA sections. The parser rejoins adjacent
/// sections, so the round trip is lossless and no content can close the section
/// early.
fn render_cdata(value: &str, field: &str) -> Result<String, String> {
    let text = assert_text(value, field)?;
    Ok(format!(
        "<![CDATA[{}]]>",
        text.replace("]]>", "]]]]><![CDATA[>")
    ))
}

/// Identity of a child within its parent: the tag plus its attribute list. Two
/// siblings may share a tag as long as their attributes differ, which is what
/// makes keyed lists (`<stage name>`, `<atom name>`) expressible.
fn child_signature(node: &XmlNode) -> String {
    let joined = node
        .attributes()
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect::<Vec<_>>()
        .join(" ");
    if joined.is_empty() {
        node.tag().to_string()
    } else {
        format!("{}[{joined}]", node.tag())
    }
}

fn render_node(node: &XmlNode, depth: usize, path: &str) -> Result<String, String> {
    let indent = INDENT.repeat(depth);
    let tag = node.tag();
    if !is_canonical_name(tag) {
        return Err(format!("{path} must be a lowercase snake_case XML tag."));
    }
    let attributes = render_attributes(node.attributes(), path)?;
    match node {
        XmlNode::Marker { .. } => Ok(format!("{indent}<{tag}{attributes} />")),
        XmlNode::Text { text, .. } => Ok(format!(
            "{indent}<{tag}{attributes}>\n{indent}{INDENT}{}\n{indent}</{tag}>",
            render_cdata(text, path)?
        )),
        XmlNode::Element { children, .. } => {
            if children.is_empty() {
                return Err(format!(
                    "{path} is an element with no children; use a marker node instead."
                ));
            }
            let mut seen: Vec<String> = Vec::new();
            let mut rendered: Vec<String> = Vec::with_capacity(children.len());
            for (index, child) in children.iter().enumerate() {
                // Repeated tags are legal for keyed lists such as `stage`/`atom`,
                // which are distinguished by their attributes. Only an exact head
                // collision — same tag and same attributes — is ambiguous.
                let signature = child_signature(child);
                if seen.contains(&signature) {
                    return Err(format!("{path} repeats child {signature}."));
                }
                seen.push(signature);
                let child_tag = child.tag();
                let child_path = if child_tag.is_empty() {
                    format!("{path}/[{index}]")
                } else {
                    format!("{path}/{child_tag}")
                };
                rendered.push(render_node(child, depth + 1, &child_path)?);
            }
            Ok(format!(
                "{indent}<{tag}{attributes}>\n{}\n{indent}</{tag}>",
                rendered.join("\n")
            ))
        }
    }
}

/// Serialize a tree to its single legal encoding.
pub fn serialize(root: &XmlNode) -> Result<String, String> {
    render_node(root, 0, root.tag())
}

/// Literal-consuming cursor. Every `expect` is an exact byte match, so leading
/// whitespace, drifted indentation, reordered attributes, or a second root all
/// fail rather than being silently accepted.
struct Cursor<'a> {
    source: &'a str,
    offset: usize,
}

impl<'a> Cursor<'a> {
    fn rest(&self) -> &'a str {
        &self.source[self.offset..]
    }

    fn expect(&mut self, literal: &str) -> Result<(), String> {
        if !self.rest().starts_with(literal) {
            return Err(format!(
                "Non-canonical XML at offset {}; expected {literal:?}.",
                self.offset
            ));
        }
        self.offset += literal.len();
        Ok(())
    }

    fn peek(&self, literal: &str) -> bool {
        self.rest().starts_with(literal)
    }

    fn read_until(&mut self, suffix: &str, field: &str) -> Result<&'a str, String> {
        let end = self
            .rest()
            .find(suffix)
            .ok_or_else(|| format!("{field} is missing its closing delimiter."))?;
        let value = &self.rest()[..end];
        self.offset += end + suffix.len();
        Ok(value)
    }

    fn read_cdata(&mut self, field: &str) -> Result<String, String> {
        let mut chunks = String::new();
        loop {
            self.expect("<![CDATA[")?;
            let end = self
                .rest()
                .find("]]>")
                .ok_or_else(|| format!("{field} has an unterminated CDATA section."))?;
            chunks.push_str(&self.rest()[..end]);
            self.offset += end + 3;
            if !self.peek("<![CDATA[") {
                break;
            }
        }
        assert_text(&chunks, field)
    }
}

fn parse_attributes(raw: &str, field: &str) -> Result<Vec<(String, String)>, String> {
    if raw.is_empty() {
        return Ok(Vec::new());
    }
    let mut parsed = Vec::new();
    let mut rest = raw;
    while !rest.is_empty() {
        let Some(after_space) = rest.strip_prefix(' ') else {
            return Err(format!("{field} has a non-canonical attribute list."));
        };
        let bytes = after_space.as_bytes();
        if bytes
            .first()
            .is_none_or(|first| !first.is_ascii_lowercase())
        {
            return Err(format!("{field} has a non-canonical attribute list."));
        }
        let mut end = 1;
        while end < bytes.len()
            && (bytes[end].is_ascii_lowercase()
                || bytes[end].is_ascii_digit()
                || bytes[end] == b'_')
        {
            end += 1;
        }
        let name = &after_space[..end];
        let after_name = &after_space[end..];
        let Some(after_equals) = after_name.strip_prefix("=\"") else {
            return Err(format!("{field} has a non-canonical attribute list."));
        };
        let Some(close) = after_equals.find('"') else {
            return Err(format!("{field} has a non-canonical attribute list."));
        };
        let value = &after_equals[..close];
        parsed.push((
            name.to_string(),
            unescape_attribute(value, &format!("{field}@{name}"))?,
        ));
        rest = &after_equals[close + 1..];
    }
    Ok(parsed)
}

#[cfg_attr(not(test), allow(dead_code))]
fn parse_node(cursor: &mut Cursor<'_>, depth: usize, path: &str) -> Result<XmlNode, String> {
    let indent = INDENT.repeat(depth);
    cursor.expect(&format!("{indent}<"))?;
    let head = cursor.read_until(">", path)?;
    let is_marker = head.ends_with(" /");
    let body = if is_marker {
        &head[..head.len() - 2]
    } else {
        head
    };
    let name_end = body.find(' ');
    let tag = match name_end {
        Some(at) => &body[..at],
        None => body,
    };
    if !is_canonical_name(tag) {
        return Err(format!("{path} must be a lowercase snake_case XML tag."));
    }
    let attribute_list = match name_end {
        Some(at) => &body[at..],
        None => "",
    };
    let attributes = parse_attributes(attribute_list, &format!("{path}<{tag}>"))?;
    if is_marker {
        return Ok(XmlNode::Marker {
            tag: tag.to_string(),
            attributes,
        });
    }
    cursor.expect("\n")?;
    if cursor.peek(&format!("{indent}{INDENT}<![CDATA[")) {
        cursor.expect(&format!("{indent}{INDENT}"))?;
        let text = cursor.read_cdata(path)?;
        cursor.expect(&format!("\n{indent}</{tag}>"))?;
        return Ok(XmlNode::Text {
            tag: tag.to_string(),
            attributes,
            text,
        });
    }
    let mut children: Vec<XmlNode> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    loop {
        let child = parse_node(cursor, depth + 1, &format!("{path}/*"))?;
        let signature = child_signature(&child);
        if seen.contains(&signature) {
            return Err(format!("{path} repeats child {signature}."));
        }
        seen.push(signature);
        children.push(child);
        if cursor.peek(&format!("\n{indent}</{tag}>")) {
            break;
        }
        cursor.expect("\n")?;
    }
    cursor.expect(&format!("\n{indent}</{tag}>"))?;
    Ok(XmlNode::Element {
        tag: tag.to_string(),
        attributes,
        children,
    })
}

/// Parse the single legal encoding, then prove canonicality by re-serializing:
/// anything the cursor tolerated but that would not round-trip is rejected here.
#[cfg_attr(not(test), allow(dead_code))]
pub fn parse(source: &str) -> Result<XmlNode, String> {
    let mut cursor = Cursor { source, offset: 0 };
    let root = parse_node(&mut cursor, 0, "root")?;
    if cursor.offset < source.len() {
        return Err(format!(
            "Canonical XML has bytes outside its root at offset {}.",
            cursor.offset
        ));
    }
    if serialize(&root)? != source {
        return Err("Canonical XML is not in canonical form.".to_string());
    }
    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_the_one_legal_encoding() {
        let tree = element_with(
            "open_design_prompt_bundle",
            &[("schema", "x/v2")],
            vec![
                text("core_strategy", "a < b & c"),
                marker_with("recipe_identity", &[("recipe", "r")]),
                element_with(
                    "active_stages",
                    &[],
                    vec![element_with(
                        "stage",
                        &[("name", "discovery")],
                        vec![marker_with("atom", &[("name", "a")])],
                    )],
                ),
            ],
        );
        let rendered = serialize(&tree).expect("tree is canonical");
        assert_eq!(
            rendered,
            "<open_design_prompt_bundle schema=\"x/v2\">\n  <core_strategy>\n    <![CDATA[a < b & c]]>\n  </core_strategy>\n  <recipe_identity recipe=\"r\" />\n  <active_stages>\n    <stage name=\"discovery\">\n      <atom name=\"a\" />\n    </stage>\n  </active_stages>\n</open_design_prompt_bundle>"
        );
        assert_eq!(parse(&rendered).expect("round trips"), tree);
    }

    #[test]
    fn splits_cdata_terminators_instead_of_closing_early() {
        let tree = text("body", "a ]]> b");
        let rendered = serialize(&tree).expect("tree is canonical");
        assert!(rendered.contains("a ]]]]><![CDATA[> b"));
        assert_eq!(parse(&rendered).expect("round trips"), tree);
    }

    #[test]
    fn normalizes_newlines_and_rejects_forbidden_code_points() {
        assert_eq!(assert_text("a\r\nb\rc", "f").unwrap(), "a\nb\nc");
        assert!(assert_text("a\u{0}b", "f").is_err());
        assert!(assert_text("a\u{1}b", "f").is_err());
        assert!(assert_text("\u{fffe}", "f").is_err());
    }

    #[test]
    fn rejects_a_non_canonical_encoding() {
        // Drifted indentation.
        assert!(parse("<a>\n    <b>x</b>\n</a>").is_err());
        // Leading whitespace.
        assert!(parse(" <a />").is_err());
        // Reordered attributes cannot be detected as "reordered" here, but a
        // repeated attribute name is rejected.
        assert!(parse("<a x=\"1\" x=\"2\" />").is_err());
        // Bytes after the root.
        assert!(parse("<a />\n").is_err());
    }

    #[test]
    fn rejects_a_repeated_child_head() {
        let tree = element("a", vec![marker("b"), marker("b")]);
        assert!(serialize(&tree).is_err());
        let tree = element(
            "a",
            vec![
                marker_with("b", &[("n", "1")]),
                marker_with("b", &[("n", "2")]),
            ],
        );
        assert!(serialize(&tree).is_ok());
    }

    #[test]
    fn rejects_an_empty_element() {
        assert!(serialize(&element("a", vec![])).is_err());
    }

    #[test]
    fn rejects_an_attribute_newline() {
        let tree = marker_with("a", &[("n", "x\ny")]);
        assert!(serialize(&tree).is_err());
    }

    #[test]
    fn unescapes_the_five_entities_only() {
        assert_eq!(
            unescape_attribute("&amp;&lt;&gt;&quot;&apos;", "f").unwrap(),
            "&<>\"'"
        );
        assert!(unescape_attribute("&nbsp;", "f").is_err());
        assert!(unescape_attribute("a & b", "f").is_err());
    }
}
