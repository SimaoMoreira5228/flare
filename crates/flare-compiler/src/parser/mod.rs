pub mod jsx;

use miette::Result;

use crate::ir::ComponentIR;

pub enum SourceFile {
	Jsx(String),
	Fl(String),
}

pub fn parse(source: SourceFile) -> Result<ComponentIR> {
	match source {
		SourceFile::Jsx(input) => jsx::parse_jsx(&input),
		SourceFile::Fl(_) => miette::bail!(".fl parser not yet implemented (v0.2 target)"),
	}
}
