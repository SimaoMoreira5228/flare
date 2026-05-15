pub mod analyzer;
pub mod codegen;
pub mod ir;
pub mod optimizer;
pub mod parser;

use codegen::{BuildTarget, CodegenOutput};
use miette::Result;
use parser::SourceFile;

#[derive(Debug, Clone)]
pub struct Compiler {
	target: BuildTarget,
	optimize: bool,
}

impl Default for Compiler {
	fn default() -> Self {
		Self {
			target: BuildTarget::Client,
			optimize: true,
		}
	}
}

impl Compiler {
	pub fn new() -> Self {
		Self::default()
	}

	pub fn target(mut self, target: BuildTarget) -> Self {
		self.target = target;
		self
	}

	pub fn optimize(mut self, enable: bool) -> Self {
		self.optimize = enable;
		self
	}

	pub fn compile(&self, source: SourceFile) -> Result<CodegenOutput> {
		let component = parser::parse(source)?;
		let analysis = analyzer::analyze(component)?;
		let optimized = if self.optimize {
			optimizer::optimize(analysis)?
		} else {
			optimizer::OptimizedIR::from_analysis(analysis)
		};
		codegen::codegen(optimized, self.target)
	}

	pub fn compile_all(&self, sources: Vec<SourceFile>) -> Vec<Result<CodegenOutput>> {
		use rayon::prelude::*;
		sources.into_par_iter().map(|s| self.compile(s)).collect()
	}
}
