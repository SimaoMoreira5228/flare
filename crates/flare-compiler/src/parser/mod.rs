pub mod error;
pub mod flare;
pub mod jsx;
pub mod lex;
pub mod md;

use miette::Result;

use crate::ir::ComponentIR;

pub enum SourceFile {
	Jsx {
		path: String,
		content: String,
	},
	Flare {
		path: String,
		content: String,
	},
	Md {
		path: String,
		content: String,
	},
	Remote {
		path: String,
		content: String,
	},
}

pub fn parse(source: SourceFile) -> Result<ComponentIR> {
	match source {
		SourceFile::Jsx { content, .. } => jsx::parse_jsx(&content),
		SourceFile::Flare { content, .. } => flare::parse_flare(&content),
		SourceFile::Md { content, .. } => md::parse_md(&content),
		SourceFile::Remote { .. } => panic!("Remote files use compile_remote, not parse"),
	}
}
