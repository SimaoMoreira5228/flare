use petgraph::stable_graph::{NodeIndex, StableDiGraph};
use serde::{Deserialize, Serialize};

use super::types::NodeId;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DepEdge {
	pub reader_node: NodeId,
	pub weight: DepEdgeKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DepEdgeKind {
	SignalRead,
	DerivedRead,
	EffectTrigger,
	AttrBinding,
	EventBinding,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DepNode {
	Signal(NodeId),
	Derived(NodeId),
	Effect(NodeId),
	IRNode(NodeId),
}

/// WARN: DepGraph nodes reference IR nodes by NodeId, not by index into a flat vec
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DepGraph(StableDiGraph<DepNode, DepEdge>);

impl DepGraph {
	pub fn new() -> Self {
		Self(StableDiGraph::new())
	}

	pub fn add_node(&mut self, n: DepNode) -> NodeIndex {
		self.0.add_node(n)
	}

	pub fn add_edge(&mut self, f: NodeIndex, t: NodeIndex, e: DepEdge) {
		self.0.add_edge(f, t, e);
	}

	pub fn node_indices(&self) -> impl Iterator<Item = NodeIndex> + '_ {
		self.0.node_indices()
	}

	pub fn neighbors_directed(&self, start: NodeIndex, dir: petgraph::Direction) -> impl Iterator<Item = NodeIndex> + '_ {
		self.0.neighbors_directed(start, dir)
	}

	pub fn has_cycle(&self) -> bool {
		petgraph::algo::is_cyclic_directed(&self.0)
	}

	pub fn signal_readers(&self, signal_id: NodeId) -> Vec<NodeId> {
		let sig_idx = match self
			.0
			.node_indices()
			.find(|i| matches!(self.0[*i], DepNode::Signal(id) if id == signal_id))
		{
			Some(idx) => idx,
			None => return vec![],
		};
		self.0
			.neighbors_directed(sig_idx, petgraph::Direction::Outgoing)
			.filter_map(|n| match self.0[n] {
				DepNode::IRNode(id) => Some(id),
				_ => None,
			})
			.collect()
	}

	pub fn topological_order(&self) -> Option<Vec<NodeIndex>> {
		petgraph::algo::toposort(&self.0, None).ok()
	}
}

impl Default for DepGraph {
	fn default() -> Self {
		Self::new()
	}
}
