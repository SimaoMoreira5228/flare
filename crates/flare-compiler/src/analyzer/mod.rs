use std::collections::{HashMap, HashSet};

use miette::Result;

use crate::ir::utils::is_signal_referenced;
use crate::ir::*;

pub struct AnalysisResult {
	pub component: ComponentIR,
	pub signal_readers: HashMap<NodeId, Vec<NodeId>>,
	pub derived_readers: HashMap<NodeId, Vec<NodeId>>,
	pub props: HashSet<String>,
}

pub fn analyze(component: ComponentIR) -> Result<AnalysisResult> {
	let signal_names: HashMap<String, NodeId> = component.signals.iter().map(|s| (s.name.clone(), s.id)).collect();
	let derived_names: HashMap<String, NodeId> = component.derived.iter().map(|d| (d.name.clone(), d.id)).collect();

	let mut signal_readers: HashMap<NodeId, Vec<NodeId>> = HashMap::new();
	let mut derived_readers: HashMap<NodeId, Vec<NodeId>> = HashMap::new();
	let mut props: HashSet<String> = HashSet::new();

	let mut walk = |node: &IRNode| {
		let nid = node.id();
		let sig_deps = resolve_node_dependencies(node, &signal_names);
		for &dep_sig_id in &sig_deps {
			signal_readers.entry(dep_sig_id).or_default().push(nid);
		}
		let derived_deps = resolve_node_dependencies(node, &derived_names);
		for &dep_derived_id in &derived_deps {
			derived_readers.entry(dep_derived_id).or_default().push(nid);
		}

		match node {
			IRNode::ReactiveText(n) => {
				props.extend(extract_props_from_expr(&n.expression));
			}
			IRNode::UnsafeHtml(n) => {
				props.extend(extract_props_from_expr(&n.expression));
			}
			IRNode::Element(n) => {
				for attr in &n.attrs {
					match &attr.value {
						AttrValue::Dynamic { expression, .. } => {
							props.extend(extract_props_from_expr(expression));
						}
						AttrValue::Event { handler, .. } => {
							props.extend(extract_props_from_expr(handler));
						}
						_ => {}
					}
				}
			}
			IRNode::BlockIf(n) => {
				props.extend(extract_props_from_expr(&n.condition));
			}
			IRNode::BlockEach(n) => {
				props.extend(extract_props_from_expr(&n.iterable));
			}
			IRNode::BlockAwait(n) => {
				props.extend(extract_props_from_expr(&n.expression));
			}
			IRNode::BlockWhile(n) => {
				props.extend(extract_props_from_expr(&n.condition));
			}
			IRNode::BlockSwitch(n) => {
				props.extend(extract_props_from_expr(&n.expression));
			}
			_ => {}
		}
	};

	crate::ir::walk::walk_nodes(&component.root, &mut walk);

	for d in &component.derived {
		let sig_deps = extract_signal_ids_from_expr(&d.body, &signal_names);
		for &dep_sig_id in &sig_deps {
			signal_readers.entry(dep_sig_id).or_default().push(d.id);
		}
		let derived_deps = extract_signal_ids_from_expr(&d.body, &derived_names);
		for &dep_derived_id in &derived_deps {
			derived_readers.entry(dep_derived_id).or_default().push(d.id);
		}
	}

	for e in &component.effects {
		let sig_deps = extract_signal_ids_from_expr(&e.body, &signal_names);
		for &dep_sig_id in &sig_deps {
			signal_readers.entry(dep_sig_id).or_default().push(e.id);
		}
		let derived_deps = extract_signal_ids_from_expr(&e.body, &derived_names);
		for &dep_derived_id in &derived_deps {
			derived_readers.entry(dep_derived_id).or_default().push(e.id);
		}
	}

	Ok(AnalysisResult {
		component,
		signal_readers,
		derived_readers,
		props,
	})
}

fn extract_props_from_expr(expr: &str) -> Vec<String> {
	let mut found = Vec::new();
	let bytes = expr.as_bytes();
	let len = bytes.len();
	let mut cursor = 0;

	while cursor < len {
		if bytes[cursor] == b'"' || bytes[cursor] == b'\'' {
			let q = bytes[cursor];
			cursor += 1;
			while cursor < len && bytes[cursor] != q {
				if bytes[cursor] == b'\\' {
					cursor += 1;
				}
				cursor += 1;
			}
			cursor += 1;
			continue;
		}

		if cursor + 5 < len && &bytes[cursor..cursor + 5] == b"props" && bytes[cursor + 5] == b'.' {
			cursor += 6;
			let start = cursor;
			while cursor < len {
				let c = bytes[cursor];
				if !(c.is_ascii_alphanumeric() || c == b'_' || c == b'$') {
					break;
				}
				cursor += 1;
			}
			if cursor > start {
				found.push(expr[start..cursor].to_string());
			}
			continue;
		}

		if cursor + 7 < len
			&& &bytes[cursor..cursor + 5] == b"props"
			&& (bytes[cursor + 5] == b'[')
			&& (bytes[cursor + 6] == b'"' || bytes[cursor + 6] == b'\'')
		{
			let q = bytes[cursor + 6];
			let name_start = cursor + 7;
			let mut name_end = name_start;
			while name_end < len && bytes[name_end] != q {
				name_end += 1;
			}
			if name_end > name_start && name_end + 1 < len && bytes[name_end + 1] == b']' {
				found.push(expr[name_start..name_end].to_string());
			}
			cursor = name_end + 2;
			continue;
		}

		cursor += 1;
	}

	found
}

fn resolve_node_dependencies(node: &IRNode, signal_names: &HashMap<String, NodeId>) -> Vec<NodeId> {
	match node {
		IRNode::ReactiveText(n) => extract_signal_ids_from_expr(&n.expression, signal_names),
		IRNode::UnsafeHtml(n) => extract_signal_ids_from_expr(&n.expression, signal_names),
		IRNode::Element(n) => {
			let mut deps = Vec::new();
			for attr in &n.attrs {
				match &attr.value {
					AttrValue::Dynamic { expression, .. } => {
						deps.extend(extract_signal_ids_from_expr(expression, signal_names))
					}
					AttrValue::Event { handler, .. } => deps.extend(extract_signal_ids_from_expr(handler, signal_names)),
					_ => {}
				}
			}
			deps
		}
		IRNode::BlockIf(n) => extract_signal_ids_from_expr(&n.condition, signal_names),
		IRNode::BlockEach(n) => extract_signal_ids_from_expr(&n.iterable, signal_names),
		IRNode::BlockAwait(n) => extract_signal_ids_from_expr(&n.expression, signal_names),
		IRNode::BlockWhile(n) => extract_signal_ids_from_expr(&n.condition, signal_names),
		IRNode::BlockSwitch(n) => extract_signal_ids_from_expr(&n.expression, signal_names),
		_ => Vec::new(),
	}
}

fn extract_signal_ids_from_expr(expr: &str, signal_names: &HashMap<String, NodeId>) -> Vec<NodeId> {
	let mut ids = Vec::new();
	for (name, &id) in signal_names {
		if is_signal_referenced(expr, name) {
			ids.push(id);
		}
	}
	ids
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn extract_props_basic() {
		let props = extract_props_from_expr("props.name");
		assert_eq!(props, vec!["name"]);
	}

	#[test]
	fn extract_props_multiple() {
		let props = extract_props_from_expr("props.firstName + props.lastName");
		assert_eq!(props, vec!["firstName", "lastName"]);
	}

	#[test]
	fn extract_props_bracket_access() {
		let props = extract_props_from_expr(r#"props["title"]"#);
		assert_eq!(props, vec!["title"]);
	}

	#[test]
	fn extract_props_skips_strings() {
		let props = extract_props_from_expr(r#"props.name + " props.ignored""#);
		assert_eq!(props, vec!["name"]);
	}

	#[test]
	fn extract_props_no_props() {
		let props = extract_props_from_expr("count() + 1");
		assert!(props.is_empty());
	}

	#[test]
	fn extract_props_destructured() {
		let props = extract_props_from_expr("props.name props.age");
		assert_eq!(props, vec!["name", "age"]);
	}

	#[test]
	fn resolve_deps_simple() {
		let mut signals = HashMap::new();
		signals.insert("count".to_string(), 1);
		let deps = resolve_node_dependencies(
			&IRNode::ReactiveText(ReactiveTextNode {
				id: 10,
				expression: "count() + 1".to_string(),
				span: Span::default(),
			}),
			&signals,
		);
		assert_eq!(deps, vec![1]);
	}

	#[test]
	fn resolve_deps_no_match() {
		let signals = HashMap::new();
		let deps = resolve_node_dependencies(
			&IRNode::ReactiveText(ReactiveTextNode {
				id: 10,
				expression: "42".to_string(),
				span: Span::default(),
			}),
			&signals,
		);
		assert!(deps.is_empty());
	}

	#[test]
	fn resolve_deps_element_attrs() {
		let mut signals = HashMap::new();
		signals.insert("active".to_string(), 5);
		let deps = resolve_node_dependencies(
			&IRNode::Element(ElementNode {
				id: 20,
				tag: "div".into(),
				attrs: vec![Attribute {
					name: "class".into(),
					value: AttrValue::Dynamic {
						expression: "active() ? 'on' : 'off'".into(),
					},
				}],
				spreads: vec![],
				key: None,
				children: vec![],
				is_static: false,
				span: Span::default(),
			}),
			&signals,
		);
		assert_eq!(deps, vec![5]);
	}

	#[test]
	fn resolve_deps_block_if() {
		let mut signals = HashMap::new();
		signals.insert("loading".to_string(), 3);
		let deps = resolve_node_dependencies(
			&IRNode::BlockIf(BlockIf {
				id: 30,
				condition: "loading()".to_string(),
				consequent: vec![],
				alternate: vec![],
				span: Span::default(),
			}),
			&signals,
		);
		assert_eq!(deps, vec![3]);
	}

	#[test]
	fn analyze_component_tracks_signal_readers() {
		let component = ComponentIR {
			source: String::new(),
			signals: vec![SignalDecl {
				id: 1,
				name: "count".into(),
				initial_value: Some("0".into()),
			}],
			root: vec![IRNode::ReactiveText(ReactiveTextNode {
				id: 10,
				expression: "count()".to_string(),
				span: Span::default(),
			})],
			derived: vec![],
			effects: vec![],
			awaits: vec![],
			imports: vec![],
			raw_js: vec![],
			styles: vec![],
			resumable: false,
		};
		let result = analyze(component).unwrap();
		let readers = result.signal_readers.get(&1);
		assert!(readers.is_some());
		assert_eq!(readers.unwrap(), &vec![10]);
	}

	#[test]
	fn analyze_component_tracks_props() {
		let component = ComponentIR {
			source: String::new(),
			signals: vec![],
			root: vec![IRNode::ReactiveText(ReactiveTextNode {
				id: 10,
				expression: "props.name".to_string(),
				span: Span::default(),
			})],
			derived: vec![],
			effects: vec![],
			awaits: vec![],
			imports: vec![],
			raw_js: vec![],
			styles: vec![],
			resumable: false,
		};
		let result = analyze(component).unwrap();
		assert!(result.props.contains("name"));
	}
}
