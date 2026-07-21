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
}
