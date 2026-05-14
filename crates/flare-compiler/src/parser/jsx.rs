#![allow(dead_code)]
use anyhow::{Result, bail};

use crate::ir::*;

pub fn parse_jsx(source: &str) -> Result<ComponentIR> {
	let mut p = Parser::new(source);
	p.parse_component()
}

enum ExprKind {
	Call {
		callee: String,
		args: Vec<String>,
	},
	Ident(String),
	Other,
}

struct Parser<'a> {
	chars: Vec<char>,
	pos: usize,
	source: &'a str,
}

impl<'a> Parser<'a> {
	fn new(source: &'a str) -> Self {
		Self {
			chars: source.chars().collect(),
			pos: 0,
			source,
		}
	}

	fn peek(&self) -> Option<char> {
		self.chars.get(self.pos).copied()
	}

	fn peek_nth(&self, n: usize) -> Option<char> {
		self.chars.get(self.pos + n).copied()
	}

	fn advance(&mut self) -> Option<char> {
		let c = self.chars.get(self.pos).copied();
		self.pos += 1;
		c
	}

	fn skip_ws(&mut self) {
		while let Some(c) = self.peek() {
			if c == ' ' || c == '\t' || c == '\n' || c == '\r' {
				self.advance();
			} else {
				break;
			}
		}
	}

	fn expect_char(&mut self, expected: char) -> Result<()> {
		self.skip_ws();
		match self.advance() {
			Some(c) if c == expected => Ok(()),
			Some(c) => bail!("Expected '{}', found '{}' at pos {}", expected, c, self.pos),
			None => bail!("Expected '{}', got EOF", expected),
		}
	}

	fn starts_with(&self, s: &str) -> bool {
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

	fn skip_to_semicolon_or_brace(&mut self) {
		let mut depth = 0;
		while self.pos < self.chars.len() {
			match self.chars[self.pos] {
				'{' => depth += 1,
				'}' if depth > 0 => depth -= 1,
				';' if depth == 0 => {
					self.pos += 1;
					break;
				}
				_ => {}
			}
			self.pos += 1;
		}
	}

	fn skip_to_matching_paren(&mut self) -> Result<()> {
		let mut depth = 1;
		while self.pos < self.chars.len() && depth > 0 {
			match self.chars[self.pos] {
				'(' => depth += 1,
				')' => depth -= 1,
				_ => {}
			}
			self.pos += 1;
		}
		Ok(())
	}

	fn read_ident(&mut self) -> String {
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

	fn read_jsx_tag_name(&mut self) -> String {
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

	fn read_jsx_text(&mut self) -> String {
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

	fn read_attr_value_string(&mut self) -> String {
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

	fn read_brace_expr(&mut self) -> String {
		self.skip_ws();
		if self.peek() != Some('{') {
			return String::new();
		}
		self.advance();
		let mut depth = 1;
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

	fn parse_expr_type(&mut self) -> ExprKind {
		self.skip_ws();
		let ident = self.read_ident();
		if ident.is_empty() {
			return ExprKind::Other;
		}
		self.skip_ws();
		if self.peek() == Some('(') {
			self.advance();
			let mut args = Vec::new();
			let mut depth = 1;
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
						}
						self.pos += 1;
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

	fn parse_component(&mut self) -> Result<ComponentIR> {
		let mut lowerer = JsxLower::new();
		while self.pos < self.chars.len() {
			self.skip_ws();
			if self.pos >= self.chars.len() {
				break;
			}
			if self.starts_with("export") {
				self.parse_export(&mut lowerer)?;
				continue;
			}
			if self.starts_with("import") {
				self.skip_to_semicolon_or_brace();
				continue;
			}
			if self.starts_with("const") || self.starts_with("let") || self.starts_with("var") {
				self.parse_var_decl(&mut lowerer)?;
				continue;
			}
			if self.starts_with("function") {
				self.parse_function_decl(&mut lowerer)?;
				continue;
			}
			self.skip_to_semicolon_or_brace();
		}
		Ok(lowerer.into_ir())
	}

	fn parse_export(&mut self, lowerer: &mut JsxLower) -> Result<()> {
		for _ in 0..6 {
			self.advance();
		}
		self.skip_ws();
		if self.starts_with("default") {
			for _ in 0..7 {
				self.advance();
			}
			self.skip_ws();
			lowerer.exports.push("default".to_string());
			if self.starts_with("function") {
				self.parse_function_decl(lowerer)?;
			} else if self.starts_with("class") {
				self.skip_to_semicolon_or_brace();
			} else {
				self.parse_top_expr(lowerer)?;
			}
		} else if self.starts_with("function") {
			self.parse_function_decl(lowerer)?;
		} else if self.starts_with("const") || self.starts_with("let") || self.starts_with("var") {
			self.parse_var_decl(lowerer)?;
		}
		Ok(())
	}

	fn parse_top_expr(&mut self, lowerer: &mut JsxLower) -> Result<()> {
		self.skip_ws();
		match self.peek() {
			Some('<') => self.parse_jsx_root(lowerer),
			_ => {
				let ek = self.parse_expr_type();
				if let ExprKind::Call { callee, .. } = &ek {
					if callee == "$signal" || callee == "flare_signal" {
						let sid = lowerer.next_id();
						let sig_name = format!("signal_{}", sid);
						lowerer.signals.push(SignalDecl {
							id: sid,
							name: sig_name,
							initial_value: None,
						});
					}
				}
				Ok(())
			}
		}
	}

	fn parse_function_decl(&mut self, lowerer: &mut JsxLower) -> Result<()> {
		for _ in 0..8 {
			self.advance();
		}
		self.skip_ws();
		let _name = self.read_ident();
		self.expect_char('(')?;
		self.skip_to_matching_paren()?;
		self.skip_ws();
		self.expect_char('{')?;
		self.parse_block_body(lowerer)?;
		Ok(())
	}

	fn parse_block_body(&mut self, lowerer: &mut JsxLower) -> Result<()> {
		let mut depth = 1;
		while self.pos < self.chars.len() && depth > 0 {
			self.skip_ws();
			if self.pos >= self.chars.len() {
				break;
			}
			match self.chars[self.pos] {
				'{' => {
					depth += 1;
					self.pos += 1;
				}
				'}' => {
					depth -= 1;
					if depth > 0 {
						self.pos += 1;
					}
				}
				';' => {
					self.pos += 1;
				}
				_ => {
					if self.starts_with("const") || self.starts_with("let") || self.starts_with("var") {
						self.parse_var_decl(lowerer)?;
					} else if self.starts_with("return") {
						for _ in 0..6 {
							self.advance();
						}
						self.skip_ws();
						if self.peek() == Some('(') {
							self.advance();
							self.skip_ws();
						}

						if self.peek() == Some('<') {
							self.parse_jsx_root(lowerer)?;
						}

						while self.pos < self.chars.len() {
							match self.chars[self.pos] {
								';' => {
									self.pos += 1;
									break;
								}
								'}' => break,
								_ => {
									self.pos += 1;
								}
							}
						}
					} else {
						self.pos += 1;
					}
				}
			}
		}
		Ok(())
	}

	fn parse_var_decl(&mut self, lowerer: &mut JsxLower) -> Result<()> {
		while let Some(c) = self.peek() {
			if c.is_alphanumeric() || c == '_' || c == '$' {
				self.advance();
			} else {
				break;
			}
		}
		self.skip_ws();
		let names = self.parse_binding_list();
		self.skip_ws();

		if self.peek() == Some(':') {
			self.advance();
			self.skip_ws();
			while let Some(c) = self.peek() {
				if c.is_alphanumeric()
					|| c == '_' || c == '$'
					|| c == '.' || c == '|'
					|| c == '&' || c == '<'
					|| c == '>' || c == ','
					|| c == '[' || c == ']'
					|| c == '{' || c == '}'
					|| c == '(' || c == ')'
					|| c == '?' || c == '!'
					|| c == '=' || c == '-'
					|| c == '>'
				{
					break;
				}
				self.advance();
			}
		}

		self.skip_ws();
		if self.peek() == Some('=') {
			self.advance();
			self.skip_ws();
			let ek = self.parse_expr_type();
			if let ExprKind::Call { callee, .. } = &ek {
				match callee.as_str() {
					"$signal" | "flare_signal" => {
						let sn = names.first().cloned().unwrap_or_default();
						let id = lowerer.next_id();
						lowerer.signals.push(SignalDecl {
							id,
							name: sn,
							initial_value: None,
						});
					}
					"$derived" | "flare_derived" => {
						let dn = names.first().cloned().unwrap_or_default();
						let id = lowerer.next_id();
						lowerer.derived.push(DerivedDecl {
							id,
							name: dn,
							dependencies: Vec::new(),
							body: String::new(),
						});
					}
					"$effect" | "flare_effect" => {
						let id = lowerer.next_id();
						lowerer.effects.push(EffectDecl {
							id,
							dependencies: Vec::new(),
							body: String::new(),
						});
					}
					_ => {}
				}
			}
		}

		self.skip_ws();
		if self.peek() == Some(';') {
			self.advance();
		}
		Ok(())
	}

	fn parse_binding_list(&mut self) -> Vec<String> {
		let mut names = Vec::new();
		self.skip_ws();
		if self.peek() == Some('{') {
			self.advance();
			let mut depth = 1;
			while self.pos < self.chars.len() && depth > 0 {
				match self.chars[self.pos] {
					'{' => depth += 1,
					'}' => depth -= 1,
					_ => {}
				}
				self.pos += 1;
			}
		} else {
			let name = self.read_ident();
			if !name.is_empty() {
				names.push(name);
			}
		}
		names
	}

	fn parse_jsx_root(&mut self, lowerer: &mut JsxLower) -> Result<()> {
		self.skip_ws();
		if self.peek() != Some('<') {
			return Ok(());
		}
		if self.peek_nth(1) == Some('>') {
			self.advance();
			self.advance();
			let fid = lowerer.next_id();
			let mut child_ids = Vec::new();
			self.parse_jsx_children(lowerer, &mut child_ids, true)?;
			lowerer.nodes.push(IRNode::Fragment(FragmentNode {
				id: fid,
				children: child_ids,
			}));
		} else {
			self.parse_jsx_element_deep(lowerer, None)?;
		}
		Ok(())
	}

	fn parse_jsx_element_deep(&mut self, lowerer: &mut JsxLower, parent_children: Option<&mut Vec<NodeId>>) -> Result<()> {
		self.expect_char('<')?;
		self.skip_ws();
		let tag = self.read_jsx_tag_name();
		let is_component = tag.chars().next().map_or(false, |c| c.is_uppercase());

		self.skip_ws();
		let mut attrs = Vec::new();
		let mut props = Vec::new();
		let mut client_directive = None;

		loop {
			self.skip_ws();
			match self.peek() {
				Some('/') => {
					self.advance();
					self.expect_char('>')?;
					let id = lowerer.next_id();
					if is_component {
						lowerer.nodes.push(IRNode::Component(ComponentNode {
							id,
							name: tag,
							props,
							children: Vec::new(),
							client_directive,
						}));
					} else {
						lowerer.nodes.push(IRNode::Element(ElementNode {
							id,
							tag,
							attrs,
							children: Vec::new(),
							is_static: true,
						}));
					}
					if let Some(children) = parent_children {
						children.push(id);
					}
					return Ok(());
				}
				Some('>') => {
					self.advance();
					break;
				}
				Some('{') => {
					self.advance();
					let mut depth = 1;
					while self.pos < self.chars.len() && depth > 0 {
						match self.chars[self.pos] {
							'{' => depth += 1,
							'}' => depth -= 1,
							_ => {}
						}
						self.pos += 1;
					}
				}
				Some(c) if c.is_alphanumeric() || c == '_' || c == '$' => {
					let attr_name = self.read_ident();
					if self.peek() == Some(':') {
						self.advance();
						let ns_part = self.read_ident();
						if attr_name == "client" {
							client_directive = Some(match ns_part.as_str() {
								"load" => ClientDirective::Load,
								"visible" => ClientDirective::Visible,
								"idle" => ClientDirective::Idle,
								_ => continue,
							});
							continue;
						}
						if attr_name == "on" {
							let handler = if self.peek() == Some('{') {
								self.read_brace_expr()
							} else {
								self.read_attr_value_string()
							};
							let aid = lowerer.next_id();
							attrs.push(Attribute {
								name: format!("on{}", ns_part),
								value: AttrValue::Event {
									event: ns_part,
									handler,
									dependencies: vec![aid],
								},
							});
							continue;
						}
					}
					self.skip_ws();
					if self.peek() == Some('=') {
						self.advance();
						self.skip_ws();
						let attr_value = if self.peek() == Some('{') {
							let expr_str = self.read_brace_expr();
							if expr_str.contains('(') || expr_str.contains("$signal") {
								AttrValue::Dynamic {
									expression: expr_str,
									dependencies: Vec::new(),
								}
							} else {
								AttrValue::Static(expr_str)
							}
						} else if self.peek() == Some('"') || self.peek() == Some('\'') {
							AttrValue::Static(self.read_attr_value_string())
						} else {
							AttrValue::Static("true".to_string())
						};
						if is_component {
							props.push(PropAssignment {
								name: attr_name,
								value: attr_value,
							});
						} else {
							attrs.push(Attribute {
								name: attr_name,
								value: attr_value,
							});
						}
					} else {
						let val = AttrValue::Static("true".to_string());
						if is_component {
							props.push(PropAssignment {
								name: attr_name,
								value: val,
							});
						} else {
							attrs.push(Attribute {
								name: attr_name,
								value: val,
							});
						}
					}
				}
				_ => bail!("Unexpected char in JSX attrs: {:?}", self.peek()),
			}
		}

		let mut child_ids = Vec::new();
		self.parse_jsx_children(lowerer, &mut child_ids, false)?;

		let id = lowerer.next_id();
		if is_component {
			lowerer.nodes.push(IRNode::Component(ComponentNode {
				id,
				name: tag,
				props,
				children: child_ids,
				client_directive,
			}));
		} else {
			let is_static = attrs.iter().all(|a| matches!(a.value, AttrValue::Static(_)))
				&& child_ids
					.iter()
					.all(|cid| lowerer.nodes.iter().any(|n| matches!(n, IRNode::Text(t) if t.id == *cid)));
			lowerer.nodes.push(IRNode::Element(ElementNode {
				id,
				tag,
				attrs,
				children: child_ids,
				is_static,
			}));
		}
		if let Some(children) = parent_children {
			children.push(id);
		}
		Ok(())
	}

	fn parse_jsx_children(&mut self, lowerer: &mut JsxLower, child_ids: &mut Vec<NodeId>, is_fragment: bool) -> Result<()> {
		loop {
			self.skip_ws();
			match self.peek() {
				Some('<') if self.peek_nth(1) == Some('/') => {
					self.advance();
					self.advance();
					while self.pos < self.chars.len() && self.chars[self.pos] != '>' {
						self.pos += 1;
					}
					if self.peek() == Some('>') {
						self.advance();
					}
					return Ok(());
				}
				None | Some('>') if is_fragment => {
					if self.peek() == Some('>') {
						self.advance();
					}
					return Ok(());
				}
				Some('{') => {
					self.advance();
					let mut depth = 1;
					let mut expr_chars = Vec::new();
					while self.pos < self.chars.len() && depth > 0 {
						match self.chars[self.pos] {
							'{' => depth += 1,
							'}' => depth -= 1,
							_ => {}
						}
						if depth > 0 {
							expr_chars.push(self.chars[self.pos]);
							self.pos += 1;
						}
					}
					if self.peek() == Some('}') {
						self.advance();
					}
					let trimmed: String = expr_chars.iter().collect();
					let trimmed = trimmed.trim().to_string();
					if !trimmed.is_empty() {
						let id = lowerer.next_id();
						child_ids.push(id);
						lowerer.nodes.push(IRNode::ReactiveText(ReactiveTextNode {
							id,
							expression: trimmed,
							dependencies: Vec::new(),
						}));
					}
				}
				Some('<') => {
					self.parse_jsx_element_deep(lowerer, Some(child_ids))?;
				}
				Some(_) => {
					let text = self.read_jsx_text();
					let trimmed = text.trim();
					if !trimmed.is_empty() {
						let id = lowerer.next_id();
						child_ids.push(id);
						lowerer.nodes.push(IRNode::Text(TextNode {
							id,
							value: trimmed.to_string(),
						}));
					}
				}
				_ => break,
			}
		}
		Ok(())
	}
}

struct JsxLower {
	nodes: Vec<IRNode>,
	signals: Vec<SignalDecl>,
	derived: Vec<DerivedDecl>,
	effects: Vec<EffectDecl>,
	styles: Vec<ScopedStyle>,
	slots: Vec<SlotDecl>,
	exports: Vec<String>,
	next_id: NodeId,
	component_id: String,
}

impl JsxLower {
	fn new() -> Self {
		Self {
			nodes: Vec::new(),
			signals: Vec::new(),
			derived: Vec::new(),
			effects: Vec::new(),
			styles: Vec::new(),
			slots: Vec::new(),
			exports: Vec::new(),
			next_id: 1,
			component_id: String::new(),
		}
	}

	fn next_id(&mut self) -> NodeId {
		let id = self.next_id;
		self.next_id += 1;
		id
	}

	fn into_ir(self) -> ComponentIR {
		ComponentIR {
			id: self.component_id,
			nodes: self.nodes,
			signals: self.signals,
			derived: self.derived,
			effects: self.effects,
			styles: self.styles,
			slots: self.slots,
			exports: self.exports,
		}
	}
}
