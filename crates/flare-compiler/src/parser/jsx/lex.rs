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
		self.chars.get(self.pos).copied()
	}

	pub fn peek_nth(&self, n: usize) -> Option<char> {
		self.chars.get(self.pos + n).copied()
	}

	pub fn advance(&mut self) -> Option<char> {
		let c = self.chars.get(self.pos).copied();
		self.pos += 1;
		c
	}

	pub fn skip_ws(&mut self) {
		while let Some(c) = self.peek() {
			if c == ' ' || c == '\t' || c == '\n' || c == '\r' {
				self.advance();
			} else {
				break;
			}
		}
	}

	pub fn expect_char(&mut self, expected: char) -> miette::Result<()> {
		self.skip_ws();
		match self.advance() {
			Some(c) if c == expected => Ok(()),
			Some(c) => miette::bail!("Expected '{}', found '{}' at pos {}", expected, c, self.pos),
			None => miette::bail!("Expected '{}', got EOF", expected),
		}
	}

	pub fn starts_with(&self, s: &str) -> bool {
		let sc: Vec<char> = s.chars().collect();
		if self.pos + sc.len() > self.chars.len() {
			return false;
		}
		for (i, c) in sc.iter().enumerate() {
			if self.chars[self.pos + i] != *c {
				return false;
			}
		}
		let next = self.pos + sc.len();
		if next < self.chars.len() {
			let after = self.chars[next];
			if after.is_alphanumeric() || after == '_' || after == '$' {
				return false;
			}
		}
		true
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
			miette::bail!("Unmatched parenthesis");
		}
		Ok(())
	}

	pub fn read_ident(&mut self) -> String {
		self.skip_ws();
		let mut s = String::new();
		while let Some(c) = self.peek() {
			if c.is_alphanumeric() || c == '_' || c == '$' {
				s.push(c);
				self.advance();
			} else {
				break;
			}
		}
		s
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
