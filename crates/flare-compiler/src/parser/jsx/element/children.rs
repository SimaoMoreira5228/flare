use miette::Result;

use super::super::lex::Parser;
use super::super::lower::JsxLower;
use crate::ir::*;

impl Parser<'_> {
	pub(super) fn parse_jsx_children(
		&mut self,
		lowerer: &mut JsxLower,
		children: &mut Vec<IRNode>,
		is_fragment: bool,
	) -> Result<()> {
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
					if self.peek() == Some('/') && self.peek_nth(1) == Some('*') {
						while self.pos + 1 < self.chars.len() {
							if self.chars[self.pos] == '*' && self.chars[self.pos + 1] == '/' {
								self.pos += 2;
								break;
							}
							self.pos += 1;
						}
					} else if self.peek() == Some('.') && self.peek_nth(1) == Some('.') && self.peek_nth(2) == Some('.') {
						self.advance();
						self.advance();
						self.advance();
						let mut depth = 1i32;
						let mut expr = String::new();
						while self.pos < self.chars.len() && depth > 0 {
							match self.chars[self.pos] {
								'{' => depth += 1,
								'}' => depth -= 1,
								_ => {}
							}
							if depth > 0 {
								expr.push(self.chars[self.pos]);
								self.pos += 1;
							}
						}
						if self.peek() == Some('}') {
							self.advance();
						}
						if !expr.trim().is_empty() {
							children.push(IRNode::ReactiveText(ReactiveTextNode {
								id: lowerer.next_id(),
								expression: expr.trim().to_string(),
								span: Span {
									start: self.pos - expr.len() - 4,
									end: self.pos,
								},
							}));
						}
					} else {
						match self.try_parse_map_with_jsx(lowerer) {
							Ok(Some(block)) => {
								children.push(IRNode::BlockEach(block));
								continue;
							}
							Ok(None) => {}
							Err(e) => return Err(e),
						}
						let mut depth = 1i32;
						let mut expr = String::new();
						while self.pos < self.chars.len() && depth > 0 {
							match self.chars[self.pos] {
								'{' => depth += 1,
								'}' => depth -= 1,
								_ => {}
							}
							if depth > 0 {
								expr.push(self.chars[self.pos]);
								self.pos += 1;
							}
						}
						if self.peek() == Some('}') {
							self.advance();
						}
						let trimmed = expr.trim().to_string();
						if !trimmed.is_empty() {
							children.push(IRNode::ReactiveText(ReactiveTextNode {
								id: lowerer.next_id(),
								expression: trimmed,
								span: Span {
									start: self.pos - expr.len() - 2,
									end: self.pos,
								},
							}));
						}
					}
				}
				Some('<') if self.peek_nth(1) == Some('>') => {
					self.advance();
					self.advance();
					let mut frag_children = Vec::new();
					self.parse_jsx_children(lowerer, &mut frag_children, true)?;
					let fid = lowerer.next_id();
					children.push(IRNode::Fragment(FragmentNode {
						id: fid,
						children: frag_children,
						span: Span {
							start: self.pos,
							end: self.pos,
						},
					}));
				}
				Some('<') => {
					self.parse_jsx_element_deep(lowerer, Some(children))?;
				}
				Some(_) => {
					let start = self.pos;
					let text = self.read_jsx_text().trim().to_string();
					if !text.is_empty() {
						children.push(IRNode::Text(TextNode {
							id: lowerer.next_id(),
							value: text,
							span: Span { start, end: self.pos },
						}));
					}
				}
				_ => break,
			}
		}
		Ok(())
	}

	pub(super) fn try_parse_map_with_jsx(&mut self, lowerer: &mut JsxLower) -> Result<Option<BlockEach>> {
		let saved = self.pos;

		let mut brace_depth = 1i32;
		let mut paren_depth = 0u32;
		let mut bracket_depth = 0u32;
		let mut found_map = false;
		let mut iterable_end = 0;
		let mut scan_pos = self.pos;

		while scan_pos < self.chars.len() && brace_depth > 0 {
			let c = self.chars[scan_pos];
			match c {
				'{' => brace_depth += 1,
				'}' => brace_depth -= 1,
				'(' => paren_depth += 1,
				')' if paren_depth > 0 => paren_depth -= 1,
				'[' => bracket_depth += 1,
				']' if bracket_depth > 0 => bracket_depth -= 1,
				'.' if paren_depth == 0
					&& bracket_depth == 0
					&& scan_pos + 4 < self.chars.len()
					&& self.chars[scan_pos + 1] == 'm'
					&& self.chars[scan_pos + 2] == 'a'
					&& self.chars[scan_pos + 3] == 'p'
					&& self.chars[scan_pos + 4] == '(' =>
				{
					found_map = true;
					iterable_end = scan_pos;
					scan_pos += 5;
					continue;
				}
				_ => {}
			}
			scan_pos += 1;
		}

		if !found_map {
			self.pos = saved;
			return Ok(None);
		}

		self.pos = saved;

		let iterable: String = self.chars[saved..iterable_end].iter().collect();
		self.pos = iterable_end;

		self.advance();
		self.advance();
		self.advance();
		self.advance();
		self.advance();

		self.skip_ws();

		let mut index_name: Option<String> = None;
		let item_name;

		if self.peek() == Some('(') {
			self.advance();
			self.skip_ws();
			item_name = self.read_ident();
			self.skip_ws();
			if self.peek() == Some(':') {
				self.skip_ts_annotation();
				self.skip_ws();
			}
			if self.peek() == Some(',') {
				self.advance();
				self.skip_ws();
				index_name = Some(self.read_ident());
			}
			self.skip_ws();
			if self.peek() == Some(')') {
				self.advance();
			}
		} else {
			item_name = self.read_ident();
			self.skip_ws();
			if self.peek() == Some(':') {
				self.skip_ts_annotation();
				self.skip_ws();
			}
		}

		self.skip_ws();

		if self.peek() != Some('=') || self.peek_nth(1) != Some('>') {
			self.pos = saved;
			return Ok(None);
		}
		self.advance();
		self.advance();
		self.skip_ws();

		let mut body = Vec::new();

		if self.peek() == Some('<') {
			if self.peek_nth(1) == Some('>') {
				self.advance();
				self.advance();
				self.parse_jsx_children(lowerer, &mut body, true)?;
			} else {
				self.parse_jsx_element_deep(lowerer, Some(&mut body))?;
			}
		} else if self.peek() == Some('(') {
			self.advance();
			self.skip_ws();
			if self.peek() == Some('<') {
				if self.peek_nth(1) == Some('>') {
					self.advance();
					self.advance();
					self.parse_jsx_children(lowerer, &mut body, true)?;
				} else {
					self.parse_jsx_element_deep(lowerer, Some(&mut body))?;
				}
			}
			self.skip_ws();
			if self.peek() == Some(')') {
				self.advance();
			}
		} else {
			self.pos = saved;
			return Ok(None);
		}

		self.skip_ws();
		if self.peek() == Some(')') {
			self.advance();
		} else {
			self.pos = saved;
			return Ok(None);
		}

		self.skip_ws();
		if self.peek() == Some('}') {
			self.advance();
		} else {
			self.pos = saved;
			return Ok(None);
		}

		let id = lowerer.next_id();
		Ok(Some(BlockEach {
			id,
			iterable,
			item_name,
			index_name,
			key_name: None,
			body,
			span: Span {
				start: saved.saturating_sub(1),
				end: self.pos,
			},
		}))
	}

	fn skip_ts_annotation(&mut self) {
		self.advance();
		self.skip_ws();
		let mut depth = 0u32;
		loop {
			match self.peek() {
				Some(',') | Some(')') | Some('=') | Some('>') if depth == 0 => break,
				Some('<') | Some('{') => {
					depth += 1;
					self.advance();
				}
				Some('>') | Some('}') if depth > 0 => {
					depth -= 1;
					self.advance();
				}
				Some(_) => {
					self.advance();
				}
				None => break,
			}
		}
	}
}
