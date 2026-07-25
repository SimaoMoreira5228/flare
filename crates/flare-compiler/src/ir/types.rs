use serde::{Deserialize, Serialize};

pub type NodeId = u32;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq)]
pub struct Span {
	pub start: usize,
	pub end: usize,
}

impl From<(usize, usize)> for Span {
	fn from(val: (usize, usize)) -> Self {
		Self {
			start: val.0,
			end: val.1,
		}
	}
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ComponentIR {
	pub source: String,
	pub root: Vec<IRNode>,
	pub signals: Vec<SignalDecl>,
	pub derived: Vec<DerivedDecl>,
	pub effects: Vec<EffectDecl>,
	pub awaits: Vec<AwaitDecl>,
	pub imports: Vec<String>,
	pub raw_js: Vec<String>,
	pub styles: Vec<ScopedStyle>,
	pub resumable: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SignalDecl {
	pub id: NodeId,
	pub name: String,
	pub initial_value: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DerivedDecl {
	pub id: NodeId,
	pub name: String,
	pub body: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EffectDecl {
	pub id: NodeId,
	pub body: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AwaitDecl {
	pub id: NodeId,
	pub name: String,
	pub body: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScopedStyle {
	pub hash: String,
	pub css: String,
	pub global: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum IRNode {
	Element(ElementNode),
	Text(TextNode),
	ReactiveText(ReactiveTextNode),
	UnsafeHtml(UnsafeHtmlNode),
	Component(ComponentNode),
	Slot(SlotNode),
	BlockIf(BlockIf),
	BlockEach(BlockEach),
	BlockAwait(BlockAwait),
	BlockWhile(BlockWhile),
	BlockSwitch(BlockSwitch),
	Fragment(FragmentNode),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnsafeHtmlNode {
	pub id: NodeId,
	pub expression: String,
	pub span: Span,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ElementNode {
	pub id: NodeId,
	pub tag: String,
	pub attrs: Vec<Attribute>,
	pub spreads: Vec<String>,
	pub key: Option<String>,
	pub children: Vec<IRNode>,
	pub is_static: bool,
	pub span: Span,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextNode {
	pub id: NodeId,
	pub value: String,
	pub span: Span,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReactiveTextNode {
	pub id: NodeId,
	pub expression: String,
	pub span: Span,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentNode {
	pub id: NodeId,
	pub name: String,
	pub props: Vec<PropAssignment>,
	pub children: Vec<IRNode>,
	pub client_directive: Option<ClientDirective>,
	pub span: Span,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlotNode {
	pub id: NodeId,
	pub name: Option<String>,
	pub fallback: Vec<IRNode>,
	pub span: Span,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockIf {
	pub id: NodeId,
	pub condition: String,
	pub consequent: Vec<IRNode>,
	pub alternate: Vec<IRNode>,
	pub span: Span,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockEach {
	pub id: NodeId,
	pub iterable: String,
	pub item_name: String,
	pub index_name: Option<String>,
	pub key_name: Option<String>,
	pub body: Vec<IRNode>,
	pub span: Span,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockAwait {
	pub id: NodeId,
	pub expression: String,
	pub pending: Vec<IRNode>,
	pub then_name: Option<String>,
	pub then_body: Vec<IRNode>,
	pub catch_name: Option<String>,
	pub catch_body: Vec<IRNode>,
	pub span: Span,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockWhile {
	pub id: NodeId,
	pub condition: String,
	pub body: Vec<IRNode>,
	pub span: Span,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwitchCase {
	pub value: Option<String>,
	pub body: Vec<IRNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockSwitch {
	pub id: NodeId,
	pub expression: String,
	pub cases: Vec<SwitchCase>,
	pub span: Span,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FragmentNode {
	pub id: NodeId,
	pub children: Vec<IRNode>,
	pub span: Span,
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
	},
	Event {
		event: String,
		handler: String,
	},
	Spread(String),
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
