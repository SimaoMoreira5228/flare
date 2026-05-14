use std::collections::HashSet;

use anyhow::Result;

use crate::analyzer::AnalysisResult;
use crate::ir::*;

pub struct OptimizedIR {
	pub component: ComponentIR,
	pub hoisted_count: u32,
	pub dead_signals_removed: u32,
	pub inlined_derived: u32,
}

pub fn optimize(analysis: AnalysisResult) -> Result<OptimizedIR> {
	let static_nodes = analysis.static_nodes.clone();
	let signal_readers = analysis.signal_readers.clone();
	let mut component = analysis.component;

	let hoisted_count = hoist_static_subtrees(&mut component, &static_nodes);
	let dead_signals_removed = eliminate_dead_signals(&mut component, &signal_readers);
	let inlined_derived = inline_single_use_derived(&mut component);

	Ok(OptimizedIR {
		component,
		hoisted_count,
		dead_signals_removed,
		inlined_derived,
	})
}

fn hoist_static_subtrees(component: &mut ComponentIR, static_nodes: &HashSet<NodeId>) -> u32 {
	let mut count = 0u32;
	for node in &mut component.nodes {
		if let IRNode::Element(el) = node {
			if el.is_static && static_nodes.contains(&el.id) {
				count += 1;
			}
		}
	}
	count
}

fn eliminate_dead_signals(
	component: &mut ComponentIR,
	signal_readers: &std::collections::HashMap<NodeId, Vec<NodeId>>,
) -> u32 {
	let before = component.signals.len();
	component
		.signals
		.retain(|s| signal_readers.get(&s.id).map_or(false, |readers| !readers.is_empty()));
	(before - component.signals.len()) as u32
}

fn inline_single_use_derived(_component: &mut ComponentIR) -> u32 {
	0
}
