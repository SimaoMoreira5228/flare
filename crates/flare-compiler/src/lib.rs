pub mod analyzer;
pub mod codegen;
pub mod ir;
pub mod optimizer;
pub mod parser;

use miette::Result;

pub fn compile(source: parser::SourceFile) -> Result<codegen::CodegenOutput> {
	let component = parser::parse(source)?;
	let analysis = analyzer::analyze(component)?;
	let optimized = optimizer::optimize(analysis)?;
	let output = codegen::codegen(optimized)?;
	Ok(output)
}

pub fn compile_all(sources: Vec<parser::SourceFile>) -> Vec<Result<codegen::CodegenOutput>> {
	use rayon::prelude::*;
	sources.into_par_iter().map(compile).collect()
}
