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
pub struct DependencyGraph {
	pub signal_readers: Vec<(NodeId, Vec<NodeId>)>,
	pub derived_readers: Vec<(NodeId, Vec<NodeId>)>,
}
