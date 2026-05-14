pub mod element;
pub mod expr;
pub mod lex;
pub mod lower;
pub mod top;

use miette::Result;

use crate::ir::ComponentIR;

pub fn parse_jsx(source: &str) -> Result<ComponentIR> {
	let mut p = lex::Parser::new(source);
	p.parse_component()
}
