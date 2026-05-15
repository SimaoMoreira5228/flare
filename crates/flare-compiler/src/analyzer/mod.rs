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

	let mut walk = |node: &IRNode| {
		let nid = node.id();
		let deps = resolve_node_dependencies(node, &signal_names);
		let n_idx = dep_graph.add_node(DepNode::IRNode(nid));
		node_to_graph.insert(nid, n_idx);
		for &dep_signal_id in &deps {
			if let Some(&sig_idx) = node_to_graph.get(&dep_signal_id) {
				dep_graph.add_edge(
					sig_idx,
					n_idx,
					DepEdge {
						reader_node: nid,
						weight: DepEdgeKind::SignalRead,
					},
				);
			}
		}
		if deps.is_empty()
			&& (matches!(node, IRNode::Text(_))
				|| match node {
					IRNode::Element(n) => n.is_static && n.children.is_empty(),
					_ => false,
				}) {
			static_nodes.insert(nid);
		}
	};

	walk_tree(&component.root, &mut walk);

	for d in &component.derived {
		if let Some(&d_idx) = node_to_graph.get(&d.id) {
			let deps = extract_signal_ids_from_expr(&d.body, &signal_names);
			for &dep_sig_id in &deps {
				if let Some(&sig_idx) = node_to_graph.get(&dep_sig_id) {
					dep_graph.add_edge(
						sig_idx,
						d_idx,
						DepEdge {
							reader_node: d.id,
							weight: DepEdgeKind::SignalRead,
						},
					);
				}
			}
		}
	}

	for e in &component.effects {
		if let Some(&e_idx) = node_to_graph.get(&e.id) {
			let deps = extract_signal_ids_from_expr(&e.body, &signal_names);
			for &dep_sig_id in &deps {
				if let Some(&sig_idx) = node_to_graph.get(&dep_sig_id) {
					dep_graph.add_edge(
						sig_idx,
						e_idx,
						DepEdge {
							reader_node: e.id,
							weight: DepEdgeKind::EffectTrigger,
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

fn walk_tree<F>(nodes: &[IRNode], f: &mut F)
where
	F: FnMut(&IRNode),
{
	for node in nodes {
		f(node);
		match node {
			IRNode::Element(n) => walk_tree(&n.children, f),
			IRNode::Component(n) => walk_tree(&n.children, f),
			IRNode::Fragment(n) => walk_tree(&n.children, f),
			IRNode::BlockIf(n) => {
				walk_tree(&n.consequent, f);
				walk_tree(&n.alternate, f);
			}
			IRNode::BlockEach(n) => walk_tree(&n.body, f),
			IRNode::Slot(n) => walk_tree(&n.fallback, f),
			_ => {}
		}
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

fn is_signal_referenced(expr: &str, name: &str) -> bool {
	if name.is_empty() || expr.is_empty() {
		return false;
	}
	let expr_bytes = expr.as_bytes();
	let mut search = 0;
	while let Some(pos) = expr[search..].find(name) {
		let abs = search + pos;
		let after = abs + name.len();
		let before_ok = abs == 0 || !is_ident_char(expr_bytes[abs - 1]);
		let after_ok = after >= expr_bytes.len() || !is_ident_char(expr_bytes[after]);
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

// SAFETY: JSX/fl identifiers are ASCII — `$`, `_`, alphanumeric
fn is_ident_char(c: u8) -> bool {
	c.is_ascii_alphanumeric() || c == b'_' || c == b'$'
}
