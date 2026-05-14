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
}

impl JsxLower {
	pub fn new() -> Self {
		Self {
			nodes: Vec::new(),
			signals: Vec::new(),
			derived: Vec::new(),
			effects: Vec::new(),
			styles: Vec::new(),
			slots: Vec::new(),
			exports: Vec::new(),
			next_id: 1,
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
			nodes: self.nodes,
			signals: self.signals,
			derived: self.derived,
			effects: self.effects,
			styles: self.styles,
			slots: self.slots,
			exports: self.exports,
		}
	}
}
