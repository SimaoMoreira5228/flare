use super::buffer::CodeBuffer;
use super::component::emit_component;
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

pub fn emit_hoisted_nodes(nodes: &[IRNode], buf: &mut CodeBuffer, target: BuildTarget, scoped_hash: Option<&str>) {
	let mut all_nodes = Vec::new();
	walk::flatten_nodes(nodes, &mut all_nodes);
	for node in &all_nodes {
		if let IRNode::Element(el) = node
			&& el.is_static
		{
			if target == BuildTarget::Server {
				let attrs_json = format_attrs_json(&el.attrs, scoped_hash);
				if el.children.is_empty() {
					buf.line(format!("const __tmpl_{} = h('{}', {});", el.id, el.tag, attrs_json));
				} else {
					let inner: String = el.children.iter().map(|c| build_static_html(c, scoped_hash)).collect();
					buf.line(format!(
						"const __tmpl_{} = h('{}', {}, [{}]);",
						el.id, el.tag, attrs_json, inner
					));
				}
			} else {
				let html = build_static_html(node, scoped_hash);
				buf.line(format!("const __tmpl_{} = template(`{}`);", el.id, html));
			}
		}
	}
}

pub fn emit_nodes(
	nodes: &[IRNode],
	buf: &mut CodeBuffer,
	target: BuildTarget,
	scoped_hash: Option<&str>,
	parent_var: Option<&str>,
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
				if target == BuildTarget::Server {
					buf.line_with_span(format!("{{ __flare_html: {}, raw: true }},", uh.expression), Some(uh.span));
				} else {
					buf.line_with_span(format!("(() => {{ const _e = document.createElement('span'); _e.style.display = 'contents'; $effect(() => {{ _e.innerHTML = ({}); }}); return _e; }})(),", uh.expression), Some(uh.span));
				}
			}
			IRNode::Element(el) => {
				if target == BuildTarget::Server {
					if el.is_static {
						buf.line_with_span(format!("__tmpl_{},", el.id), Some(el.span));
					} else if el.children.is_empty() {
						buf.line_with_span(
							format!("h('{}', {}),", el.tag, format_attrs_json(&el.attrs, scoped_hash)),
							Some(el.span),
						);
					} else {
						buf.line_with_span(
							format!("h('{}', {}, [", el.tag, format_attrs_json(&el.attrs, scoped_hash)),
							Some(el.span),
						);
						buf.indent();
						emit_nodes(&el.children, buf, target, scoped_hash, None);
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

					for a in &el.attrs {
						let name = a.name.as_str();
						if let Some(class_name) = name.strip_prefix("class:") {
							match &a.value {
								AttrValue::Static(val) if val == "true" => {
									buf.line(format!("_el.classList.add({:?});", class_name));
								}
								AttrValue::Dynamic { expression, .. } => {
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
									buf.line(format!("_el.addEventListener({:?}, {});", event, handler));
								}
							}
						}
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
								emit_nodes(std::slice::from_ref(child), buf, target, scoped_hash, Some("_el"));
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
			IRNode::Component(comp) => emit_component(comp, buf, target, scoped_hash),
			IRNode::Fragment(frag) => emit_nodes(&frag.children, buf, target, scoped_hash, parent_var),
			IRNode::BlockIf(b) => {
				if let Some(p) = parent_var
					&& target != BuildTarget::Server
				{
					let anchor = format!("__anchor_{}", b.id);
					buf.line(format!("const {} = document.createComment('if');", anchor));
					buf.line(format!("{}.appendChild({});", p, anchor));
					buf.line_with_span(format!("$if({}, () => ({}), () => [", p, b.condition), Some(b.span));
					buf.indent();
					emit_nodes(&b.consequent, buf, target, scoped_hash, None);
					buf.dedent();
					buf.line("], () => [");
					buf.indent();
					emit_nodes(&b.alternate, buf, target, scoped_hash, None);
					buf.dedent();
					buf.line(format!("], {});", anchor));
				} else if target == BuildTarget::Server {
					buf.line_with_span(format!("$if(() => ({}), () => [", b.condition), Some(b.span));
					buf.indent();
					emit_nodes(&b.consequent, buf, target, scoped_hash, None);
					if !b.alternate.is_empty() {
						buf.dedent();
						buf.line("], () => [");
						buf.indent();
						emit_nodes(&b.alternate, buf, target, scoped_hash, None);
					}
					buf.dedent();
					buf.line("]),");
				} else {
					buf.line_with_span("(() => {", Some(b.span));
					buf.indent();
					buf.line("const _fragment = document.createDocumentFragment();");
					buf.line("const _anchor = document.createComment('if');");
					buf.line("_fragment.appendChild(_anchor);");
					buf.line(format!("$if(_fragment, () => ({}), () => [", b.condition));
					buf.indent();
					emit_nodes(&b.consequent, buf, target, scoped_hash, None);
					buf.dedent();
					buf.line("], () => [");
					buf.indent();
					emit_nodes(&b.alternate, buf, target, scoped_hash, None);
					buf.dedent();
					buf.line("], _anchor);");
					buf.line("return _fragment;");
					buf.dedent();
					buf.line("})(),");
				}
			}
			IRNode::BlockEach(e) => {
				let params = match &e.index_name {
					Some(idx) => format!("{}, {}", e.item_name, idx),
					None => e.item_name.clone(),
				};
				if let Some(p) = parent_var
					&& target != BuildTarget::Server
				{
					let anchor = format!("__anchor_{}", e.id);
					buf.line(format!("const {} = document.createComment('each');", anchor));
					buf.line(format!("{}.appendChild({});", p, anchor));
					if let Some(key) = &e.key_name {
						buf.line_with_span(
							format!(
								"$each({}, () => ({}), ({}) => ({}), ({}) => [",
								p, e.iterable, params, key, params
							),
							Some(e.span),
						);
					} else {
						buf.line_with_span(
							format!("$each({}, () => ({}), null, ({}) => [", p, e.iterable, params),
							Some(e.span),
						);
					}
					buf.indent();
					emit_nodes(&e.body, buf, target, scoped_hash, None);
					buf.dedent();
					buf.line(format!("], {});", anchor));
				} else if target == BuildTarget::Server {
					if let Some(key) = &e.key_name {
						buf.line_with_span(
							format!("$each(() => ({}), ({}) => ({}), ({}) => [", e.iterable, params, key, params),
							Some(e.span),
						);
					} else {
						buf.line_with_span(format!("$each(() => ({}), null, ({}) => [", e.iterable, params), Some(e.span));
					}
					buf.indent();
					emit_nodes(&e.body, buf, target, scoped_hash, None);
					buf.dedent();
					buf.line("]),");
				} else {
					buf.line_with_span("(() => {", Some(e.span));
					buf.indent();
					buf.line("const _fragment = document.createDocumentFragment();");
					buf.line("const _anchor = document.createComment('each');");
					buf.line("_fragment.appendChild(_anchor);");
					if let Some(key) = &e.key_name {
						buf.line(format!(
							"$each(_fragment, () => ({}), ({}) => ({}), ({}) => [",
							e.iterable, params, key, params
						));
					} else {
						buf.line(format!("$each(_fragment, () => ({}), null, ({}) => [", e.iterable, params));
					}
					buf.indent();
					emit_nodes(&e.body, buf, target, scoped_hash, None);
					buf.dedent();
					buf.line("], _anchor);");
					buf.line("return _fragment;");
					buf.dedent();
					buf.line("})(),");
				}
			}
			IRNode::BlockAwait(a) => {
				let then_name = a.then_name.as_deref().unwrap_or("value").to_string();
				let catch_name = a.catch_name.as_deref().unwrap_or("error").to_string();
				if let Some(p) = parent_var
					&& target != BuildTarget::Server
				{
					let anchor = format!("__anchor_{}", a.id);
					buf.line(format!("const {} = document.createComment('await');", anchor));
					buf.line(format!("{}.appendChild({});", p, anchor));
					buf.line_with_span(format!("$await({}, () => ({}), () => [", p, a.expression), Some(a.span));
					buf.indent();
					emit_nodes(&a.pending, buf, target, scoped_hash, None);
					buf.dedent();
					if !a.then_body.is_empty() {
						buf.line(format!("], ({}) => [", then_name));
						buf.indent();
						emit_nodes(&a.then_body, buf, target, scoped_hash, None);
						buf.dedent();
					}
					if !a.catch_body.is_empty() {
						buf.line(format!("], ({}) => [", catch_name));
						buf.indent();
						emit_nodes(&a.catch_body, buf, target, scoped_hash, None);
						buf.dedent();
					}
					buf.line(format!("], {});", anchor));
				} else if target == BuildTarget::Server {
					buf.line_with_span(format!("$await(() => ({}), () => [", a.expression), Some(a.span));
					buf.indent();
					emit_nodes(&a.pending, buf, target, scoped_hash, None);
					buf.dedent();
					if !a.then_body.is_empty() {
						buf.line(format!("], ({}) => [", then_name));
						buf.indent();
						emit_nodes(&a.then_body, buf, target, scoped_hash, None);
						buf.dedent();
					}
					if !a.catch_body.is_empty() {
						buf.line(format!("], ({}) => [", catch_name));
						buf.indent();
						emit_nodes(&a.catch_body, buf, target, scoped_hash, None);
						buf.dedent();
					}
					buf.line("]),");
				} else {
					buf.line_with_span("(() => {", Some(a.span));
					buf.indent();
					buf.line("const _fragment = document.createDocumentFragment();");
					buf.line("const _anchor = document.createComment('await');");
					buf.line("_fragment.appendChild(_anchor);");
					buf.line(format!("$await(_fragment, () => ({}), () => [", a.expression));
					buf.indent();
					emit_nodes(&a.pending, buf, target, scoped_hash, None);
					buf.dedent();
					if !a.then_body.is_empty() {
						buf.line(format!("], ({}) => [", then_name));
						buf.indent();
						emit_nodes(&a.then_body, buf, target, scoped_hash, None);
						buf.dedent();
					}
					if !a.catch_body.is_empty() {
						buf.line(format!("], ({}) => [", catch_name));
						buf.indent();
						emit_nodes(&a.catch_body, buf, target, scoped_hash, None);
						buf.dedent();
					}
					buf.line("], _anchor);");
					buf.line("return _fragment;");
					buf.dedent();
					buf.line("})(),");
				}
			}
			IRNode::BlockWhile(w) => {
				if let Some(p) = parent_var
					&& target != BuildTarget::Server
				{
					let anchor = format!("__anchor_{}", w.id);
					buf.line(format!("const {} = document.createComment('while');", anchor));
					buf.line(format!("{}.appendChild({});", p, anchor));
					buf.line_with_span(format!("$if({}, () => ({}), () => [", p, w.condition), Some(w.span));
					buf.indent();
					emit_nodes(&w.body, buf, target, scoped_hash, None);
					buf.dedent();
					buf.line(format!("], () => [], {});", anchor));
				} else if target == BuildTarget::Server {
					buf.line_with_span(format!("$if(() => ({}), () => [", w.condition), Some(w.span));
					buf.indent();
					emit_nodes(&w.body, buf, target, scoped_hash, None);
					buf.dedent();
					buf.line("], () => []),");
				} else {
					buf.line_with_span("(() => {", Some(w.span));
					buf.indent();
					buf.line("const _fragment = document.createDocumentFragment();");
					buf.line("const _anchor = document.createComment('while');");
					buf.line("_fragment.appendChild(_anchor);");
					buf.line(format!("$if(_fragment, () => ({}), () => [", w.condition));
					buf.indent();
					emit_nodes(&w.body, buf, target, scoped_hash, None);
					buf.dedent();
					buf.line("], () => [], _anchor);");
					buf.line("return _fragment;");
					buf.dedent();
					buf.line("})(),");
				}
			}
			IRNode::BlockSwitch(s) => {
				let expr_var = format!("__switch_{}", s.id);
				if let Some(p) = parent_var
					&& target != BuildTarget::Server
				{
					let anchor = format!("__anchor_{}", s.id);
					buf.line(format!("const {} = document.createComment('switch');", anchor));
					buf.line(format!("{}.appendChild({});", p, anchor));
					buf.line(format!("const {} = ({});", expr_var, s.expression));

					for (i, case) in s.cases.iter().enumerate() {
						let condition = match &case.value {
							Some(v) => format!("{} === {}", expr_var, v),
							None => {
								if i == 0 {
									continue;
								}
								"true".to_string()
							}
						};
						if i == 0 {
							buf.line(format!("$if({}, () => ({}), () => [", p, condition));
						} else {
							buf.line(format!("], () => ({}), () => [", condition));
						}
						buf.indent();
						emit_nodes(&case.body, buf, target, scoped_hash, None);
						buf.dedent();
					}
					buf.line(format!("], () => [], {});", anchor));
				} else if target == BuildTarget::Server {
					buf.line(format!("const {} = ({});", expr_var, s.expression));
					for (i, case) in s.cases.iter().enumerate() {
						let condition = match &case.value {
							Some(v) => format!("{} === {}", expr_var, v),
							None => "true".to_string(),
						};
						if i == 0 {
							buf.line(format!("$if(() => ({}), () => [", condition));
						} else {
							buf.line(format!("], () => ({}), () => [", condition));
						}
						buf.indent();
						emit_nodes(&case.body, buf, target, scoped_hash, None);
						buf.dedent();
					}
					buf.line("], () => []),");
				} else {
					buf.line_with_span("(() => {", Some(s.span));
					buf.indent();
					buf.line("const _fragment = document.createDocumentFragment();");
					buf.line("const _anchor = document.createComment('switch');");
					buf.line("_fragment.appendChild(_anchor);");
					buf.line(format!("const {} = ({});", expr_var, s.expression));

					for (i, case) in s.cases.iter().enumerate() {
						let condition = match &case.value {
							Some(v) => format!("{} === {}", expr_var, v),
							None => "true".to_string(),
						};
						if i == 0 {
							buf.line(format!("$if(_fragment, () => ({}), () => [", condition));
						} else {
							buf.line(format!("], () => ({}), () => [", condition));
						}
						buf.indent();
						emit_nodes(&case.body, buf, target, scoped_hash, None);
						buf.dedent();
					}
					buf.line("], () => [], _anchor);");
					buf.line("return _fragment;");
					buf.dedent();
					buf.line("})(),");
				}
			}
			IRNode::Slot(slot) => {
				if let Some(name) = &slot.name {
					if !slot.fallback.is_empty() {
						buf.line(format!(
							"(props[{:?}] && props[{:?}].length ? props[{:?}] : [",
							name, name, name
						));
						buf.indent();
						emit_nodes(&slot.fallback, buf, target, scoped_hash, None);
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
					emit_nodes(&slot.fallback, buf, target, scoped_hash, None);
					buf.dedent();
					buf.line("]),");
				} else {
					buf.line("(props.children && props.children.length ? props.children : []),");
				}
			}
		}
	}
}

pub fn format_attrs_json(attrs: &[Attribute], scoped_hash: Option<&str>) -> String {
	let mut class_parts: Vec<String> = Vec::new();
	let mut parts: Vec<String> = Vec::new();

	for a in attrs {
		let name = a.name.as_str();
		if let Some(class_name) = name.strip_prefix("class:") {
			let part = match &a.value {
				AttrValue::Static(val) if val == "true" => format!("{:?}", class_name),
				AttrValue::Dynamic { expression, .. } => {
					format!("({}) ? {:?} : \"\"", expression, class_name)
				}
				_ => format!("{:?}", class_name),
			};
			class_parts.push(part);
		} else {
			let entry = match &a.value {
				AttrValue::Static(val) => format!("{}: {:?}", name, val),
				AttrValue::Dynamic { expression, .. } => format!("{}: () => ({})", name, expression),
				AttrValue::Event { event, handler, .. } => {
					format!("on{}: {}", crate::util::capitalize(event), handler)
				}
			};
			parts.push(entry);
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

	if parts.is_empty() {
		"{}".to_string()
	} else {
		format!("{{ {} }}", parts.join(", "))
	}
}

pub fn scan_feature_flags(nodes: &[IRNode]) -> (bool, bool, bool, bool) {
	let mut has_if = false;
	let mut has_each = false;
	let mut has_await = false;
	let mut has_island = false;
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
	});
	(has_if, has_each, has_await, has_island)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn scope_attr_in_js_object() {
		let r = format_attrs_json(&[], Some("abc"));
		assert!(r.contains("'data-flare-scope'"));
		assert!(r.contains("abc"));
	}

	#[test]
	fn scope_attr_alongside_existing() {
		let attrs = [Attribute {
			name: "class".into(),
			value: AttrValue::Static("foo".into()),
		}];
		let r = format_attrs_json(&attrs, Some("abc"));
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
		let r = format_attrs_json(&attrs, None);
		assert!(r.contains("class: () => ([(isActive) ? \"active\" : \"\", \"bold\"].filter(Boolean).join(\" \"))"));
	}
}
