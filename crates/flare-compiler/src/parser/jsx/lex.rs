use crate::parser::lex;

pub struct Parser<'a> {
	pub chars: Vec<char>,
	pub pos: usize,
	pub source: &'a str,
}

impl<'a> Parser<'a> {
	pub fn new(source: &'a str) -> Self {
		Self {
			chars: source.chars().collect(),
			pos: 0,
			source,
		}
	}

	pub fn peek(&self) -> Option<char> {
		lex::peek(&self.chars, self.pos)
	}

	pub fn peek_nth(&self, n: usize) -> Option<char> {
		lex::peek_nth(&self.chars, self.pos, n)
	}

	pub fn advance(&mut self) -> Option<char> {
		lex::advance(&self.chars, &mut self.pos)
	}

	pub fn skip_ws(&mut self) {
		lex::skip_ws(&self.chars, &mut self.pos)
	}

	pub fn expect_char(&mut self, expected: char) -> miette::Result<()> {
		lex::skip_ws(&self.chars, &mut self.pos);
		match lex::advance(&self.chars, &mut self.pos) {
			Some(c) if c == expected => Ok(()),
			Some(c) => {
				let pos = self.pos - 1;
				Err(crate::parser::error::expected_char(self.source, pos, expected, c))?
			}
			None => {
				let pos = self.pos;
				Err(crate::parser::error::expected_eof(self.source, pos, expected))?
			}
		}
	}

	pub fn starts_with(&self, s: &str) -> bool {
		lex::starts_with_word(&self.chars, self.pos, s)
	}

	pub fn read_ident(&mut self) -> String {
		lex::read_ident(&self.chars, &mut self.pos)
	}

	pub fn skip_to_semicolon_or_brace(&mut self) {
		let mut depth = 0i32;
		while self.pos < self.chars.len() {
			match self.chars[self.pos] {
				'{' => depth += 1,
				'}' if depth > 0 => depth -= 1,
				';' if depth == 0 => {
					self.pos += 1;
					return;
				}
				_ => {}
			}
			self.pos += 1;
		}
	}

	pub fn skip_to_matching_paren(&mut self) -> miette::Result<()> {
		let start = self.pos;
		let mut depth = 1i32;
		while self.pos < self.chars.len() && depth > 0 {
			match self.chars[self.pos] {
				'(' => depth += 1,
				')' => depth -= 1,
				_ => {}
			}
			self.pos += 1;
		}
		if depth != 0 {
			return Err(crate::parser::error::unexpected(self.source, start, "Unmatched parenthesis").into());
		}
		Ok(())
	}

	pub fn read_jsx_tag_name(&mut self) -> String {
		let mut s = String::new();
		while let Some(c) = self.peek() {
			if c.is_alphanumeric() || c == '_' || c == '$' || c == '.' || c == ':' || c == '-' {
				s.push(c);
				self.advance();
			} else {
				break;
			}
		}
		s
	}

	pub fn read_jsx_text(&mut self) -> String {
		let mut s = String::new();
		while let Some(c) = self.peek() {
			if c == '<' || c == '{' {
				break;
			}
			s.push(c);
			self.advance();
		}
		s
	}

	pub fn read_attr_value_string(&mut self) -> String {
		self.skip_ws();
		let quote = match self.peek() {
			Some(q) if q == '"' || q == '\'' => q,
			_ => return String::new(),
		};
		self.advance();
		let mut s = String::new();
		while let Some(c) = self.peek() {
			if c == quote {
				self.advance();
				break;
			}
			s.push(c);
			self.advance();
		}
		s
	}

	pub fn skip_ts_generics(&mut self) {
		if self.peek() != Some('<') {
			return;
		}
		self.advance();
		let mut depth = 1i32;
		while self.pos < self.chars.len() && depth > 0 {
			match self.chars[self.pos] {
				'<' => depth += 1,
				'>' => depth -= 1,
				_ => {}
			}
			self.pos += 1;
		}
	}

	pub fn read_brace_expr(&mut self) -> String {
		self.skip_ws();
		if self.peek() != Some('{') {
			return String::new();
		}
		self.advance();
		let mut depth = 1i32;
		let mut s = String::new();
		while self.pos < self.chars.len() && depth > 0 {
			match self.chars[self.pos] {
				'{' => {
					depth += 1;
					s.push('{');
					self.pos += 1;
				}
				'}' => {
					depth -= 1;
					if depth > 0 {
						s.push('}');
					}
					self.pos += 1;
				}
				c => {
					s.push(c);
					self.pos += 1;
				}
			}
		}
		s
	}
}
