use crate::ir::*;

pub struct JsxLower {
	pub nodes: Vec<IRNode>,
	pub signals: Vec<SignalDecl>,
	pub derived: Vec<DerivedDecl>,
	pub effects: Vec<EffectDecl>,
	pub styles: Vec<ScopedStyle>,
	pub slots: Vec<SlotDecl>,
	pub exports: Vec<String>,
	pub next_id: NodeId,
	pub source: String,
}

impl JsxLower {
	pub fn new(source: &str) -> Self {
		Self {
			nodes: Vec::new(),
			signals: Vec::new(),
			derived: Vec::new(),
			effects: Vec::new(),
			styles: Vec::new(),
			slots: Vec::new(),
			exports: Vec::new(),
			next_id: 1,
			source: source.to_string(),
		}
	}

	pub fn next_id(&mut self) -> NodeId {
		let id = self.next_id;
		self.next_id += 1;
		id
	}

	pub fn into_ir(self) -> ComponentIR {
		ComponentIR {
			id: String::new(),
			source: self.source,
			nodes: self.nodes,
			signals: self.signals,
			derived: self.derived,
			effects: self.effects,
			styles: self.styles,
			slots: self.slots,
			exports: self.exports,
		}
	}

	pub fn take_ir(&mut self) -> ComponentIR {
		let id = String::new();
		let source = std::mem::take(&mut self.source);
		let nodes = std::mem::take(&mut self.nodes);
		let signals = std::mem::take(&mut self.signals);
		let derived = std::mem::take(&mut self.derived);
		let effects = std::mem::take(&mut self.effects);
		let styles = std::mem::take(&mut self.styles);
		let slots = std::mem::take(&mut self.slots);
		let exports = std::mem::take(&mut self.exports);
		ComponentIR {
			id,
			source,
			nodes,
			signals,
			derived,
			effects,
			styles,
			slots,
			exports,
		}
	}
}
