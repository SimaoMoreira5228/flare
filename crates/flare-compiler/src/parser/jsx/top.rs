use miette::Result;

use super::expr::ExprKind;
use super::lex::Parser;
use super::lower::JsxLower;
use crate::ir::*;

impl Parser<'_> {
	pub fn parse_component(&mut self) -> Result<ComponentIR> {
		let mut lowerer = JsxLower::new(self.source);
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
			if self.starts_with("interface") || self.starts_with("type") || self.starts_with("enum") {
				self.skip_ts_decl();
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
				if let Some(ExprKind::Call { callee, .. }) = self.parse_expr_type()
					&& (callee == "$signal" || callee == "flare_signal")
				{
					let sid = lowerer.next_id();
					let sig_name = format!("signal_{}", sid);
					lowerer.signals.push(SignalDecl {
						id: sid,
						name: sig_name,
						initial_value: None,
					});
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

	pub fn parse_block_body(&mut self, lowerer: &mut JsxLower) -> Result<()> {
		let mut depth = 1i32;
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
						self.parse_return_statement(lowerer)?;
					} else if self.starts_with("function")
						|| self.starts_with("if")
						|| self.starts_with("for")
						|| self.starts_with("while")
					{
						self.skip_nested_block();
					} else {
						self.pos += 1;
					}
				}
			}
		}
		Ok(())
	}

	fn parse_return_statement(&mut self, lowerer: &mut JsxLower) -> Result<()> {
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
		Ok(())
	}

	fn strip_arrow_wrapper(body: &str) -> String {
		let t = body.trim();
		if let Some(rest) = t.strip_prefix("() => ") {
			return rest.to_string();
		}
		if let Some(rest) = t.strip_prefix("()=> ") {
			return rest.to_string();
		}
		if let Some(rest) = t.strip_prefix("()=>") {
			return rest.to_string();
		}
		if let Some((_, rest)) = t.split_once(") => ") {
			if rest.contains("=>") || rest.contains('{') || rest.contains("return") {
				return body.to_string();
			}
			return rest.to_string();
		}
		body.to_string()
	}

	pub fn parse_var_decl(&mut self, lowerer: &mut JsxLower) -> Result<()> {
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
			self.skip_type_annotation();
		}

		self.skip_ws();
		if self.peek() == Some('=') {
			self.advance();
			self.skip_ws();
			if let Some(ExprKind::Call { callee, args }) = self.parse_expr_type() {
				match callee.as_str() {
					"$signal" | "flare_signal" => {
						let sn = names.first().cloned().unwrap_or_default();
						let id = lowerer.next_id();
						lowerer.signals.push(SignalDecl {
							id,
							name: sn,
							initial_value: args.first().cloned(),
						});
					}
					"$derived" | "flare_derived" => {
						let dn = names.first().cloned().unwrap_or_default();
						let id = lowerer.next_id();
						let body = args.first().cloned().unwrap_or_default();
						lowerer.derived.push(DerivedDecl {
							id,
							name: dn,
							body: Self::strip_arrow_wrapper(&body),
						});
					}
					"$effect" | "flare_effect" => {
						let id = lowerer.next_id();
						let body = args.first().cloned().unwrap_or_default();
						lowerer.effects.push(EffectDecl {
							id,
							body: Self::strip_arrow_wrapper(&body),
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
			self.skip_nested_braces();
		} else {
			let name = self.read_ident();
			if !name.is_empty() {
				names.push(name);
			}
		}
		names
	}

	fn skip_type_annotation(&mut self) {
		self.advance();
		self.skip_ws();
		loop {
			match self.peek() {
				Some(c)
					if c.is_alphanumeric()
						|| c == '_' || c == '$'
						|| c == '.' || c == '|'
						|| c == '&' || c == '<'
						|| c == '>' || c == ','
						|| c == '?' || c == '!'
						|| c == '[' || c == ']'
						|| c == '(' || c == ')' =>
				{
					self.advance();
				}
				Some('{') => {
					self.skip_nested_braces();
				}
				_ => break,
			}
		}
	}

	fn skip_nested_block(&mut self) {
		let mut depth = 1i32;
		while self.pos < self.chars.len() && depth > 0 {
			match self.chars[self.pos] {
				'{' => depth += 1,
				'}' => depth -= 1,
				_ => {}
			}
			self.pos += 1;
		}
	}

	fn skip_ts_decl(&mut self) {
		while self.pos < self.chars.len() {
			match self.chars[self.pos] {
				'{' => {
					let mut depth = 1i32;
					self.pos += 1;
					while self.pos < self.chars.len() && depth > 0 {
						match self.chars[self.pos] {
							'{' => depth += 1,
							'}' => depth -= 1,
							_ => {}
						}
						if depth > 0 {
							self.pos += 1;
						}
					}
					self.pos += 1;
					return;
				}
				';' => {
					self.pos += 1;
					return;
				}
				_ => {
					self.pos += 1;
				}
			}
		}
	}

	fn skip_nested_braces(&mut self) {
		let mut depth = 1i32;
		while self.pos < self.chars.len() && depth > 0 {
			match self.chars[self.pos] {
				'{' => depth += 1,
				'}' => depth -= 1,
				_ => {}
			}
			self.pos += 1;
		}
	}
}
