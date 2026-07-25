use super::buffer::CodeBuffer;
use super::component::emit_component;
use super::{blocks, scanner};
use crate::codegen::BuildTarget;
use crate::ir::*;

pub fn build_static_html(node: &IRNode, scoped_hash: Option<&str>) -> String {
	match node {
		IRNode::Text(t) => t.value.replace('`', "\\`").replace("${", "\\${"),
		IRNode::Element(el) if el.is_static => {
			let mut html = format!("<{}", el.tag);
			for a in &el.attrs {
				let name = a.name.as_str();
				if let Some(class_name) = name.strip_prefix("class:") {
					if let AttrValue::Static(val) = &a.value
						&& val == "true"
					{
						html.push_str(&format!(" class=\"{}\"", class_name));
					}
				} else if let AttrValue::Static(val) = &a.value {
					html.push_str(&format!(" {}=\"{}\"", name, val));
				}
			}
			if let Some(hash) = scoped_hash {
				html.push_str(&format!(" data-flare-scope=\"{}\"", hash));
			}
			let inner: String = el.children.iter().map(|c| build_static_html(c, scoped_hash)).collect();
			html.push('>');
			html.push_str(&inner);
			html.push_str(&format!("</{}>", el.tag));
			html
		}
		_ => String::new(),
	}
}

pub fn emit_hoisted_nodes(
	scanned: &[scanner::HoistedNode],
	buf: &mut CodeBuffer,
	target: BuildTarget,
	scoped_hash: Option<&str>,
	resumable: bool,
) {
	for hn in scanned {
		if target == BuildTarget::Server {
			let attrs_json = format_attrs_json(&hn.attrs, scoped_hash, resumable);
			if hn.children.is_empty() {
				buf.line(format!("const __tmpl_{} = h('{}', {});", hn.id, hn.tag, attrs_json));
			} else {
				let inner: String = hn.children.iter().map(|c| build_static_html(c, scoped_hash)).collect();
				buf.line(format!(
					"const __tmpl_{} = h('{}', {}, [{}]);",
					hn.id, hn.tag, attrs_json, inner
				));
			}
		} else {
			let node = IRNode::Element(ElementNode {
				id: hn.id,
				tag: hn.tag.clone(),
				attrs: hn.attrs.clone(),
				spreads: vec![],
				key: None,
				children: hn.children.clone(),
				is_static: true,
				span: Span { start: 0, end: 0 },
			});
			let html = build_static_html(&node, scoped_hash);
			buf.line(format!("const __tmpl_{} = template(`{}`);", hn.id, html));
		}
	}
}

pub fn emit_nodes(
	nodes: &[IRNode],
	buf: &mut CodeBuffer,
	target: BuildTarget,
	scoped_hash: Option<&str>,
	parent_var: Option<&str>,
	resumable: bool,
) {
	for node in nodes {
		match node {
			IRNode::Text(text) => {
				buf.line_with_span(format!("{:?},", text.value), Some(text.span));
			}
			IRNode::ReactiveText(rt) => {
				buf.line_with_span(format!("() => ({}),", rt.expression), Some(rt.span));
			}
			IRNode::UnsafeHtml(uh) => {
				buf.line("/* SAFETY: innerHTML bypasses HTML escaping */");
				if target == BuildTarget::Client {
					buf.line_with_span(format!("(() => {{ const _e = document.createElement('span'); _e.style.display = 'contents'; $effect(() => {{ if (typeof window !== 'undefined' && window.__flare_dev) console.warn('[flare] {{@html}} used - ensure content is sanitized'); _e.innerHTML = ({}); }}); return _e; }})(),", uh.expression), Some(uh.span));
				} else {
					buf.line_with_span(format!("{{ __flare_html: {}, raw: true }},", uh.expression), Some(uh.span));
				}
			}
			IRNode::Element(el) => {
				if target == BuildTarget::Server {
					if el.is_static {
						buf.line_with_span(format!("__tmpl_{},", el.id), Some(el.span));
					} else if el.children.is_empty() {
						buf.line_with_span(
							format!("h('{}', {}),", el.tag, format_attrs_json(&el.attrs, scoped_hash, resumable)),
							Some(el.span),
						);
					} else {
						buf.line_with_span(
							format!("h('{}', {}, [", el.tag, format_attrs_json(&el.attrs, scoped_hash, resumable)),
							Some(el.span),
						);
						buf.indent();
						emit_nodes(&el.children, buf, target, scoped_hash, None, resumable);
						buf.dedent();
						buf.line("]),");
					}
				} else if el.is_static {
					buf.line_with_span(format!("__tmpl_{}(),", el.id), Some(el.span));
				} else {
					if let Some(p) = parent_var {
						buf.line_with_span(format!("{}.appendChild((() => {{", p), Some(el.span));
					} else {
						buf.line_with_span("(() => {", Some(el.span));
					}
					buf.indent();
					buf.line(format!("const _el = document.createElement('{}');", el.tag));

					let dynamic_classes: Vec<(&str, &str)> = el
						.attrs
						.iter()
						.filter_map(|a| {
							let name = a.name.as_str();
							if let Some(class_name) = name.strip_prefix("class:")
								&& let AttrValue::Dynamic { expression, .. } = &a.value
							{
								return Some((class_name, expression.as_str()));
							}
							None
						})
						.collect();

					for a in &el.attrs {
						let name = a.name.as_str();
						if name == "key" {
							continue;
						}
						if matches!(a.value, AttrValue::Spread(_)) {
							if let AttrValue::Spread(ref expr) = a.value {
								buf.line(format!("$effect(() => spread(_el, ({})));", expr));
							}
						} else if let Some(class_name) = name.strip_prefix("class:") {
							match &a.value {
								AttrValue::Static(val) if val == "true" => {
									buf.line(format!("_el.classList.add({:?});", class_name));
								}
								AttrValue::Dynamic { expression, .. } if dynamic_classes.len() <= 1 => {
									buf.line(format!(
										"$effect(() => _el.classList.toggle({:?}, !!({})));",
										class_name, expression
									));
								}
								_ => {}
							}
						} else {
							let is_idl = matches!(name, "value" | "checked" | "indeterminate" | "selected" | "innerHTML");
							match &a.value {
								AttrValue::Static(val) => {
									if is_idl {
										buf.line(format!("_el.{} = {:?};", name, val));
									} else {
										buf.line(format!("_el.setAttribute({:?}, {:?});", name, val));
									}
								}
								AttrValue::Dynamic { expression, .. } => {
									if is_idl {
										buf.line(format!("$effect(() => _el.{} = ({}));", name, expression));
									} else {
										buf.line(format!(
											"$effect(() => {{ const _v = {}; if (_v != null) _el.setAttribute({:?}, _v); else _el.removeAttribute({:?}); }});",
											expression, name, name
										));
									}
								}
								AttrValue::Event { event, handler, .. } => {
									if resumable {
										let hid = format!("h_{}_{}", event, el.id);
										buf.line(format!("registerHandler({:?}, {});", hid, handler));
									} else {
										buf.line(format!("_el.addEventListener({:?}, {});", event, handler));
									}
								}
								_ => {}
							}
						}
					}

					if dynamic_classes.len() > 1 {
						buf.line("$effect(() => {");
						buf.indent();
						for (class_name, expr) in &dynamic_classes {
							buf.line(format!("_el.classList.toggle({:?}, !!({}));", class_name, expr));
						}
						buf.dedent();
						buf.line("});");
					}

					if let Some(hash) = scoped_hash {
						buf.line(format!("_el.setAttribute('data-flare-scope', {:?});", hash));
					}

					for child in &el.children {
						match child {
							IRNode::Text(text) => {
								buf.line(format!("_el.appendChild(document.createTextNode({:?}));", text.value));
							}
							IRNode::ReactiveText(rt) => {
								buf.line(format!("insert(_el, () => ({}));", rt.expression));
							}
							_ => {
								emit_nodes(std::slice::from_ref(child), buf, target, scoped_hash, Some("_el"), resumable);
							}
						}
					}

					buf.line("return _el;");
					buf.dedent();
					if parent_var.is_some() {
						buf.line("})());");
					} else {
						buf.line("})(),");
					}
				}
			}
			IRNode::Component(comp) => emit_component(comp, buf, target, scoped_hash, resumable),
			IRNode::Fragment(frag) => emit_nodes(&frag.children, buf, target, scoped_hash, parent_var, resumable),
			IRNode::BlockIf(b) => blocks::emit_block_if(b, buf, target, scoped_hash, parent_var, resumable),
			IRNode::BlockEach(e) => blocks::emit_block_each(e, buf, target, scoped_hash, parent_var, resumable),
			IRNode::BlockAwait(a) => blocks::emit_block_await(a, buf, target, scoped_hash, parent_var, resumable),
			IRNode::BlockWhile(w) => blocks::emit_block_while(w, buf, target, scoped_hash, parent_var, resumable),
			IRNode::BlockSwitch(s) => blocks::emit_block_switch(s, buf, target, scoped_hash, parent_var, resumable),
			IRNode::Slot(slot) => {
				if let Some(name) = &slot.name {
					if !slot.fallback.is_empty() {
						buf.line(format!(
							"(props[{:?}] && props[{:?}].length ? props[{:?}] : [",
							name, name, name
						));
						buf.indent();
						emit_nodes(&slot.fallback, buf, target, scoped_hash, None, resumable);
						buf.dedent();
						buf.line("]),");
					} else {
						buf.line(format!(
							"(props[{:?}] && props[{:?}].length ? props[{:?}] : []),",
							name, name, name
						));
					}
				} else if !slot.fallback.is_empty() {
					buf.line("(props.children && props.children.length ? props.children : [");
					buf.indent();
					emit_nodes(&slot.fallback, buf, target, scoped_hash, None, resumable);
					buf.dedent();
					buf.line("]),");
				} else {
					buf.line("(props.children && props.children.length ? props.children : []),");
				}
			}
		}
	}
}

pub fn format_attrs_json(attrs: &[Attribute], scoped_hash: Option<&str>, resumable: bool) -> String {
	let mut class_parts: Vec<String> = Vec::new();
	let mut parts: Vec<String> = Vec::new();
	let mut spreads: Vec<String> = Vec::new();
	let mut listener_counter: u32 = 0;

	for a in attrs {
		let name = a.name.as_str();
		if matches!(a.value, AttrValue::Spread(_)) {
			if let AttrValue::Spread(expr) = &a.value {
				spreads.push(expr.clone());
			}
		} else if name == "key" {
			continue;
		} else if let Some(class_name) = name.strip_prefix("class:") {
			let part = match &a.value {
				AttrValue::Static(val) if val == "true" => format!("{:?}", class_name),
				AttrValue::Dynamic { expression, .. } => {
					format!("({}) ? {:?} : \"\"", expression, class_name)
				}
				_ => format!("{:?}", class_name),
			};
			class_parts.push(part);
		} else if resumable && matches!(&a.value, AttrValue::Event { .. }) {
			if let AttrValue::Event { event, .. } = &a.value {
				let hid = format!("h_{}", listener_counter);
				listener_counter += 1;
				parts.push(format!("'data-flare-handler-id': {:?}", hid));
				parts.push(format!("'data-flare-event': {:?}", event));
			}
		} else {
			let entry = match &a.value {
				AttrValue::Static(val) => format!("{}: {:?}", name, val),
				AttrValue::Dynamic { expression, .. } => format!("{}: () => ({})", name, expression),
				AttrValue::Event { event, handler, .. } => {
					format!("on{}: {}", crate::util::capitalize(event), handler)
				}
				_ => String::new(),
			};
			if !entry.is_empty() {
				parts.push(entry);
			}
		}
	}

	if !class_parts.is_empty() {
		let inner = if class_parts.len() == 1 {
			class_parts.remove(0)
		} else {
			format!("[{}].filter(Boolean).join(\" \")", class_parts.join(", "))
		};
		parts.push(format!("class: () => ({})", inner));
	}

	if let Some(hash) = scoped_hash {
		parts.push(format!("'data-flare-scope': {:?}", hash));
	}

	let all_parts: Vec<String> = spreads.into_iter().map(|e| format!("...{}", e)).chain(parts).collect();
	if all_parts.is_empty() {
		"{}".to_string()
	} else {
		format!("{{ {} }}", all_parts.join(", "))
	}
}

pub fn scan_feature_flags(nodes: &[IRNode]) -> (bool, bool, bool, bool, bool) {
	let mut has_if = false;
	let mut has_each = false;
	let mut has_await = false;
	let mut has_island = false;
	let mut has_spread = false;
	walk::walk_nodes(nodes, &mut |n| {
		if matches!(n, IRNode::BlockIf(_)) {
			has_if = true;
		}
		if matches!(n, IRNode::BlockEach(_)) {
			has_each = true;
		}
		if matches!(n, IRNode::BlockAwait(_)) {
			has_await = true;
		}
		if matches!(n, IRNode::BlockWhile(_)) {
			has_if = true;
		}
		if matches!(n, IRNode::BlockSwitch(_)) {
			has_if = true;
		}
		if let IRNode::Component(c) = n
			&& c.client_directive.is_some()
		{
			has_island = true;
		}
		if let IRNode::Element(el) = n {
			for a in &el.attrs {
				if matches!(a.value, AttrValue::Spread(_)) {
					has_spread = true;
				}
			}
		}
	});
	(has_if, has_each, has_await, has_island, has_spread)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn scope_attr_in_js_object() {
		let r = format_attrs_json(&[], Some("abc"), false);
		assert!(r.contains("'data-flare-scope'"));
		assert!(r.contains("abc"));
	}

	#[test]
	fn scope_attr_alongside_existing() {
		let attrs = [Attribute {
			name: "class".into(),
			value: AttrValue::Static("foo".into()),
		}];
		let r = format_attrs_json(&attrs, Some("abc"), false);
		assert!(r.contains("class: \"foo\""));
		assert!(r.contains("'data-flare-scope'"));
	}

	#[test]
	fn multiple_class_directives() {
		let attrs = [
			Attribute {
				name: "class:active".into(),
				value: AttrValue::Dynamic {
					expression: "isActive".into(),
				},
			},
			Attribute {
				name: "class:bold".into(),
				value: AttrValue::Static("true".into()),
			},
		];
		let r = format_attrs_json(&attrs, None, false);
		assert!(r.contains("class: () => ([(isActive) ? \"active\" : \"\", \"bold\"].filter(Boolean).join(\" \"))"));
	}
}
