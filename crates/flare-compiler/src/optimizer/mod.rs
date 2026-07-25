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

	optimize_impl(&mut component, &analysis.signal_readers);

	Ok(OptimizedIR {
		component,
		props: analysis.props,
	})
}

fn optimize_impl(component: &mut ComponentIR, signal_readers: &HashMap<NodeId, Vec<NodeId>>) {
	eliminate_dead_signals(component, signal_readers);
	collapse_adjacent_text(component);
	eliminate_dead_effects(component);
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
		optimize_impl(&mut component, &readers);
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
		optimize_impl(&mut component, &readers);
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
		optimize_impl(&mut component, &readers);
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
		optimize_impl(&mut component, &readers);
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
		optimize_impl(&mut component, &readers);
		assert_eq!(component.root.len(), 1);
		if let IRNode::Text(t) = &component.root[0] {
			assert_eq!(t.value, "abc");
		}
	}
}
