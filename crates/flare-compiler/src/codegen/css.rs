use crate::ir::*;

pub fn emit_scoped_css(component: &ComponentIR) -> Option<String> {
	if component.styles.is_empty() {
		return None;
	}
	let mut parts = Vec::new();
	for s in &component.styles {
		if s.global {
			parts.push(format!("/* global */\n{}\n", s.css));
		} else {
			let rewritten = rewrite_selectors(&s.css, &s.hash);
			parts.push(format!("/* scoped-{} */\n{}\n", s.hash, rewritten));
		}
	}
	Some(parts.join("\n"))
}

pub fn rewrite_selectors(css: &str, hash: &str) -> String {
	let scope_attr = format!("[data-flare-scope=\"{}\"]", hash);
	let mut out = String::with_capacity(css.len() + scope_attr.len() * 4);
	let mut i = 0;
	let bytes = css.as_bytes();
	let len = bytes.len();
	let mut paren_depth = 0u32;
	let mut brace_depth = 0u32;
	let mut no_scope_depth: Option<u32> = None;

	while i < len {
		match bytes[i] {
			b'"' | b'\'' => {
				let quote = bytes[i];
				out.push(quote as char);
				i += 1;
				while i < len && bytes[i] != quote {
					if bytes[i] == b'\\' && i + 1 < len {
						out.push(bytes[i] as char);
						i += 1;
						out.push(bytes[i] as char);
						i += 1;
						continue;
					}
					out.push(bytes[i] as char);
					i += 1;
				}
				if i < len {
					out.push(bytes[i] as char);
					i += 1;
				}
			}
			b'(' => {
				paren_depth += 1;
				out.push('(');
				i += 1;
			}
			b')' => {
				paren_depth = paren_depth.saturating_sub(1);
				out.push(')');
				i += 1;
			}
			b',' if paren_depth == 0 => {
				let end = out.trim_end().len();
				out.truncate(end);
				out.push_str(&scope_attr);
				out.push(',');
				i += 1;
			}
			b'{' if paren_depth == 0 => {
				let before = out.trim_end();
				let selector = before
					.rfind('{')
					.map(|p| before[p + 1..].trim())
					.unwrap_or_else(|| before.trim());
				let is_at_rule = selector.starts_with('@');
				let is_keyframes_start = selector.starts_with("@keyframes") || selector.starts_with("@-webkit-keyframes");
				if is_keyframes_start {
					no_scope_depth = Some(brace_depth);
				}
				if !is_at_rule && no_scope_depth.is_none() {
					let end = before.len();
					out.truncate(end);
					out.push_str(&scope_attr);
				}
				brace_depth += 1;
				out.push('{');
				i += 1;
			}
			b'}' if paren_depth == 0 => {
				brace_depth = brace_depth.saturating_sub(1);
				if no_scope_depth.is_some_and(|d| brace_depth <= d) {
					no_scope_depth = None;
				}
				out.push('}');
				i += 1;
			}
			b'/' if i + 1 < len && bytes[i + 1] == b'*' => {
				i += 2;
				while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
					i += 1;
				}
				i += 2;
			}
			_ => {
				out.push(bytes[i] as char);
				i += 1;
			}
		}
	}

	let trimmed = css.trim();
	if !trimmed.is_empty() && !trimmed.contains('{') {
		out.push_str(&scope_attr);
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn append_scope_to_class() {
		let r = rewrite_selectors(".foo { color: red; }", "abc");
		assert_eq!(r, ".foo[data-flare-scope=\"abc\"]{ color: red; }");
	}

	#[test]
	fn append_scope_to_element() {
		let r = rewrite_selectors("button { x: 1; }", "h1");
		assert_eq!(r, "button[data-flare-scope=\"h1\"]{ x: 1; }");
	}

	#[test]
	fn append_scope_to_list() {
		let r = rewrite_selectors(".a,.b { }", "x");
		assert_eq!(r, ".a[data-flare-scope=\"x\"],.b[data-flare-scope=\"x\"]{ }");
	}

	#[test]
	fn handle_pseudo_classes_with_parens() {
		let r = rewrite_selectors(":is(.a, .b):hover { x: 1; }", "x");
		assert_eq!(r, ":is(.a, .b):hover[data-flare-scope=\"x\"]{ x: 1; }");
	}

	#[test]
	fn handle_not_with_parens() {
		let r = rewrite_selectors("div:not(.a, .b) { }", "x");
		assert_eq!(r, "div:not(.a, .b)[data-flare-scope=\"x\"]{ }");
	}

	#[test]
	fn handle_quoted_content_styles() {
		let r = rewrite_selectors(".foo::before { content: \",\"; }", "x");
		assert_eq!(r, ".foo::before[data-flare-scope=\"x\"]{ content: \",\"; }");
	}

	#[test]
	fn handle_has_pseudo_class() {
		let r = rewrite_selectors("div:has(> .active) { }", "x");
		assert_eq!(r, "div:has(> .active)[data-flare-scope=\"x\"]{ }");
	}

	#[test]
	fn handle_child_combinator() {
		let r = rewrite_selectors("nav > ul > li { }", "h1");
		assert_eq!(r, "nav > ul > li[data-flare-scope=\"h1\"]{ }");
	}

	#[test]
	fn multiple_rulesets() {
		let r = rewrite_selectors(".a { color: red; } .b { color: blue; }", "x");
		assert_eq!(
			r,
			".a[data-flare-scope=\"x\"]{ color: red; } .b[data-flare-scope=\"x\"]{ color: blue; }"
		);
	}

	#[test]
	fn at_rule_media_is_not_scoped() {
		let r = rewrite_selectors("@media (min-width: 768px) { .foo { color: red; } }", "x");
		assert_eq!(r, "@media (min-width: 768px) { .foo[data-flare-scope=\"x\"]{ color: red; } }");
	}

	#[test]
	fn at_rule_supports_is_not_scoped() {
		let r = rewrite_selectors("@supports (display: grid) { .bar { } }", "x");
		assert_eq!(r, "@supports (display: grid) { .bar[data-flare-scope=\"x\"]{ } }");
	}

	#[test]
	fn at_rule_with_multiple_nested_rules() {
		let r = rewrite_selectors("@media screen { .a { } .b { } }", "x");
		assert_eq!(
			r,
			"@media screen { .a[data-flare-scope=\"x\"]{ } .b[data-flare-scope=\"x\"]{ } }"
		);
	}

	#[test]
	fn at_rule_keyframes_is_not_scoped() {
		let r = rewrite_selectors("@keyframes slide { from { left: 0%; } to { left: 100%; } }", "x");
		assert_eq!(r, "@keyframes slide { from { left: 0%; } to { left: 100%; } }");
	}

	#[test]
	fn percentage_keyframe_is_not_scoped() {
		let r = rewrite_selectors(
			"@keyframes move { 0% { top: 0; } 50% { top: 50px; } 100% { top: 100px; } }",
			"x",
		);
		assert_eq!(
			r,
			"@keyframes move { 0% { top: 0; } 50% { top: 50px; } 100% { top: 100px; } }"
		);
	}
}
