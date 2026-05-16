use miette::Result;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct RemoteFunction {
	pub name: String,
	pub stable_id: String,
	pub fn_type: RemoteFnType,
	pub schema: Option<String>,
}

#[derive(Debug, PartialEq, Serialize)]
pub enum RemoteFnType {
	Query,
	LiveQuery,
	Command,
	Form,
	Prerender,
}

#[derive(Debug, Serialize)]
pub struct RemoteCodegen {
	pub client_wrappers: String,
	pub server_registrations: String,
	pub type_declarations: String,
}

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

	fn skip_parens(&mut self) {
		self.skip_balanced('(', ')');
	}
}

pub fn parse_remote(source: &str, path: &str) -> Result<Vec<RemoteFunction>> {
	let mut functions = Vec::new();
	let path_hash = hash_string(path);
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
			if cur.peek() == Some('(') {
				cur.skip_parens();
			}
			cur.skip_ws();
			if cur.peek() == Some('{') {
				cur.skip_balanced('{', '}');
			}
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

		let args_start = cur.pos;
		cur.skip_parens();
		let args_end = cur.pos.saturating_sub(1);

		let args_str: String = cur.chars[args_start..args_end].iter().collect();
		let schema = detect_schema(&args_str);

		functions.push(RemoteFunction {
			stable_id: format!("{}_{}", path_hash, name),
			name,
			fn_type: fn_type.unwrap(),
			schema,
		});
	}

	Ok(functions)
}

fn detect_schema(args: &str) -> Option<String> {
	let trimmed = args.trim();
	if trimmed.starts_with('v') || trimmed.starts_with('z') {
		let mut cur = Cursor::new(trimmed);
		let mut depth = 0i32;
		let mut end: Option<usize> = None;
		while cur.pos < trimmed.len() {
			match trimmed[cur.pos..].chars().next() {
				Some('(') => depth += 1,
				Some(')') => {
					depth -= 1;
					if depth < 0 {
						end = Some(cur.pos);
						break;
					}
				}
				Some(',') if depth == 0 && cur.pos > 0 => {
					end = Some(cur.pos);
					break;
				}
				_ => {}
			}
			cur.pos += 1;
			if depth == 0 && cur.pos == trimmed.len() {
				end = Some(trimmed.len());
			}
		}
		end.map(|e| trimmed[..e].trim().to_string())
	} else {
		None
	}
}

pub fn generate_client_wrappers(functions: &[RemoteFunction]) -> String {
	let mut out = String::new();
	out.push_str("// Generated by Flare Compiler — Remote Functions Client Wrapper\n");
	out.push_str("import { query, queryLive, command, form } from '@flare/runtime/remote';\n\n");

	for f in functions {
		let remote_fn = match f.fn_type {
			RemoteFnType::Query => "query",
			RemoteFnType::LiveQuery => "queryLive",
			RemoteFnType::Command => "command",
			RemoteFnType::Form => "form",
			RemoteFnType::Prerender => "query",
		};
		out.push_str(&format!("export const {} = {}(async (...args) => {{\n", f.name, remote_fn));
		out.push_str(&format!("  // fetch: /_flare/remote/{}\n", f.stable_id));
		out.push_str(&format!(
			"  throw new Error('{} is server-only — client wrapper must be called via fetch');\n",
			f.name
		));
		out.push_str("});\n");
		out.push_str(&format!("{}.stableId = {:?};\n\n", f.name, f.stable_id));
	}

	out
}

pub fn generate_server_registrations(functions: &[RemoteFunction]) -> String {
	let mut out = String::new();
	out.push_str("\n\n// Flare Remote Registrations\n");
	out.push_str("import { registerRemote } from '@flare/server/remote';\n");
	for f in functions {
		out.push_str(&format!("registerRemote({:?}, {});\n", f.stable_id, f.name));
	}
	out
}

pub fn generate_type_declarations(functions: &[RemoteFunction]) -> String {
	let mut out = String::new();
	out.push_str("// Generated by Flare Compiler — Remote Function Types\n\n");

	for f in functions {
		let return_type = "Promise<any>";
		out.push_str(&format!("export const {}: (...args: any[]) => {};\n", f.name, return_type));
	}
	out.push_str("\nexport {};\n");
	out
}

fn hash_string(s: &str) -> String {
	use std::collections::hash_map::DefaultHasher;
	use std::hash::{Hash, Hasher};
	let mut hasher = DefaultHasher::new();
	s.hash(&mut hasher);
	format!("{:x}", hasher.finish())
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn parse_single_query() {
		let source = r#"import { query } from 'flare/remote';
import * as db from '$lib/server/database';

export const getPost = query(async (slug) => {
  return db.find(slug);
});"#;
		let fns = parse_remote(source, "test.ts").unwrap();
		assert_eq!(fns.len(), 1);
		assert_eq!(fns[0].name, "getPost");
		assert_eq!(fns[0].fn_type, RemoteFnType::Query);
	}

	#[test]
	fn parse_live_query() {
		let source = r#"
export const getLivePost = query.live(async function*(slug) {
  yield slug;
});"#;
		let fns = parse_remote(source, "test.ts").unwrap();
		assert_eq!(fns.len(), 1);
		assert_eq!(fns[0].name, "getLivePost");
		assert_eq!(fns[0].fn_type, RemoteFnType::LiveQuery);
	}

	#[test]
	fn parse_query_with_schema() {
		let source = r#"import { query } from 'flare/remote';
import * as v from 'valibot';
export const getPost = query(v.string(), async (slug) => {
  return slug;
});"#;
		let fns = parse_remote(source, "test.ts").unwrap();
		assert_eq!(fns.len(), 1);
		assert_eq!(fns[0].name, "getPost");
		assert!(fns[0].schema.is_some());
	}

	#[test]
	fn parse_multiple_exports() {
		let source = r#"
export const getPost = query(async (slug) => slug);
export const createPost = command(async (data) => data);
"#;
		let fns = parse_remote(source, "test.ts").unwrap();
		assert_eq!(fns.len(), 2);
		assert_eq!(fns[0].fn_type, RemoteFnType::Query);
		assert_eq!(fns[1].fn_type, RemoteFnType::Command);
	}

	#[test]
	fn generate_client_wrapper_output() {
		let fns = vec![RemoteFunction {
			stable_id: "test_getPost".into(),
			name: "getPost".into(),
			fn_type: RemoteFnType::Query,
			schema: None,
		}];
		let out = generate_client_wrappers(&fns);
		assert!(out.contains("getPost"));
		assert!(out.contains("@flare/runtime/remote"));
	}

	#[test]
	fn generate_type_decls() {
		let fns = vec![RemoteFunction {
			stable_id: "test_getPost".into(),
			name: "getPost".into(),
			fn_type: RemoteFnType::Query,
			schema: None,
		}];
		let out = generate_type_declarations(&fns);
		assert!(out.contains("getPost"));
		assert!(out.contains("Promise<any>"));
	}
}
