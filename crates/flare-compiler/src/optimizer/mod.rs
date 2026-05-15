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
		}
	}
}

pub fn optimize(analysis: AnalysisResult) -> Result<OptimizedIR> {
	let static_nodes = analysis.static_nodes.clone();
	let signal_readers = reader_map_from_graph(&analysis.dep_graph, &analysis.component.signals);
	let mut component = analysis.component;

	let hoisted_count = hoist_static_subtrees(&mut component, &static_nodes);
	let dead_signals_removed = eliminate_dead_signals(&mut component, &signal_readers);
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
	})
}

fn eliminate_dead_effects(component: &mut ComponentIR) -> u32 {
	let before = component.effects.len();
	component.effects.retain(|e| !e.body.trim().is_empty());
	(before - component.effects.len()) as u32
}

fn reader_map_from_graph(dep_graph: &DepGraph, signals: &[SignalDecl]) -> HashMap<NodeId, Vec<NodeId>> {
	let mut map = HashMap::new();
	for sig in signals {
		let readers = dep_graph.signal_readers(sig.id);
		map.entry(sig.id)
			.or_insert(if readers.is_empty() { Vec::new() } else { readers.clone() });
	}
	map
}

fn hoist_static_subtrees(component: &mut ComponentIR, static_nodes: &HashSet<NodeId>) -> u32 {
	let mut count = 0u32;
	let mut flat = Vec::new();
	flatten_nodes(&component.root, &mut flat);
	for node in &flat {
		if let IRNode::Element(el) = node {
			if el.is_static && static_nodes.contains(&el.id) {
				count += 1;
			}
		}
	}
	count
}

fn eliminate_dead_signals(component: &mut ComponentIR, signal_readers: &HashMap<NodeId, Vec<NodeId>>) -> u32 {
	let before = component.signals.len();
	component
		.signals
		.retain(|s| signal_readers.get(&s.id).map_or(false, |r| !r.is_empty()));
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

// SAFETY: matches the same token-boundary logic used in analyzer
fn is_signal_referenced(expr: &str, name: &str) -> bool {
	if name.is_empty() || expr.is_empty() {
		return false;
	}
	let expr_bytes = expr.as_bytes();
	let mut search = 0;
	while let Some(pos) = expr[search..].find(name) {
		let abs = search + pos;
		let after = abs + name.len();
		let before_ok = abs == 0 || !is_ident_byte(expr_bytes[abs - 1]);
		let after_ok = after >= expr_bytes.len() || !is_ident_byte(expr_bytes[after]);
		if before_ok && after_ok {
			return true;
		}
		search = abs + 1;
		if search >= expr.len() {
			break;
		}
	}
	false
}

fn is_ident_byte(c: u8) -> bool {
	c.is_ascii_alphanumeric() || c == b'_' || c == b'$'
}

fn collapse_adjacent_text(component: &mut ComponentIR) -> u32 {
	collapse_in_place(&mut component.root)
}

fn collapse_in_place(nodes: &mut Vec<IRNode>) -> u32 {
	let mut i = 0;
	let mut collapsed = 0u32;
	while i + 1 < nodes.len() {
		let left = &nodes[i];
		let right = &nodes[i + 1];
		if let (IRNode::Text(l), IRNode::Text(r)) = (left, right) {
			let combined = l.value.clone() + &r.value;
			nodes[i] = IRNode::Text(TextNode {
				id: l.id,
				value: combined,
			});
			nodes.remove(i + 1);
			collapsed += 1;
		} else {
			i += 1;
		}
	}
	collapsed
}
