use crate::ir::*;

pub struct JsxLower {
	pub root: Vec<IRNode>,
	pub signals: Vec<SignalDecl>,
	pub derived: Vec<DerivedDecl>,
	pub effects: Vec<EffectDecl>,
	pub styles: Vec<ScopedStyle>,
	pub exports: Vec<String>,
	pub next_id: NodeId,
	pub source: String,
}

impl JsxLower {
	pub fn new(source: &str) -> Self {
		Self {
			root: Vec::new(),
			signals: Vec::new(),
			derived: Vec::new(),
			effects: Vec::new(),
			styles: Vec::new(),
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
			root: self.root,
			signals: self.signals,
			derived: self.derived,
			effects: self.effects,
			styles: self.styles,
			exports: self.exports,
		}
	}

	pub fn take_ir(&mut self) -> ComponentIR {
		ComponentIR {
			id: String::new(),
			source: std::mem::take(&mut self.source),
			root: std::mem::take(&mut self.root),
			signals: std::mem::take(&mut self.signals),
			derived: std::mem::take(&mut self.derived),
			effects: std::mem::take(&mut self.effects),
			styles: std::mem::take(&mut self.styles),
			exports: std::mem::take(&mut self.exports),
		}
	}
}
