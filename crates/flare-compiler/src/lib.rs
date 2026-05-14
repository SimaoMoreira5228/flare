pub mod analyzer;
pub mod codegen;
pub mod ir;
pub mod optimizer;
pub mod parser;

use anyhow::Result;

pub fn compile(source: parser::SourceFile) -> Result<codegen::CodegenOutput> {
	let component = parser::parse(source)?;
	let analysis = analyzer::analyze(component)?;
	let optimized = optimizer::optimize(analysis)?;
	let output = codegen::codegen(optimized)?;
	Ok(output)
}
