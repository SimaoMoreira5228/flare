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
