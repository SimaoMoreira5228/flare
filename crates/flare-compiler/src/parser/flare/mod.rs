pub mod script;
pub mod style;
pub mod template;

use miette::Result;

use crate::ir::*;
use crate::parser::jsx::lower::JsxLower;
use crate::parser::lex;

pub fn parse_flare(source: &str) -> Result<ComponentIR> {
	let lowerer = JsxLower::new(source);
	let mut p = FlParser {
		lowerer,
		pos: 0,
		chars: source.chars().collect(),
	};
	p.parse_all(source)
}

pub struct FlParser {
	pub lowerer: JsxLower,
	pub pos: usize,
	pub chars: Vec<char>,
}

impl FlParser {
	fn parse_all(&mut self, source: &str) -> Result<ComponentIR> {
		loop {
			self.skip_ws();
			if self.pos >= self.chars.len() {
				break;
			}
			if self.starts_with("<script") {
				script::parse_script_block(self, source)?;
			} else if self.starts_with("<style") {
				style::parse_style_block(self, source)?;
			} else if self.starts_with("</") {
				while self.peek().is_some() && self.peek() != Some('>') {
					self.advance();
				}
				if self.peek() == Some('>') {
					self.advance();
				}
			} else if self.starts_with("let ") || self.starts_with("const ") || self.starts_with("$effect") {
				script::parse_declarations(self)?;
			} else {
				template::parse_template(self, source)?;
			}
		}
		Ok(self.lowerer.take_ir())
	}

	fn peek(&self) -> Option<char> {
		lex::peek(&self.chars, self.pos)
	}

	fn peek_nth(&self, n: usize) -> Option<char> {
		lex::peek_nth(&self.chars, self.pos, n)
	}

	fn advance(&mut self) -> Option<char> {
		lex::advance(&self.chars, &mut self.pos)
	}

	fn skip_ws(&mut self) {
		lex::skip_ws(&self.chars, &mut self.pos)
	}

	fn starts_with(&self, s: &str) -> bool {
		lex::starts_with(&self.chars, self.pos, s)
	}

	fn expect_char(&mut self, expected: char) -> Result<()> {
		lex::expect_char(&self.chars, &mut self.pos, expected)
	}

	fn read_ident(&mut self) -> String {
		lex::read_ident(&self.chars, &mut self.pos)
	}
}
