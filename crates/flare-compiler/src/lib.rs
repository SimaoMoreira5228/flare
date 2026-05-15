pub mod analyzer;
pub mod codegen;
pub mod ir;
pub mod optimizer;
pub mod parser;
pub mod remote;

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
		match source {
			SourceFile::Jsx(_) | SourceFile::Fl(_) => {
				let component = parser::parse(source)?;
				let analysis = analyzer::analyze(component)?;
				let optimized = if self.optimize {
					optimizer::optimize(analysis)?
				} else {
					optimizer::OptimizedIR::from_analysis(analysis)
				};
				codegen::codegen(optimized, self.target)
			}
			SourceFile::Remote(input) => {
				let functions = remote::parse_remote(&input)?;
				let js_code = remote::generate_client_wrappers(&functions);
				let dts_code = Some(remote::generate_type_declarations(&functions));
				Ok(CodegenOutput {
					js_code,
					dts_code,
					css_code: None,
				})
			}
		}
	}

	pub fn compile_all(&self, sources: Vec<SourceFile>) -> Vec<Result<CodegenOutput>> {
		use rayon::prelude::*;
		sources.into_par_iter().map(|s| self.compile(s)).collect()
	}
}
