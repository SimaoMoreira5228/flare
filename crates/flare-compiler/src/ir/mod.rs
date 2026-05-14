use petgraph::stable_graph::{NodeIndex, StableDiGraph};
use serde::{Deserialize, Serialize};

pub type NodeId = u32;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentIR {
	pub id: String,
	pub nodes: Vec<IRNode>,
	pub signals: Vec<SignalDecl>,
	pub derived: Vec<DerivedDecl>,
	pub effects: Vec<EffectDecl>,
	pub styles: Vec<ScopedStyle>,
	pub slots: Vec<SlotDecl>,
	pub exports: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignalDecl {
	pub id: NodeId,
	pub name: String,
	pub initial_value: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DerivedDecl {
	pub id: NodeId,
	pub name: String,
	pub dependencies: Vec<NodeId>,
	pub body: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EffectDecl {
	pub id: NodeId,
	pub dependencies: Vec<NodeId>,
	pub body: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScopedStyle {
	pub hash: String,
	pub css: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlotDecl {
	pub name: Option<String>,
	pub node_id: NodeId,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum IRNode {
	Element(ElementNode),
	Text(TextNode),
	ReactiveText(ReactiveTextNode),
	Component(ComponentNode),
	Slot(SlotNode),
	BlockIf(BlockIf),
	BlockEach(BlockEach),
	Fragment(FragmentNode),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ElementNode {
	pub id: NodeId,
	pub tag: String,
	pub attrs: Vec<Attribute>,
	pub children: Vec<NodeId>,
	pub is_static: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextNode {
	pub id: NodeId,
	pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReactiveTextNode {
	pub id: NodeId,
	pub expression: String,
	pub dependencies: Vec<NodeId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentNode {
	pub id: NodeId,
	pub name: String,
	pub props: Vec<PropAssignment>,
	pub children: Vec<NodeId>,
	pub client_directive: Option<ClientDirective>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlotNode {
	pub id: NodeId,
	pub name: Option<String>,
	pub fallback: Vec<NodeId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockIf {
	pub id: NodeId,
	pub condition: String,
	pub dependencies: Vec<NodeId>,
	pub consequent: Vec<NodeId>,
	pub alternate: Vec<NodeId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockEach {
	pub id: NodeId,
	pub iterable: String,
	pub item_name: String,
	pub index_name: Option<String>,
	pub dependencies: Vec<NodeId>,
	pub body: Vec<NodeId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FragmentNode {
	pub id: NodeId,
	pub children: Vec<NodeId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Attribute {
	pub name: String,
	pub value: AttrValue,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AttrValue {
	Static(String),
	Dynamic {
		expression: String,
		dependencies: Vec<NodeId>,
	},
	Event {
		event: String,
		handler: String,
		dependencies: Vec<NodeId>,
	},
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PropAssignment {
	pub name: String,
	pub value: AttrValue,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ClientDirective {
	Load,
	Visible,
	Idle,
	Media(String),
}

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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DepGraph(StableDiGraph<DepNode, DepEdge>);

impl DepGraph {
	pub fn new() -> Self {
		Self(StableDiGraph::new())
	}

	pub fn add_node(&mut self, node: DepNode) -> NodeIndex {
		self.0.add_node(node)
	}

	pub fn add_edge(&mut self, from: NodeIndex, to: NodeIndex, edge: DepEdge) {
		self.0.add_edge(from, to, edge);
	}

	pub fn node_indices(&self) -> impl Iterator<Item = NodeIndex> + '_ {
		self.0.node_indices()
	}

	pub fn neighbors_directed(&self, start: NodeIndex, dir: petgraph::Direction) -> impl Iterator<Item = NodeIndex> + '_ {
		self.0.neighbors_directed(start, dir)
	}

	pub fn get_node(&self, idx: NodeIndex) -> Option<&DepNode> {
		self.0.node_weight(idx)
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

pub fn node_id(node: &IRNode) -> NodeId {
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

pub fn is_node_static(node: &IRNode) -> bool {
	match node {
		IRNode::Text(_) => true,
		IRNode::Element(n) => n.is_static,
		IRNode::Fragment(_) | IRNode::ReactiveText(_) => false,
		IRNode::Component(_) | IRNode::BlockIf(_) => false,
		IRNode::BlockEach(_) | IRNode::Slot(_) => false,
	}
}
