use super::lex::Parser;

pub enum ExprKind {
	Call {
		callee: String,
		args: Vec<String>,
	},
	Ident(String),
	Other,
}

impl Parser<'_> {
	pub fn parse_expr_type(&mut self) -> ExprKind {
		self.skip_ws();
		let ident = self.read_ident();
		if ident.is_empty() {
			return ExprKind::Other;
		}
		self.skip_ws();
		if self.peek() == Some('(') {
			self.advance();
			let mut args = Vec::new();
			let mut depth = 1i32;
			let mut current = String::new();
			while self.pos < self.chars.len() && depth > 0 {
				match self.chars[self.pos] {
					'(' => {
						depth += 1;
						current.push('(');
						self.pos += 1;
					}
					')' => {
						depth -= 1;
						if depth == 0 {
							args.push(current.trim().to_string());
						} else {
							// HACK: detect `() =>` arrow params. When `)` decrements

							let mut look = self.pos + 1;
							while look < self.chars.len() && (self.chars[look] == ' ' || self.chars[look] == '\t') {
								look += 1;
							}
							let is_arrow =
								look + 1 < self.chars.len() && self.chars[look] == '=' && self.chars[look + 1] == '>';

							if is_arrow {
								current.pop();
								if let Some(open) = current.rfind('(') {
									current.truncate(open);
								}

								self.pos += 1;
								while self.pos < self.chars.len()
									&& (self.chars[self.pos] == ' ' || self.chars[self.pos] == '\t')
								{
									self.pos += 1;
								}
								if self.pos + 1 < self.chars.len()
									&& self.chars[self.pos] == '='
									&& self.chars[self.pos + 1] == '>'
								{
									self.pos += 2;
								}
								while self.pos < self.chars.len()
									&& (self.chars[self.pos] == ' ' || self.chars[self.pos] == '\t')
								{
									self.pos += 1;
								}
							} else {
								current.push(')');
								self.pos += 1;
							}
						}
					}
					',' if depth == 1 => {
						args.push(current.trim().to_string());
						current.clear();
						self.pos += 1;
					}
					c => {
						current.push(c);
						self.pos += 1;
					}
				}
			}
			return ExprKind::Call { callee: ident, args };
		}
		ExprKind::Ident(ident)
	}
}
