pub mod fl;
pub mod jsx;
pub mod lex;

use miette::Result;

use crate::ir::ComponentIR;

pub enum SourceFile {
	Jsx(String),
	Fl(String),
	Remote(String),
}

pub fn parse(source: SourceFile) -> Result<ComponentIR> {
	match source {
		SourceFile::Jsx(input) => jsx::parse_jsx(&input),
		SourceFile::Fl(input) => fl::parse_fl(&input),
		SourceFile::Remote(_) => panic!("Remote files use compile_remote, not parse"),
	}
}
