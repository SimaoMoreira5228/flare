use std::collections::{HashMap, HashSet};

use miette::Result;

use crate::analyzer::AnalysisResult;
use crate::ir::*;

pub struct OptimizedIR {
	pub component: ComponentIR,
	pub props: HashSet<String>,
}

impl OptimizedIR {
	pub fn from_analysis(analysis: AnalysisResult) -> Self {
		Self {
			component: analysis.component,
			props: analysis.props,
		}
	}
}

pub fn optimize(analysis: AnalysisResult) -> Result<OptimizedIR> {
	let mut component = analysis.component;
	let signal_names: HashSet<String> = component.signals.iter().map(|s| s.name.clone()).collect();

	optimize_impl(
		&mut component,
		&analysis.signal_readers,
		&analysis.derived_readers,
		&signal_names,
	);

	Ok(OptimizedIR {
		component,
		props: analysis.props,
	})
}

fn optimize_impl(
	component: &mut ComponentIR,
	signal_readers: &HashMap<NodeId, Vec<NodeId>>,
	derived_readers: &HashMap<NodeId, Vec<NodeId>>,
	signal_names: &HashSet<String>,
) {
	eliminate_dead_signals(component, signal_readers);
	eliminate_dead_derived(component, derived_readers);
	propagate_signal_to_text(component, signal_names);
	inline_single_reader_derived(component, derived_readers);
	collapse_adjacent_text(component);
	eliminate_dead_effects(component);
	eliminate_dead_branches(&mut component.root);
	eliminate_dead_imports(component, signal_names);
	mark_hoistable_nodes(&mut component.root);
}

fn eliminate_dead_effects(component: &mut ComponentIR) {
	component.effects.retain(|e| !e.body.trim().is_empty());
}

fn mark_hoistable_nodes(nodes: &mut [IRNode]) {
	for node in nodes.iter_mut() {
		match node {
			IRNode::Element(el) => {
				mark_hoistable_nodes(&mut el.children);
				if el.is_static {
					continue;
				}
				let attrs_static = el
					.attrs
					.iter()
					.all(|a| !matches!(a.value, AttrValue::Dynamic { .. } | AttrValue::Event { .. }));
				if !attrs_static {
					continue;
				}
				let children_static = el.children.iter().all(|c| match c {
					IRNode::Text(_) | IRNode::UnsafeHtml(_) => true,
					IRNode::Element(child_el) => child_el.is_static,
					_ => false,
				});
				if children_static {
					el.is_static = true;
				}
			}
			IRNode::Component(c) => mark_hoistable_nodes(&mut c.children),
			IRNode::Fragment(f) => mark_hoistable_nodes(&mut f.children),
			IRNode::BlockIf(b) => {
				mark_hoistable_nodes(&mut b.consequent);
				mark_hoistable_nodes(&mut b.alternate);
			}
			IRNode::BlockEach(e) => mark_hoistable_nodes(&mut e.body),
			IRNode::BlockAwait(a) => {
				mark_hoistable_nodes(&mut a.pending);
				mark_hoistable_nodes(&mut a.then_body);
				mark_hoistable_nodes(&mut a.catch_body);
			}
			IRNode::BlockWhile(w) => mark_hoistable_nodes(&mut w.body),
			IRNode::BlockSwitch(s) => {
				for c in &mut s.cases {
					mark_hoistable_nodes(&mut c.body);
				}
			}
			IRNode::Slot(s) => mark_hoistable_nodes(&mut s.fallback),
			_ => {}
		}
	}
}

fn eliminate_dead_signals(component: &mut ComponentIR, signal_readers: &HashMap<NodeId, Vec<NodeId>>) {
	component
		.signals
		.retain(|s| signal_readers.get(&s.id).is_some_and(|r| !r.is_empty()));
}

fn eliminate_dead_derived(component: &mut ComponentIR, derived_readers: &HashMap<NodeId, Vec<NodeId>>) {
	component
		.derived
		.retain(|d| derived_readers.get(&d.id).is_some_and(|r| !r.is_empty()));
}

fn propagate_signal_to_text(component: &mut ComponentIR, signal_names: &HashSet<String>) {
	propagate_signal_to_text_nodes(&mut component.root, signal_names);
}

fn propagate_signal_to_text_nodes(nodes: &mut [IRNode], signal_names: &HashSet<String>) {
	for node in nodes.iter_mut() {
		if let IRNode::ReactiveText(rt) = node {
			let has_signal_ref = signal_names
				.iter()
				.any(|name| crate::ir::utils::is_signal_referenced(&rt.expression, name));
			if !has_signal_ref {
				*node = IRNode::Text(TextNode {
					id: rt.id,
					value: rt.expression.clone(),
					span: rt.span,
				});
			}
		}
		match node {
			IRNode::Element(el) => propagate_signal_to_text_nodes(&mut el.children, signal_names),
			IRNode::Component(c) => propagate_signal_to_text_nodes(&mut c.children, signal_names),
			IRNode::Fragment(f) => propagate_signal_to_text_nodes(&mut f.children, signal_names),
			IRNode::BlockIf(b) => {
				propagate_signal_to_text_nodes(&mut b.consequent, signal_names);
				propagate_signal_to_text_nodes(&mut b.alternate, signal_names);
			}
			IRNode::BlockAwait(a) => {
				propagate_signal_to_text_nodes(&mut a.pending, signal_names);
				propagate_signal_to_text_nodes(&mut a.then_body, signal_names);
				propagate_signal_to_text_nodes(&mut a.catch_body, signal_names);
			}
			IRNode::BlockWhile(w) => propagate_signal_to_text_nodes(&mut w.body, signal_names),
			IRNode::BlockSwitch(s) => {
				for c in &mut s.cases {
					propagate_signal_to_text_nodes(&mut c.body, signal_names);
				}
			}
			IRNode::Slot(s) => propagate_signal_to_text_nodes(&mut s.fallback, signal_names),
			_ => {}
		}
	}
}

fn eliminate_dead_branches(nodes: &mut Vec<IRNode>) {
	let mut i = 0;
	while i < nodes.len() {
		match &nodes[i] {
			IRNode::BlockIf(b) if b.condition.trim() == "true" || b.condition.trim() == "1" => {
				let mut replacement = b.consequent.clone();
				eliminate_dead_branches(&mut replacement);
				nodes.splice(i..=i, replacement);
				i += 1;
				continue;
			}
			IRNode::BlockIf(b)
				if b.condition.trim() == "false"
					|| b.condition.trim() == "0"
					|| b.condition.trim() == "null"
					|| b.condition.trim() == "undefined" =>
			{
				let mut replacement = b.alternate.clone();
				eliminate_dead_branches(&mut replacement);
				nodes.splice(i..=i, replacement);
				i += 1;
				continue;
			}
			_ => {}
		}
		match &mut nodes[i] {
			IRNode::Element(el) => eliminate_dead_branches(&mut el.children),
			IRNode::Component(c) => eliminate_dead_branches(&mut c.children),
			IRNode::Fragment(f) => eliminate_dead_branches(&mut f.children),
			IRNode::BlockIf(b) => {
				eliminate_dead_branches(&mut b.consequent);
				eliminate_dead_branches(&mut b.alternate);
			}
			IRNode::BlockEach(e) => eliminate_dead_branches(&mut e.body),
			IRNode::BlockAwait(a) => {
				eliminate_dead_branches(&mut a.pending);
				eliminate_dead_branches(&mut a.then_body);
				eliminate_dead_branches(&mut a.catch_body);
			}
			IRNode::BlockWhile(w) => eliminate_dead_branches(&mut w.body),
			IRNode::BlockSwitch(s) => {
				for c in &mut s.cases {
					eliminate_dead_branches(&mut c.body);
				}
			}
			IRNode::Slot(s) => eliminate_dead_branches(&mut s.fallback),
			_ => {}
		}
		i += 1;
	}
}

fn inline_single_reader_derived(component: &mut ComponentIR, derived_readers: &HashMap<NodeId, Vec<NodeId>>) {
	let effect_ids: HashSet<NodeId> = component.effects.iter().map(|e| e.id).collect();
	let mut inlinable: Vec<usize> = Vec::new();
	for (i, d) in component.derived.iter().enumerate() {
		if let Some(readers) = derived_readers.get(&d.id)
			&& readers.len() == 1
			&& effect_ids.contains(&readers[0])
		{
			inlinable.push(i);
		}
	}
	for i in inlinable.into_iter().rev() {
		let d = &component.derived[i];
		let reader_id = derived_readers[&d.id][0];
		if let Some(eff) = component.effects.iter_mut().find(|e| e.id == reader_id) {
			eff.body = replace_derived_ref(&eff.body, &d.name, &d.body);
			component.derived.remove(i);
		}
	}
}

fn replace_derived_ref(expr: &str, name: &str, body: &str) -> String {
	let name_call = format!("{}()", name);
	let mut result = String::new();
	let mut i = 0;
	let expr_bytes = expr.as_bytes();
	while i < expr.len() {
		if expr[i..].starts_with(&name_call) {
			let before = if i == 0 { b' ' } else { expr_bytes[i - 1] };
			if !before.is_ascii_alphanumeric() && before != b'_' && before != b'$' {
				result.push_str(&format!("({})", body));
				i += name_call.len();
				continue;
			}
		}
		result.push(expr_bytes[i] as char);
		i += 1;
	}
	result
}

fn eliminate_dead_imports(component: &mut ComponentIR, _signal_names: &HashSet<String>) {
	let all_code: String = {
		let mut parts = Vec::new();
		for sig in &component.signals {
			if let Some(ref init) = sig.initial_value {
				parts.push(init.clone());
			}
		}
		for d in &component.derived {
			parts.push(d.body.clone());
		}
		for e in &component.effects {
			parts.push(e.body.clone());
		}
		for a in &component.awaits {
			parts.push(a.body.clone());
		}
		for js in &component.raw_js {
			parts.push(js.clone());
		}
		collect_text_from_nodes(&component.root, &mut parts);
		parts.join(" ")
	};

	component.imports.retain(|imp| {
		let names: Vec<String> = imp
			.split(['{', '}', ',', ';', '\'', '"'])
			.filter_map(|s| {
				let s = s.trim();
				if s.is_empty()
					|| s.starts_with("import")
					|| s.starts_with("from")
					|| s.starts_with('.')
					|| s.starts_with('/')
					|| s.starts_with('@')
				{
					return None;
				}
				let name = s
					.chars()
					.take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '$')
					.collect::<String>();
				if name.is_empty() { None } else { Some(name) }
			})
			.collect();
		if names.is_empty() {
			return true;
		}
		names
			.iter()
			.any(|name| crate::ir::utils::is_signal_referenced(&all_code, name))
	});
}

fn collect_text_from_nodes(nodes: &[IRNode], acc: &mut Vec<String>) {
	for node in nodes {
		match node {
			IRNode::Text(t) => acc.push(t.value.clone()),
			IRNode::ReactiveText(rt) => acc.push(rt.expression.clone()),
			IRNode::UnsafeHtml(uh) => acc.push(uh.expression.clone()),
			IRNode::Element(el) => collect_text_from_nodes(&el.children, acc),
			IRNode::Component(c) => collect_text_from_nodes(&c.children, acc),
			IRNode::Fragment(f) => collect_text_from_nodes(&f.children, acc),
			IRNode::BlockIf(b) => {
				collect_text_from_nodes(&b.consequent, acc);
				collect_text_from_nodes(&b.alternate, acc);
			}
			IRNode::BlockEach(e) => collect_text_from_nodes(&e.body, acc),
			IRNode::BlockAwait(a) => {
				collect_text_from_nodes(&a.pending, acc);
				collect_text_from_nodes(&a.then_body, acc);
				collect_text_from_nodes(&a.catch_body, acc);
			}
			IRNode::BlockWhile(w) => collect_text_from_nodes(&w.body, acc),
			IRNode::BlockSwitch(s) => {
				for c in &s.cases {
					collect_text_from_nodes(&c.body, acc);
				}
			}
			IRNode::Slot(s) => collect_text_from_nodes(&s.fallback, acc),
		}
	}
}

fn collapse_adjacent_text(component: &mut ComponentIR) {
	collapse_in_place(&mut component.root);
}

fn collapse_in_place(nodes: &mut Vec<IRNode>) {
	for node in nodes.iter_mut() {
		match node {
			IRNode::Element(el) => {
				collapse_in_place(&mut el.children);
			}
			IRNode::Component(c) => {
				collapse_in_place(&mut c.children);
			}
			IRNode::Fragment(f) => {
				collapse_in_place(&mut f.children);
			}
			IRNode::BlockIf(b) => {
				collapse_in_place(&mut b.consequent);
				collapse_in_place(&mut b.alternate);
			}
			IRNode::BlockEach(e) => {
				collapse_in_place(&mut e.body);
			}
			IRNode::BlockAwait(a) => {
				collapse_in_place(&mut a.pending);
				collapse_in_place(&mut a.then_body);
				collapse_in_place(&mut a.catch_body);
			}
			IRNode::BlockWhile(w) => {
				collapse_in_place(&mut w.body);
			}
			IRNode::BlockSwitch(s) => {
				for c in &mut s.cases {
					collapse_in_place(&mut c.body);
				}
			}
			IRNode::Slot(s) => {
				collapse_in_place(&mut s.fallback);
			}
			_ => {}
		}
	}

	let mut i = 0;
	while i + 1 < nodes.len() {
		if let (IRNode::Text(_l_val), IRNode::Text(_)) = (&nodes[i], &nodes[i + 1]) {
			let (lid, combined, combined_span) = match (&nodes[i], &nodes[i + 1]) {
				(IRNode::Text(l), IRNode::Text(r)) => (
					l.id,
					l.value.clone() + &r.value,
					Span {
						start: l.span.start,
						end: r.span.end,
					},
				),
				_ => unreachable!(),
			};
			nodes[i] = IRNode::Text(TextNode {
				id: lid,
				value: combined,
				span: combined_span,
			});
			nodes.remove(i + 1);
		} else {
			i += 1;
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn eliminate_dead_signal_removes_unread() {
		let mut component = ComponentIR {
			source: String::new(),
			signals: vec![
				SignalDecl {
					id: 1,
					name: "used".into(),
					initial_value: Some("0".into()),
				},
				SignalDecl {
					id: 2,
					name: "unused".into(),
					initial_value: Some("0".into()),
				},
			],
			root: vec![IRNode::ReactiveText(ReactiveTextNode {
				id: 10,
				expression: "used()".into(),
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
		let mut readers = HashMap::new();
		readers.insert(1, vec![10]);
		optimize_impl(&mut component, &readers, &HashMap::new(), &HashSet::new());
		assert_eq!(component.signals.len(), 1);
		assert_eq!(component.signals[0].name, "used");
	}

	#[test]
	fn eliminate_dead_effect_removes_empty() {
		let mut component = ComponentIR {
			source: String::new(),
			signals: vec![],
			root: vec![],
			derived: vec![],
			effects: vec![
				EffectDecl {
					id: 1,
					body: String::new(),
				},
				EffectDecl {
					id: 2,
					body: "  ".into(),
				},
				EffectDecl {
					id: 3,
					body: "console.log('real')".into(),
				},
			],
			awaits: vec![],
			imports: vec![],
			raw_js: vec![],
			styles: vec![],
			resumable: false,
		};
		let readers = HashMap::new();
		optimize_impl(&mut component, &readers, &HashMap::new(), &HashSet::new());
		assert_eq!(component.effects.len(), 1);
		assert_eq!(component.effects[0].id, 3);
	}

	#[test]
	fn collapse_adjacent_text_nodes() {
		let mut component = ComponentIR {
			source: String::new(),
			signals: vec![],
			root: vec![
				IRNode::Text(TextNode {
					id: 1,
					value: "Hello ".into(),
					span: Span { start: 0, end: 6 },
				}),
				IRNode::Text(TextNode {
					id: 2,
					value: "World".into(),
					span: Span { start: 6, end: 11 },
				}),
			],
			derived: vec![],
			effects: vec![],
			awaits: vec![],
			imports: vec![],
			raw_js: vec![],
			styles: vec![],
			resumable: false,
		};
		let readers = HashMap::new();
		optimize_impl(&mut component, &readers, &HashMap::new(), &HashSet::new());
		assert_eq!(component.root.len(), 1);
		if let IRNode::Text(t) = &component.root[0] {
			assert_eq!(t.value, "Hello World");
		} else {
			panic!("expected text node");
		}
	}

	#[test]
	fn mark_hoistable_static_element() {
		let mut nodes = vec![IRNode::Element(ElementNode {
			id: 1,
			tag: "div".into(),
			attrs: vec![Attribute {
				name: "class".into(),
				value: AttrValue::Static("foo".into()),
			}],
			spreads: vec![],
			key: None,
			children: vec![IRNode::Text(TextNode {
				id: 2,
				value: "hello".into(),
				span: Span::default(),
			})],
			is_static: false,
			span: Span::default(),
		})];
		mark_hoistable_nodes(&mut nodes);
		if let IRNode::Element(el) = &nodes[0] {
			assert!(el.is_static, "element should be marked static");
		} else {
			panic!("expected element");
		}
	}

	#[test]
	fn mark_hoistable_dynamic_attr_not_static() {
		let mut nodes = vec![IRNode::Element(ElementNode {
			id: 1,
			tag: "div".into(),
			attrs: vec![Attribute {
				name: "class".into(),
				value: AttrValue::Dynamic {
					expression: "active()".into(),
				},
			}],
			spreads: vec![],
			key: None,
			children: vec![],
			is_static: false,
			span: Span::default(),
		})];
		mark_hoistable_nodes(&mut nodes);
		if let IRNode::Element(el) = &nodes[0] {
			assert!(!el.is_static, "element with dynamic attr should not be static");
		}
	}

	#[test]
	fn keep_all_signals_when_used() {
		let mut component = ComponentIR {
			source: String::new(),
			signals: vec![
				SignalDecl {
					id: 1,
					name: "a".into(),
					initial_value: None,
				},
				SignalDecl {
					id: 2,
					name: "b".into(),
					initial_value: None,
				},
			],
			root: vec![IRNode::ReactiveText(ReactiveTextNode {
				id: 10,
				expression: "a() + b()".into(),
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
		let mut readers = HashMap::new();
		readers.insert(1, vec![10]);
		readers.insert(2, vec![10]);
		optimize_impl(&mut component, &readers, &HashMap::new(), &HashSet::new());
		assert_eq!(component.signals.len(), 2);
	}

	#[test]
	fn collapse_multiple_adjacent() {
		let mut component = ComponentIR {
			source: String::new(),
			signals: vec![],
			root: vec![
				IRNode::Text(TextNode {
					id: 1,
					value: "a".into(),
					span: Span::default(),
				}),
				IRNode::Text(TextNode {
					id: 2,
					value: "b".into(),
					span: Span::default(),
				}),
				IRNode::Text(TextNode {
					id: 3,
					value: "c".into(),
					span: Span::default(),
				}),
			],
			derived: vec![],
			effects: vec![],
			awaits: vec![],
			imports: vec![],
			raw_js: vec![],
			styles: vec![],
			resumable: false,
		};
		let readers = HashMap::new();
		optimize_impl(&mut component, &readers, &HashMap::new(), &HashSet::new());
		assert_eq!(component.root.len(), 1);
		if let IRNode::Text(t) = &component.root[0] {
			assert_eq!(t.value, "abc");
		}
	}

	#[test]
	fn eliminate_dead_derived_removes_unread() {
		let mut component = ComponentIR {
			source: String::new(),
			signals: vec![],
			root: vec![],
			derived: vec![
				DerivedDecl {
					id: 1,
					name: "used".into(),
					body: "1 + 1".into(),
				},
				DerivedDecl {
					id: 2,
					name: "unused".into(),
					body: "2 + 2".into(),
				},
			],
			effects: vec![],
			awaits: vec![],
			imports: vec![],
			raw_js: vec![],
			styles: vec![],
			resumable: false,
		};
		let mut readers = HashMap::new();
		readers.insert(1, vec![10]);
		optimize_impl(&mut component, &HashMap::new(), &readers, &HashSet::new());
		assert_eq!(component.derived.len(), 1);
		assert_eq!(component.derived[0].name, "used");
	}

	#[test]
	fn propagate_signal_to_text_after_dead_elim() {
		let mut component = ComponentIR {
			source: String::new(),
			signals: vec![],
			root: vec![IRNode::ReactiveText(ReactiveTextNode {
				id: 1,
				expression: "count()".into(),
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
		let names: HashSet<String> = HashSet::new();
		propagate_signal_to_text(&mut component, &names);
		assert!(matches!(&component.root[0], IRNode::Text(_)));
	}

	#[test]
	fn propagate_signal_to_text_keeps_reactive_when_signal_in_set() {
		let mut component = ComponentIR {
			source: String::new(),
			signals: vec![SignalDecl {
				id: 1,
				name: "count".into(),
				initial_value: Some("0".into()),
			}],
			root: vec![IRNode::ReactiveText(ReactiveTextNode {
				id: 2,
				expression: "count()".into(),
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
		let names: HashSet<String> = ["count".into()].into();
		propagate_signal_to_text(&mut component, &names);
		assert!(matches!(&component.root[0], IRNode::ReactiveText(_)));
	}

	#[test]
	fn dead_branch_eliminates_false_branch() {
		let mut nodes = vec![IRNode::BlockIf(BlockIf {
			id: 1,
			condition: "false".into(),
			consequent: vec![IRNode::Text(TextNode {
				id: 2,
				value: "yes".into(),
				span: Span::default(),
			})],
			alternate: vec![IRNode::Text(TextNode {
				id: 3,
				value: "no".into(),
				span: Span::default(),
			})],
			span: Span::default(),
		})];
		eliminate_dead_branches(&mut nodes);
		assert_eq!(nodes.len(), 1);
		if let IRNode::Text(t) = &nodes[0] {
			assert_eq!(t.value, "no");
		} else {
			panic!("expected text node, got {:?}", nodes[0]);
		}
	}

	#[test]
	fn dead_branch_eliminates_true_branch() {
		let mut nodes = vec![IRNode::BlockIf(BlockIf {
			id: 1,
			condition: "true".into(),
			consequent: vec![IRNode::Text(TextNode {
				id: 2,
				value: "yes".into(),
				span: Span::default(),
			})],
			alternate: vec![],
			span: Span::default(),
		})];
		eliminate_dead_branches(&mut nodes);
		assert_eq!(nodes.len(), 1);
		if let IRNode::Text(t) = &nodes[0] {
			assert_eq!(t.value, "yes");
		}
	}

	#[test]
	fn dead_import_removes_unreferenced() {
		let mut component = ComponentIR {
			source: String::new(),
			signals: vec![],
			root: vec![],
			derived: vec![],
			effects: vec![],
			awaits: vec![],
			imports: vec!["import { foo } from './bar'".into(), "import { used } from './baz'".into()],
			raw_js: vec!["used()".into()],
			styles: vec![],
			resumable: false,
		};
		eliminate_dead_imports(&mut component, &HashSet::new());
		assert_eq!(component.imports.len(), 1);
		assert!(component.imports[0].contains("used"));
	}
}
