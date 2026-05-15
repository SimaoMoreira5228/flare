pub mod fl;
pub mod jsx;
pub mod lex;

use miette::Result;

use crate::ir::ComponentIR;

pub enum SourceFile {
	Jsx { path: String, content: String },
	Fl { path: String, content: String },
	Remote { path: String, content: String },
}

pub fn parse(source: SourceFile) -> Result<ComponentIR> {
	match source {
		SourceFile::Jsx { content, .. } => jsx::parse_jsx(&content),
		SourceFile::Fl { content, .. } => fl::parse_fl(&content),
		SourceFile::Remote { .. } => panic!("Remote files use compile_remote, not parse"),
	}
}
