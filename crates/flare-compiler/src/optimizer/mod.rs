use std::collections::{HashMap, HashSet};

use miette::Result;

use crate::analyzer::AnalysisResult;
use crate::ir::*;

pub struct OptimizedIR {
	pub component: ComponentIR,
	pub hoisted_count: u32,
	pub dead_signals_removed: u32,
	pub inlined_derived: u32,
	pub collapsed_text: u32,
	pub dead_effects_removed: u32,
	pub props: HashSet<String>,
}

impl OptimizedIR {
	pub fn from_analysis(analysis: AnalysisResult) -> Self {
		Self {
			component: analysis.component,
			hoisted_count: 0,
			dead_signals_removed: 0,
			inlined_derived: 0,
			collapsed_text: 0,
			dead_effects_removed: 0,
			props: analysis.props,
		}
	}
}

pub fn optimize(analysis: AnalysisResult) -> Result<OptimizedIR> {
	let static_nodes = analysis.static_nodes.clone();
	let mut component = analysis.component;

	let hoisted_count = hoist_static_subtrees(&mut component, &static_nodes);
	let dead_signals_removed = eliminate_dead_signals(&mut component, &analysis.signal_readers);
	let inlined_derived = mark_inlinable_derived(&mut component);
	let collapsed_text = collapse_adjacent_text(&mut component);
	let dead_effects_removed = eliminate_dead_effects(&mut component);

	Ok(OptimizedIR {
		component,
		hoisted_count,
		dead_signals_removed,
		inlined_derived,
		collapsed_text,
		dead_effects_removed,
		props: analysis.props,
	})
}

fn eliminate_dead_effects(component: &mut ComponentIR) -> u32 {
	let before = component.effects.len();
	component.effects.retain(|e| !e.body.trim().is_empty());
	(before - component.effects.len()) as u32
}

fn hoist_static_subtrees(component: &mut ComponentIR, static_nodes: &HashSet<NodeId>) -> u32 {
	let mut count = 0u32;
	let mut flat = Vec::new();
	flatten_nodes(&component.root, &mut flat);
	for node in &flat {
		if let IRNode::Element(el) = node
			&& el.is_static
			&& static_nodes.contains(&el.id)
		{
			count += 1;
		}
	}
	count
}

fn eliminate_dead_signals(component: &mut ComponentIR, signal_readers: &HashMap<NodeId, Vec<NodeId>>) -> u32 {
	let before = component.signals.len();
	component
		.signals
		.retain(|s| signal_readers.get(&s.id).is_some_and(|r| !r.is_empty()));
	(before - component.signals.len()) as u32
}

fn mark_inlinable_derived(component: &mut ComponentIR) -> u32 {
	if component.derived.is_empty() {
		return 0;
	}
	let derived_names: HashSet<String> = component.derived.iter().map(|d| d.name.clone()).collect();

	let mut ref_counts: HashMap<String, usize> = HashMap::new();
	for name in &derived_names {
		ref_counts.insert(name.clone(), 0);
	}

	let mut count_refs = |node: &IRNode| {
		let exprs: Vec<&str> = match node {
			IRNode::ReactiveText(n) => vec![&n.expression],
			IRNode::Element(n) => n
				.attrs
				.iter()
				.filter_map(|a| match &a.value {
					AttrValue::Dynamic { expression, .. } | AttrValue::Event { handler: expression, .. } => {
						Some(expression.as_str())
					}
					_ => None,
				})
				.collect(),
			IRNode::BlockIf(n) => vec![&n.condition],
			IRNode::BlockEach(n) => vec![&n.iterable],
			_ => vec![],
		};
		for expr in exprs {
			for name in &derived_names {
				if is_signal_referenced(expr, name) {
					*ref_counts.entry(name.clone()).or_insert(0) += 1;
				}
			}
		}
	};
	crate::ir::walk::walk_nodes(&component.root, &mut count_refs);

	let mut count = 0u32;
	for d in &mut component.derived {
		if ref_counts.get(&d.name).copied().unwrap_or(0) == 1 {
			d.inline = true;
			count += 1;
		}
	}
	count
}

fn collapse_adjacent_text(component: &mut ComponentIR) -> u32 {
	collapse_in_place(&mut component.root)
}

fn collapse_in_place(nodes: &mut Vec<IRNode>) -> u32 {
	let mut collapsed = 0u32;

	for node in nodes.iter_mut() {
		match node {
			IRNode::Element(el) => {
				collapsed += collapse_in_place(&mut el.children);
			}
			IRNode::Component(c) => {
				collapsed += collapse_in_place(&mut c.children);
			}
			IRNode::Fragment(f) => {
				collapsed += collapse_in_place(&mut f.children);
			}
			IRNode::BlockIf(b) => {
				collapsed += collapse_in_place(&mut b.consequent);
				collapsed += collapse_in_place(&mut b.alternate);
			}
			IRNode::BlockEach(e) => {
				collapsed += collapse_in_place(&mut e.body);
			}
			IRNode::BlockAwait(a) => {
				collapsed += collapse_in_place(&mut a.pending);
				collapsed += collapse_in_place(&mut a.then_body);
				collapsed += collapse_in_place(&mut a.catch_body);
			}
			IRNode::Slot(s) => {
				collapsed += collapse_in_place(&mut s.fallback);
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
			collapsed += 1;
		} else {
			i += 1;
		}
	}
	collapsed
}
