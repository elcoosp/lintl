//! `lintl fmt` — the deterministic, opinionated JSX layout formatter
//! (architecture §8.6): Prettier-like markup indentation; PHP outside the
//! JSX roots — and PHP expressions inside `{ … }` — is left verbatim for
//! PHP-CS-Fixer/Pint/Mago.
//!
//! The formatter reprints every outermost JSX root from the scanner's AST
//! (raw source slices for attributes and expression bodies, normalized text
//! for text children) and splices it into the untouched source. Its output
//! is a fixed point: formatting twice equals formatting once.
//!
//! Layout contract (width 80):
//!
//! - An element or fragment whose children are only text/expressions and
//!   that fits on one line stays inline (`<h2>{$title}</h2>`).
//! - An element/fragment with element children, or one that overflows the
//!   width, breaks its children onto their own lines, indented two spaces
//!   from the opening tag; the closing tag aligns with the opening tag.
//! - Attributes stay on the opening-tag line when they fit; otherwise each
//!   attribute gets its own line, indented two spaces (`<Tag\n  a="1"\n>`).
//! - `<script>`, `<style>`, `<textarea>` and `<pre>` bodies are copied
//!   byte-for-byte (their content is significant whitespace/code).
//!
//! # Errors
//!
//! A source the scanner rejects returns the parse diagnostics unchanged;
//! the file is not formatted (the CLI refuses it untouched).

use crate::ast::{is_void_element, Attr, Element, Node};
use crate::scan::scan;
use crate::Diagnostic;

/// The formatting width budget, in columns (including the root's indent).
const WIDTH: usize = 80;

/// Format every outermost JSX root in `src`. PHP outside the roots and PHP
/// expressions inside `{ … }` stay verbatim.
///
/// # Errors
///
/// Returns the scanner's parse diagnostics when `src` does not parse.
pub fn format_source(src: &str) -> Result<String, Vec<Diagnostic>> {
    let parsed = scan(src);
    if !parsed.diagnostics.is_empty() {
        return Err(parsed.diagnostics);
    }
    let mut roots = parsed.roots;
    roots.sort_by_key(node_start);
    let mut out = String::with_capacity(src.len() + 64);
    let mut cursor = 0;
    let mut covered_end = 0;
    for node in &roots {
        let start = node_start(node);
        let end = node_end(node);
        if start < covered_end || end <= start {
            continue;
        }
        let indent = root_indent(src, start);
        out.push_str(&src[cursor..start]);
        let rendered = match node {
            Node::Element(element) => format_element(element, src, indent),
            Node::Fragment {
                children,
                offset,
                end_offset,
                ..
            } => {
                let close_start = end_offset.saturating_sub(3);
                format_container(&Container {
                    open: "<>".into(),
                    close: "</>".into(),
                    children,
                    open_end: offset.saturating_add(2),
                    close_start,
                    src,
                    indent,
                    tag: "",
                })
            }
            Node::Text { offset, .. } | Node::Expr { offset, .. } => src[*offset..end].to_string(),
        };
        out.push_str(&rendered);
        cursor = end;
        covered_end = end;
    }
    out.push_str(&src[cursor..]);
    Ok(out)
}

fn node_start(node: &Node) -> usize {
    match node {
        Node::Element(element) => element.offset,
        Node::Fragment { offset, .. } | Node::Text { offset, .. } | Node::Expr { offset, .. } => {
            *offset
        }
    }
}

fn node_end(node: &Node) -> usize {
    match node {
        Node::Element(element) => element.end_offset,
        Node::Fragment { end_offset, .. } => *end_offset,
        Node::Text { .. } | Node::Expr { .. } => usize::MAX,
    }
}

/// The indentation continuation lines use: the leading whitespace of the
/// root's line when the root starts the line, else that line's indent plus
/// two spaces (e.g. `return <div>`).
fn root_indent(src: &str, offset: usize) -> usize {
    let line_start = src[..offset].rfind('\n').map_or(0, |nl| nl + 1);
    let prefix = &src[line_start..offset];
    let leading = prefix
        .bytes()
        .take_while(|b| *b == b' ' || *b == b'\t')
        .count();
    if prefix.trim().is_empty() {
        leading
    } else {
        leading + 2
    }
}

fn format_element(element: &Element, src: &str, indent: usize) -> String {
    let attrs = raw_attrs(element, src);
    if element.self_closing || is_void_element(&element.name) {
        return format_open_tag(&element.name, &attrs, true, indent);
    }
    let open = format_open_tag(&element.name, &attrs, false, indent);
    let close = format!("</{}>", element.name);
    let close_start = element
        .end_offset
        .saturating_sub(element.name.len().saturating_add(3));
    format_container(&Container {
        open,
        close,
        children: &element.children,
        open_end: find_tag_end(src, element.offset),
        close_start,
        src,
        indent,
        tag: &element.name,
    })
}

struct Container<'a> {
    open: String,
    close: String,
    children: &'a [Node],
    /// Source offset just past the opening tag's `>`.
    open_end: usize,
    close_start: usize,
    src: &'a str,
    indent: usize,
    tag: &'a str,
}

fn format_container(container: &Container<'_>) -> String {
    let Container {
        open,
        close,
        children,
        open_end,
        close_start,
        src,
        indent,
        tag,
    } = container;
    let indent = *indent;
    let close_start = *close_start;
    let open_end = *open_end;
    if matches!(*tag, "script" | "style" | "textarea" | "pre") {
        let body = if open_end <= close_start {
            &src[open_end..close_start]
        } else {
            ""
        };
        return format!("{open}{body}{close}");
    }
    // Inline when every child is text/expression, the markup is single-line
    // and the whole element fits the width.
    if let Some(inner) = inline_children(children, src, close_start) {
        let inline = format!("{open}{inner}{close}");
        if !inline.contains('\n') && indent + inline.chars().count() <= WIDTH {
            return inline;
        }
    }
    if children.is_empty() {
        return format!("{open}{close}");
    }
    let child_indent = indent.saturating_add(2);
    let pad = " ".repeat(child_indent);
    let mut out = open.clone();
    let mut wrote_child = false;
    for (index, child) in children.iter().enumerate() {
        let _ = index;
        let rendered = match child {
            Node::Text { text, .. } => text.trim().to_string(),
            Node::Expr { .. } => format_expr(child, src),
            Node::Element(_) | Node::Fragment { .. } => format_node_at(child, src, child_indent),
        };
        if rendered.trim().is_empty() {
            continue;
        }
        wrote_child = true;
        out.push('\n');
        if rendered.contains('\n') && matches!(child, Node::Expr { .. }) {
            out.push_str(&rendered);
        } else {
            out.push_str(&pad);
            out.push_str(&rendered);
        }
    }
    if !wrote_child {
        return format!("{open}{close}");
    }
    out.push('\n');
    out.push_str(&" ".repeat(indent));
    out.push_str(close);
    out
}

fn format_node_at(node: &Node, src: &str, indent: usize) -> String {
    match node {
        Node::Element(element) => format_element(element, src, indent),
        Node::Fragment {
            children,
            offset,
            end_offset,
            ..
        } => {
            let close_start = end_offset.saturating_sub(3);
            format_container(&Container {
                open: "<>".into(),
                close: "</>".into(),
                children,
                open_end: offset.saturating_add(2),
                close_start,
                src,
                indent,
                tag: "",
            })
        }
        Node::Text { .. } | Node::Expr { .. } => String::new(),
    }
}

/// Inline rendering of a text/expression-only child list, or `None` when
/// an element/fragment child or multiline expression forces the break.
fn inline_children(children: &[Node], src: &str, close_start: usize) -> Option<String> {
    let mut out = String::new();
    let _ = close_start;
    for child in children {
        match child {
            Node::Text { text, .. } => out.push_str(text),
            Node::Expr { .. } => {
                let rendered = format_expr(child, src);
                if rendered.contains('\n') {
                    return None;
                }
                out.push_str(&rendered);
            }
            Node::Element(_) | Node::Fragment { .. } => return None,
        }
    }
    Some(out)
}

fn format_open_tag(name: &str, attrs: &[String], self_closing: bool, indent: usize) -> String {
    let lead = if attrs.is_empty() {
        format!("<{name}")
    } else {
        format!("<{name} {}", attrs.join(" "))
    };
    let one_line = if self_closing {
        format!("{lead} />")
    } else {
        format!("{lead}>")
    };
    if attrs.is_empty() || indent + one_line.chars().count() <= WIDTH {
        return one_line;
    }
    let attr_indent = " ".repeat(indent.saturating_add(2));
    let mut out = format!("<{name}");
    for attr in attrs {
        out.push('\n');
        out.push_str(&attr_indent);
        out.push_str(attr);
    }
    out.push('\n');
    out.push_str(&" ".repeat(indent));
    out.push_str(if self_closing { "/>" } else { ">" });
    out
}

fn format_expr(node: &Node, src: &str) -> String {
    if let Node::Expr { offset, .. } = node {
        let end = find_brace_end(src, *offset).unwrap_or(*offset);
        src[*offset..end.min(src.len())].to_string()
    } else {
        String::new()
    }
}

fn attr_offset(attr: &Attr) -> usize {
    match attr {
        Attr::Str { offset, .. }
        | Attr::Bool { offset, .. }
        | Attr::Expr { offset, .. }
        | Attr::Spread { offset, .. } => *offset,
    }
}

fn raw_attrs(element: &Element, src: &str) -> Vec<String> {
    let tag_end = find_tag_end(src, element.offset);
    let close_len = if element.self_closing { 2 } else { 1 };
    let attrs_end = tag_end.saturating_sub(close_len);
    let mut out = Vec::with_capacity(element.attrs.len());
    for (index, attr) in element.attrs.iter().enumerate() {
        let start = attr_offset(attr);
        let end = element
            .attrs
            .get(index + 1)
            .map_or(attrs_end, attr_offset)
            .min(attrs_end)
            .min(src.len());
        if start <= end {
            out.push(normalize_attr(&src[start..end]));
        }
    }
    out
}

/// Collapse whitespace outside quotes/braces to single spaces; quoted
/// values and `{ … }` expressions keep their bytes verbatim.
fn normalize_attr(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut quote: Option<char> = None;
    let mut braces = 0usize;
    let mut pending_space = false;
    let mut escaped = false;
    for ch in raw.trim().chars() {
        if let Some(q) = quote {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        if braces > 0 {
            out.push(ch);
            if ch == '"' || ch == '\'' {
                quote = Some(ch);
            } else if ch == '{' {
                braces += 1;
            } else if ch == '}' {
                braces -= 1;
            }
            continue;
        }
        match ch {
            '"' | '\'' => {
                if pending_space && !out.is_empty() {
                    out.push(' ');
                }
                pending_space = false;
                quote = Some(ch);
                out.push(ch);
            }
            '{' => {
                if pending_space && !out.is_empty() {
                    out.push(' ');
                }
                pending_space = false;
                braces = 1;
                out.push(ch);
            }
            c if c.is_whitespace() => pending_space = true,
            other => {
                if pending_space && !out.is_empty() {
                    out.push(' ');
                }
                pending_space = false;
                out.push(other);
            }
        }
    }
    out
}

/// Index just past the `>` that closes the opening tag at `start` (`<`).
fn find_tag_end(src: &str, start: usize) -> usize {
    let bytes = src.as_bytes();
    let mut i = start + 1;
    let mut quote: Option<u8> = None;
    let mut brace = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if brace > 0 {
            match b {
                b'"' | b'\'' => quote = Some(b),
                b'{' => brace += 1,
                b'}' => brace -= 1,
                _ => {}
            }
            i += 1;
            continue;
        }
        match b {
            b'"' | b'\'' => quote = Some(b),
            b'{' => brace = 1,
            b'>' => return i + 1,
            _ => {}
        }
        i += 1;
    }
    src.len()
}

/// Index just past the `}` matching the `{` at `open`.
fn find_brace_end(src: &str, open: usize) -> Option<usize> {
    let bytes = src.as_bytes();
    let mut i = open + 1;
    let mut depth = 1usize;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        match b {
            b'"' | b'\'' => quote = Some(b),
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i + 1);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}
