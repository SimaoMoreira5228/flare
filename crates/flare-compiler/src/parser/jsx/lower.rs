use crate::ir::*;

pub struct JsxLower {
	pub root: Vec<IRNode>,
	pub signals: Vec<SignalDecl>,
	pub derived: Vec<DerivedDecl>,
	pub effects: Vec<EffectDecl>,
	pub awaits: Vec<AwaitDecl>,
	pub imports: Vec<String>,
	pub raw_js: Vec<String>,
	pub styles: Vec<ScopedStyle>,
	pub next_id: NodeId,
	pub source: String,
	pub resumable: bool,
}

impl JsxLower {
	pub fn new(source: &str) -> Self {
		Self {
			root: Vec::new(),
			signals: Vec::new(),
			derived: Vec::new(),
			effects: Vec::new(),
			awaits: Vec::new(),
			imports: Vec::new(),
			raw_js: Vec::new(),
			styles: Vec::new(),
			next_id: 1,
			source: source.to_string(),
			resumable: false,
		}
	}

	pub fn next_id(&mut self) -> NodeId {
		let id = self.next_id;
		self.next_id += 1;
		id
	}

	pub fn set_resumable(&mut self, val: bool) {
		self.resumable = val;
	}

	pub fn into_ir(self) -> ComponentIR {
		ComponentIR {
			source: self.source,
			root: self.root,
			signals: self.signals,
			derived: self.derived,
			effects: self.effects,
			awaits: self.awaits,
			imports: self.imports,
			raw_js: self.raw_js,
			styles: self.styles,
			resumable: self.resumable,
		}
	}

	pub fn take_ir(&mut self) -> ComponentIR {
		ComponentIR {
			source: std::mem::take(&mut self.source),
			root: std::mem::take(&mut self.root),
			signals: std::mem::take(&mut self.signals),
			derived: std::mem::take(&mut self.derived),
			effects: std::mem::take(&mut self.effects),
			awaits: std::mem::take(&mut self.awaits),
			imports: std::mem::take(&mut self.imports),
			raw_js: std::mem::take(&mut self.raw_js),
			styles: std::mem::take(&mut self.styles),
			resumable: self.resumable,
		}
	}
}
