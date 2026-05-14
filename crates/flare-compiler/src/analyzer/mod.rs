use std::collections::{HashMap, HashSet};

use miette::Result;
use petgraph::graph::NodeIndex;

use crate::ir::*;

pub struct AnalysisResult {
	pub component: ComponentIR,
	pub dep_graph: DepGraph,
	pub static_nodes: HashSet<NodeId>,
}

pub fn analyze(component: ComponentIR) -> Result<AnalysisResult> {
	let signal_names: HashMap<String, NodeId> = component.signals.iter().map(|s| (s.name.clone(), s.id)).collect();
	let _derived_names: HashMap<String, NodeId> = component.derived.iter().map(|d| (d.name.clone(), d.id)).collect();
	let mut dep_graph = DepGraph::new();
	let mut node_to_graph: HashMap<NodeId, NodeIndex> = HashMap::new();
	let mut static_nodes: HashSet<NodeId> = HashSet::new();

	for sig in &component.signals {
		let idx = dep_graph.add_node(DepNode::Signal(sig.id));
		node_to_graph.insert(sig.id, idx);
	}
	for d in &component.derived {
		let idx = dep_graph.add_node(DepNode::Derived(d.id));
		node_to_graph.insert(d.id, idx);
	}
	for e in &component.effects {
		let idx = dep_graph.add_node(DepNode::Effect(e.id));
		node_to_graph.insert(e.id, idx);
	}

	for node in &component.nodes {
		let nid = node_id(node);
		let deps = resolve_node_dependencies(node, &signal_names);

		let n_idx = dep_graph.add_node(DepNode::IRNode(nid));
		node_to_graph.insert(nid, n_idx);

		for dep_signal_id in &deps {
			if let Some(sig_idx) = node_to_graph.get(dep_signal_id) {
				dep_graph.add_edge(
					*sig_idx,
					n_idx,
					DepEdge {
						reader_node: nid,
						weight: DepEdgeKind::SignalRead,
					},
				);
			}
		}

		if deps.is_empty() && is_node_static(node) {
			static_nodes.insert(nid);
		}
	}

	for d in &component.derived {
		if let Some(d_idx) = node_to_graph.get(&d.id) {
			for dep_id in &d.dependencies {
				if let Some(dep_idx) = node_to_graph.get(dep_id) {
					dep_graph.add_edge(
						*dep_idx,
						*d_idx,
						DepEdge {
							reader_node: d.id,
							weight: DepEdgeKind::DerivedRead,
						},
					);
				}
			}
		}
	}

	if dep_graph.has_cycle() {
		miette::bail!("Reactive dependency graph contains a cycle");
	}

	Ok(AnalysisResult {
		component,
		dep_graph,
		static_nodes,
	})
}

fn resolve_node_dependencies(node: &IRNode, signal_names: &HashMap<String, NodeId>) -> Vec<NodeId> {
	match node {
		IRNode::ReactiveText(n) => extract_signal_ids_from_expr(&n.expression, signal_names),
		IRNode::Element(n) => {
			let mut deps = Vec::new();
			for attr in &n.attrs {
				match &attr.value {
					AttrValue::Dynamic { expression, .. } => {
						deps.extend(extract_signal_ids_from_expr(expression, signal_names));
					}
					AttrValue::Event { handler, .. } => {
						deps.extend(extract_signal_ids_from_expr(handler, signal_names));
					}
					_ => {}
				}
			}
			deps
		}
		IRNode::BlockIf(n) => extract_signal_ids_from_expr(&n.condition, signal_names),
		IRNode::BlockEach(n) => extract_signal_ids_from_expr(&n.iterable, signal_names),
		_ => Vec::new(),
	}
}

fn extract_signal_ids_from_expr(expr: &str, signal_names: &HashMap<String, NodeId>) -> Vec<NodeId> {
	let mut ids = Vec::new();
	for (name, id) in signal_names {
		if expr.contains(name) {
			ids.push(*id);
		}
	}
	ids
}
