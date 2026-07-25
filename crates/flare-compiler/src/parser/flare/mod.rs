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
			if self.starts_with("<style") {
				style::parse_style_block(self, source)?;
			} else if self.peek() == Some('<') {
				template::parse_template(self, source)?;
			} else {
				self.parse_js_statement(source)?;
			}
		}
		Ok(self.lowerer.take_ir())
	}

	fn parse_js_statement(&mut self, _source: &str) -> Result<()> {
		self.skip_ws();
		if self.pos >= self.chars.len() {
			return Ok(());
		}

		if self.starts_with("let ")
			|| self.starts_with("const ")
			|| self.starts_with("var ")
			|| self.starts_with("$effect")
			|| self.starts_with("flare_effect")
		{
			script::parse_declarations(self)?;
			return Ok(());
		}

		if self.starts_with("import ") {
			let start = self.pos;
			while self.pos < self.chars.len() {
				let c = self.chars[self.pos];
				if c == ';' {
					self.pos += 1;
					break;
				}
				if c == '\n' || c == '\r' {
					break;
				}
				self.pos += 1;
			}
			let stmt: String = self.chars[start..self.pos].iter().collect();
			self.lowerer.imports.push(stmt.trim().trim_end_matches(';').to_string());
			return Ok(());
		}

		let kw: String = (0..9).filter_map(|i| self.peek_nth(i)).collect();
		match () {
			_ if kw.starts_with("if ") || kw.starts_with("if(") => {
				self.advance_n(2);
				template::block::parse_if_statement(self, None)?;
				Ok(())
			}
			_ if kw.starts_with("for ") || kw.starts_with("for(") => {
				self.advance_n(3);
				template::block::parse_for_statement(self, None)?;
				Ok(())
			}
			_ if kw.starts_with("while ") || kw.starts_with("while(") => {
				self.advance_n(5);
				template::block::parse_while_statement(self, None)?;
				Ok(())
			}
			_ if kw.starts_with("switch ") || kw.starts_with("switch(") => {
				self.advance_n(6);
				template::block::parse_switch_statement(self, None)?;
				Ok(())
			}
			_ => {
				let start = self.pos;
				let mut depth = 0i32;
				while self.pos < self.chars.len() {
					let c = self.chars[self.pos];
					match c {
						';' if depth == 0 => {
							self.pos += 1;
							break;
						}
						'\n' | '\r' if depth == 0 => {
							break;
						}
						'<' if depth == 0 => {
							break;
						}
						'{' | '(' | '[' => {
							depth += 1;
							self.pos += 1;
						}
						'}' | ')' | ']' => {
							depth -= 1;
							self.pos += 1;
						}
						_ => {
							self.pos += 1;
						}
					}
				}
				let stmt: String = self.chars[start..self.pos].iter().collect();
				let trimmed = stmt.trim().trim_end_matches(';').to_string();
				if !trimmed.is_empty() {
					if trimmed == "export const hydration = 'resumable'"
						|| trimmed == r#"export const hydration = "resumable""# {
						self.lowerer.set_resumable(true);
					} else {
						self.lowerer.raw_js.push(trimmed);
					}
				}
				Ok(())
			}
		}
	}

	fn advance_n(&mut self, n: usize) {
		for _ in 0..n {
			self.advance();
		}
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

	fn expect_advance(&mut self) -> Result<char> {
		lex::advance(&self.chars, &mut self.pos)
			.ok_or_else(|| miette::miette!("Unexpected end of input at position {}", self.pos))
	}

	fn skip_ws(&mut self) {
		lex::skip_ws(&self.chars, &mut self.pos)
	}

	fn starts_with(&self, s: &str) -> bool {
		lex::starts_with(&self.chars, self.pos, s)
	}

	fn expect_char(&mut self, expected: char) -> Result<()> {
		lex::skip_ws(&self.chars, &mut self.pos);
		match lex::advance(&self.chars, &mut self.pos) {
			Some(c) if c == expected => Ok(()),
			Some(c) => {
				let pos = self.pos - 1;
				Err(crate::parser::error::expected_char(&self.lowerer.source, pos, expected, c))?
			}
			None => {
				let pos = self.pos;
				Err(crate::parser::error::expected_eof(&self.lowerer.source, pos, expected))?
			}
		}
	}

	fn read_ident(&mut self) -> String {
		lex::read_ident(&self.chars, &mut self.pos)
	}
}
