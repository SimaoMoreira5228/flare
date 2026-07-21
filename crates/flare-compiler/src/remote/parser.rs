use miette::Result;

use super::{RemoteFnType, RemoteFunction};

struct Cursor {
	chars: Vec<char>,
	pos: usize,
}

impl Cursor {
	fn new(source: &str) -> Self {
		Cursor {
			chars: source.chars().collect(),
			pos: 0,
		}
	}

	fn done(&self) -> bool {
		self.pos >= self.chars.len()
	}

	fn peek(&self) -> Option<char> {
		self.chars.get(self.pos).copied()
	}

	fn advance(&mut self) -> Option<char> {
		let c = self.chars.get(self.pos).copied();
		self.pos += 1;
		c
	}

	fn skip_ws(&mut self) {
		while self.pos < self.chars.len() {
			match self.chars[self.pos] {
				' ' | '\t' | '\n' | '\r' => self.pos += 1,
				'/' if self.pos + 1 < self.chars.len() && self.chars[self.pos + 1] == '/' => {
					self.pos += 2;
					while self.pos < self.chars.len() && self.chars[self.pos] != '\n' {
						self.pos += 1;
					}
				}
				'/' if self.pos + 1 < self.chars.len() && self.chars[self.pos + 1] == '*' => {
					self.pos += 2;
					while self.pos + 1 < self.chars.len()
						&& !(self.chars[self.pos] == '*' && self.chars[self.pos + 1] == '/')
					{
						self.pos += 1;
					}
					self.pos += 2;
				}
				_ => break,
			}
		}
	}

	fn read_ident(&mut self) -> String {
		let mut s = String::new();
		while self.pos < self.chars.len() {
			let c = self.chars[self.pos];
			if c.is_alphanumeric() || c == '_' || c == '$' {
				s.push(c);
				self.pos += 1;
			} else {
				break;
			}
		}
		s
	}

	fn starts_with(&self, s: &str) -> bool {
		let sc: Vec<char> = s.chars().collect();
		if self.pos + sc.len() > self.chars.len() {
			return false;
		}
		sc.iter().enumerate().all(|(i, c)| self.chars[self.pos + i] == *c)
	}

	fn skip_balanced(&mut self, open: char, close: char) -> Option<usize> {
		let mut depth = 1i32;
		while self.pos < self.chars.len() {
			match self.chars[self.pos] {
				'(' | '[' | '{' if self.chars[self.pos] == open => depth += 1,
				')' | ']' | '}' if self.chars[self.pos] == close => {
					depth -= 1;
					if depth == 0 {
						self.pos += 1;
						return Some(self.pos);
					}
				}
				'/' if self.pos + 1 < self.chars.len() && self.chars[self.pos + 1] == '/' => {
					self.pos += 2;
					while self.pos < self.chars.len() && self.chars[self.pos] != '\n' {
						self.pos += 1;
					}
					continue;
				}
				'/' if self.pos + 1 < self.chars.len() && self.chars[self.pos + 1] == '*' => {
					self.pos += 2;
					while self.pos + 1 < self.chars.len()
						&& !(self.chars[self.pos] == '*' && self.chars[self.pos + 1] == '/')
					{
						self.pos += 1;
					}
					self.pos += 2;
					continue;
				}
				'"' | '\'' => {
					let q = self.chars[self.pos];
					self.pos += 1;
					while self.pos < self.chars.len() && self.chars[self.pos] != q {
						if self.chars[self.pos] == '\\' {
							self.pos += 1;
						}
						self.pos += 1;
					}
					self.pos += 1;
					continue;
				}
				'`' => {
					self.pos += 1;
					while self.pos < self.chars.len() && self.chars[self.pos] != '`' {
						if self.chars[self.pos] == '\\' {
							self.pos += 1;
						}
						self.pos += 1;
					}
					self.pos += 1;
					continue;
				}
				_ => {}
			}
			if self.chars[self.pos] == close && depth == 0 {
				break;
			}
			self.pos += 1;
		}
		if self.pos < self.chars.len() && self.chars[self.pos] == close {
			self.pos += 1;
			return Some(self.pos);
		}
		None
	}

	fn read_parens(&mut self) -> String {
		let start = self.pos;
		self.skip_balanced('(', ')');
		if start < self.pos && self.chars[start] == '(' {
			let inner_start = start + 1;
			let inner_end = if self.pos > 0 { self.pos - 1 } else { self.pos };
			if inner_end > inner_start {
				return self.chars[inner_start..inner_end].iter().collect();
			}
		}
		String::new()
	}

	fn skip_async(&mut self) {
		self.skip_ws();
		if self.starts_with("async") {
			self.pos += 5;
			self.skip_ws();
		}
	}

	fn capture_balanced(&mut self, open: char, close: char) -> String {
		let start = self.pos;
		self.skip_balanced(open, close);
		if self.pos > start + 1 && self.chars[start] == open {
			let inner_start = start + 1;
			let inner_end = self.pos - 1;
			if inner_end > inner_start {
				return self.chars[inner_start..inner_end].iter().collect();
			}
		}
		String::new()
	}

	fn read_params(&mut self) -> String {
		let mut paren_depth = 0i32;
		let start = self.pos;
		self.pos += 1;
		while self.pos < self.chars.len() {
			let c = self.chars[self.pos];
			match c {
				'(' => paren_depth += 1,
				')' => {
					if paren_depth == 0 {
						let end = self.pos;
						return self.chars[start + 1..end].iter().collect();
					}
					paren_depth -= 1;
				}
				'{' => {
					self.skip_balanced('{', '}');
					continue;
				}
				'"' | '\'' => {
					let q = c;
					self.pos += 1;
					while self.pos < self.chars.len() && self.chars[self.pos] != q {
						if self.chars[self.pos] == '\\' {
							self.pos += 1;
						}
						self.pos += 1;
					}
				}
				_ => {}
			}
			self.pos += 1;
		}
		String::new()
	}
}

fn infer_return_type(body: &str, _params_sig: &str) -> Option<String> {
	let mut pos = 0;
	let chars: Vec<char> = body.chars().collect();
	while pos < chars.len() {
		if chars[pos] == '"' || chars[pos] == '\'' {
			let q = chars[pos];
			pos += 1;
			while pos < chars.len() && chars[pos] != q {
				if chars[pos] == '\\' {
					pos += 1;
				}
				pos += 1;
			}
			pos += 1;
			continue;
		}

		if chars[pos] == '`' {
			pos += 1;
			while pos < chars.len() && chars[pos] != '`' {
				if chars[pos] == '\\' {
					pos += 1;
				}
				pos += 1;
			}
			pos += 1;
			continue;
		}

		if pos + 6 < chars.len()
			&& chars[pos] == 'r'
			&& chars[pos + 1] == 'e'
			&& chars[pos + 2] == 't'
			&& chars[pos + 3] == 'u'
			&& chars[pos + 4] == 'r'
			&& chars[pos + 5] == 'n'
			&& (pos + 6 >= chars.len() || !chars[pos + 6].is_alphanumeric())
		{
			pos += 6;
			while pos < chars.len() && (chars[pos] == ' ' || chars[pos] == '\t' || chars[pos] == '\n' || chars[pos] == '\r')
			{
				pos += 1;
			}
			let start = pos;
			let mut depth_semi = 0i32;
			while pos < chars.len() && !(chars[pos] == ';' && depth_semi == 0) && !(chars[pos] == '}' && depth_semi == 0) {
				match chars[pos] {
					'{' | '(' | '[' => depth_semi += 1,
					'}' | ')' | ']' => depth_semi -= 1,
					_ => {}
				}
				pos += 1;
			}
			if pos > start {
				let expr: String = chars[start..pos].iter().collect();
				let t = match expr.trim() {
					s if s == "true" || s == "false" => Some("Promise<boolean>".to_string()),
					s if s.starts_with("await ") => infer_await_type(s, 6).or_else(|| Some("Promise<any>".to_string())),
					s if s.parse::<i64>().is_ok() || s.parse::<f64>().is_ok() => Some("Promise<number>".to_string()),
					s if (s.starts_with('"') && s.ends_with('"'))
						|| (s.starts_with('\'') && s.ends_with('\''))
						|| (s.starts_with('`') && s.ends_with('`')) =>
					{
						Some("Promise<string>".to_string())
					}
					s if s.starts_with('[') => Some("Promise<any[]>".to_string()),
					s if s.starts_with('{') && s.ends_with('}') => Some("Promise<Record<string, any>>".to_string()),
					"null" => Some("Promise<null>".to_string()),
					"" => Some("Promise<void>".to_string()),
					s if s.starts_with("new ") => {
						let name = s[4..].trim().split(['(', ' ', '\t']).next().unwrap_or("");
						match name {
							"Date" => Some("Promise<Date>".to_string()),
							"Map" => Some("Promise<Map<any, any>>".to_string()),
							"Set" => Some("Promise<Set<any>>".to_string()),
							"Error" => Some("Promise<Error>".to_string()),
							_ => Some("Promise<any>".to_string()),
						}
					}
					_ => None,
				};
				if t.is_some() {
					return t;
				}
			}
		}
		pos += 1;
	}
	None
}

fn infer_await_type(s: &str, skip: usize) -> Option<String> {
	let inner = s[skip..].trim();
	if inner.is_empty() {
		return Some("Promise<void>".to_string());
	}

	if inner.starts_with("db.") || inner.starts_with("prisma.") || inner.starts_with("fetch(") || inner.starts_with("$") {
		return None;
	}

	match inner {
		"true" | "false" => Some("Promise<boolean>".to_string()),
		s if s.parse::<i64>().is_ok() || s.parse::<f64>().is_ok() => Some("Promise<number>".to_string()),
		s if (s.starts_with('"') && s.ends_with('"'))
			|| (s.starts_with('\'') && s.ends_with('\''))
			|| (s.starts_with('`') && s.ends_with('`')) =>
		{
			Some("Promise<string>".to_string())
		}
		s if s.starts_with('[') => Some("Promise<any[]>".to_string()),
		s if s.starts_with("null") => Some("Promise<null>".to_string()),
		s if s.starts_with("new ") => {
			let name = s[4..].trim().split(['(', ' ', '\t']).next().unwrap_or("");
			match name {
				"Date" => Some("Promise<Date>".to_string()),
				"Map" => Some("Promise<Map<any, any>>".to_string()),
				"Set" => Some("Promise<Set<any>>".to_string()),
				"Error" => Some("Promise<Error>".to_string()),
				_ => None,
			}
		}
		_ => None,
	}
}

pub fn parse_remote(source: &str, path: &str) -> Result<Vec<RemoteFunction>> {
	let mut functions = Vec::new();
	let path_hash = crate::util::hash_string(path);
	let mut cur = Cursor::new(source);

	while !cur.done() {
		cur.skip_ws();
		if cur.done() {
			break;
		}

		if !cur.starts_with("export const ") && !cur.starts_with("export let ") && !cur.starts_with("export function ") {
			cur.pos += 1;
			continue;
		}

		if cur.starts_with("export function ") {
			cur.pos += 15;
			let name = cur.read_ident();
			if name.is_empty() {
				continue;
			}
			cur.skip_ws();
			let params_sig = if cur.peek() == Some('(') {
				cur.advance();
				cur.read_parens()
			} else {
				String::new()
			};
			cur.skip_ws();
			if cur.peek() == Some('{') {
				cur.skip_balanced('{', '}');
			}
			functions.push(RemoteFunction {
				stable_id: format!("{}_{}", path_hash, name),
				name,
				fn_type: RemoteFnType::Query,
				params_sig,
				return_type: None,
			});
			continue;
		}

		if cur.starts_with("export const ") {
			cur.pos += 13;
		} else if cur.starts_with("export let ") {
			cur.pos += 11;
		} else {
			cur.pos += 1;
			continue;
		}

		let name = cur.read_ident();
		if name.is_empty() {
			continue;
		}
		cur.skip_ws();
		if cur.peek() != Some('=') {
			continue;
		}
		cur.advance();
		cur.skip_ws();

		if cur.peek() == Some(':') {
			cur.advance();
			cur.skip_ws();
			while let Some(c) = cur.peek() {
				if c.is_alphanumeric()
					|| c == '_' || c == '$'
					|| c == '<' || c == '>'
					|| c == ',' || c == '|'
					|| c == '&' || c == '['
					|| c == ']' || c == '.'
					|| c == '{' || c == '}'
				{
					cur.advance();
				} else {
					break;
				}
			}
			if cur.peek() == Some('<') {
				cur.skip_balanced('<', '>');
			}
			cur.skip_ws();
		}

		let callee = cur.read_ident();
		let mut fn_type = match callee.as_str() {
			"query" => Some(RemoteFnType::Query),
			"command" => Some(RemoteFnType::Command),
			"form" => Some(RemoteFnType::Form),
			"prerender" => Some(RemoteFnType::Prerender),
			_ => None,
		};

		if fn_type == Some(RemoteFnType::Query) && cur.starts_with(".live") {
			cur.pos += 5;
			fn_type = Some(RemoteFnType::LiveQuery);
		}
		if fn_type.is_none() {
			continue;
		}

		cur.skip_ws();
		if cur.peek() != Some('(') {
			continue;
		}
		cur.advance();

		cur.skip_async();
		if cur.starts_with("function") {
			cur.pos += 8;
			cur.skip_ws();
		}

		let params_sig = if cur.peek() == Some('(') {
			let sig = cur.read_params();
			cur.skip_ws();
			if cur.starts_with("=>") {
				cur.pos += 2;
				cur.skip_ws();
			}
			sig
		} else {
			cur.read_parens()
		};

		let return_type = if cur.peek() == Some('{') {
			let body_text = cur.capture_balanced('{', '}');
			infer_return_type(&body_text, &params_sig)
		} else {
			None
		};

		cur.skip_ws();
		if cur.peek() == Some(')') {
			cur.advance();
		}

		functions.push(RemoteFunction {
			stable_id: format!("{}_{}", path_hash, name),
			name,
			fn_type: fn_type.unwrap_or(RemoteFnType::Query),
			params_sig,
			return_type,
		});
	}

	Ok(functions)
}
