use std::collections::{HashMap, HashSet};

use anyhow::Result;

use crate::ir::*;

pub struct AnalysisResult {
	pub component: ComponentIR,
	pub dep_graph: DependencyGraph,
	pub signal_readers: HashMap<NodeId, Vec<NodeId>>,
	pub static_nodes: HashSet<NodeId>,
}

pub fn analyze(component: ComponentIR) -> Result<AnalysisResult> {
	let signal_names: HashMap<String, NodeId> = component.signals.iter().map(|s| (s.name.clone(), s.id)).collect();

	let mut signal_readers: HashMap<NodeId, Vec<NodeId>> = HashMap::new();
	let mut static_nodes: HashSet<NodeId> = HashSet::new();

	for node in &component.nodes {
		let deps = resolve_node_dependencies(node, &signal_names);
		for dep_id in &deps {
			signal_readers.entry(*dep_id).or_default().push(node_id(node));
		}
		if deps.is_empty() && is_node_static(node) {
			static_nodes.insert(node_id(node));
		}
	}

	let dep_graph = DependencyGraph {
		signal_readers: signal_readers.iter().map(|(k, v)| (*k, v.clone())).collect(),
		derived_readers: Vec::new(),
	};

	Ok(AnalysisResult {
		dep_graph,
		signal_readers,
		static_nodes,
		component,
	})
}

fn node_id(node: &IRNode) -> NodeId {
	match node {
		IRNode::Element(n) => n.id,
		IRNode::Text(n) => n.id,
		IRNode::ReactiveText(n) => n.id,
		IRNode::Component(n) => n.id,
		IRNode::Slot(n) => n.id,
		IRNode::BlockIf(n) => n.id,
		IRNode::BlockEach(n) => n.id,
		IRNode::Fragment(n) => n.id,
	}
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

fn is_node_static(node: &IRNode) -> bool {
	match node {
		IRNode::Text(_) => true,
		IRNode::Element(n) => n.is_static,
		IRNode::Fragment(_) => false,
		IRNode::ReactiveText(_) => false,
		IRNode::Component(_) => false,
		IRNode::BlockIf(_) => false,
		IRNode::BlockEach(_) => false,
		IRNode::Slot(_) => false,
	}
}
