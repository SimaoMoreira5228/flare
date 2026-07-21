pub(super) mod attr;
pub(super) mod children;

use miette::Result;

use super::lex::Parser;
use super::lower::JsxLower;
use crate::ir::*;

impl Parser<'_> {
	pub fn parse_jsx_root(&mut self, lowerer: &mut JsxLower) -> Result<()> {
		self.skip_ws();
		if self.peek() != Some('<') {
			return Ok(());
		}
		if self.peek_nth(1) == Some('>') {
			self.advance();
			self.advance();
			let mut children = Vec::new();
			self.parse_jsx_children(lowerer, &mut children, true)?;
			let fid = lowerer.next_id();
			lowerer.root.push(IRNode::Fragment(FragmentNode {
				id: fid,
				children,
				span: Span { start: 0, end: self.pos },
			}));
		} else {
			self.parse_jsx_element_deep(lowerer, None)?;
		}
		Ok(())
	}

	pub fn parse_jsx_element_deep(
		&mut self,
		lowerer: &mut JsxLower,
		parent_children: Option<&mut Vec<IRNode>>,
	) -> Result<()> {
		let start_pos = self.pos;
		self.expect_char('<')?;
		self.skip_ws();
		let mut tag = self.read_jsx_tag_name();
		while self.peek() == Some('.') {
			self.advance();
			tag.push('.');
			tag.push_str(&self.read_jsx_tag_name());
		}
		let is_component = tag.chars().next().is_some_and(|c| c.is_uppercase());

		let mut attrs = Vec::new();
		let mut props = Vec::new();
		let mut client_directive = None;
		let mut key = None;

		loop {
			self.skip_ws();
			match self.peek() {
				Some('/') => {
					self.advance();
					if self.peek() == Some('=') {
						self.advance();
					}
					self.expect_char('>')?;
					let id = lowerer.next_id();
					let node = if is_component {
						IRNode::Component(ComponentNode {
							id,
							name: tag,
							props,
							children: Vec::new(),
							client_directive,
							span: Span {
								start: start_pos,
								end: self.pos,
							},
						})
					} else {
						IRNode::Element(ElementNode {
							id,
							tag,
							attrs,
							spreads: vec![],
							key: None,
							children: Vec::new(),
							is_static: true,
							span: Span {
								start: start_pos,
								end: self.pos,
							},
						})
					};
					push_node(node, parent_children, lowerer);
					return Ok(());
				}
				Some('>') => {
					self.advance();
					break;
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
						let trimmed = expr.trim().to_string();
						if !trimmed.is_empty() {
							if is_component {
								props.push(PropAssignment {
									name: String::new(),
									value: AttrValue::Spread(trimmed),
								});
							} else {
								attrs.push(Attribute {
									name: String::new(),
									value: AttrValue::Spread(trimmed),
								});
							}
						}
					} else {
						return Err(crate::parser::error::unexpected_with_help(
							self.source,
							self.pos,
							"Unexpected { in JSX attrs",
							"Did you mean {{...spread}}?",
						)
						.into());
					}
				}
				Some(c) if c.is_alphanumeric() || c == '_' || c == '$' => {
					self.parse_jsx_attr(&mut attrs, &mut props, &mut client_directive, is_component, &mut key);
				}
				_ => {
					let msg = format!("Unexpected char in JSX attrs: {:?}", self.peek());
					return Err(crate::parser::error::unexpected(self.source, self.pos, &msg).into());
				}
			}
		}

		let mut children = Vec::new();
		self.parse_jsx_children(lowerer, &mut children, false)?;

		let id = lowerer.next_id();
		let is_static = children.is_empty() && attrs.iter().all(|a| matches!(a.value, AttrValue::Static(_)));
		let node = if is_component {
			IRNode::Component(ComponentNode {
				id,
				name: tag,
				props,
				children,
				client_directive,
				span: Span {
					start: start_pos,
					end: self.pos,
				},
			})
		} else {
			IRNode::Element(ElementNode {
				id,
				tag,
				attrs,
				spreads: vec![],
				key,
				children,
				is_static,
				span: Span {
					start: start_pos,
					end: self.pos,
				},
			})
		};
		push_node(node, parent_children, lowerer);
		Ok(())
	}
}

fn push_node(node: IRNode, parent_children: Option<&mut Vec<IRNode>>, lowerer: &mut JsxLower) {
	match parent_children {
		Some(children) => children.push(node),
		None => lowerer.root.push(node),
	}
}
