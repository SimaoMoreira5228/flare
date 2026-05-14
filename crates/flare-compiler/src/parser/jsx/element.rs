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

	pub fn parse_jsx_element_deep(
		&mut self,
		lowerer: &mut JsxLower,
		parent_children: Option<&mut Vec<NodeId>>,
	) -> Result<()> {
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
				Some(c) if c.is_alphanumeric() || c == '_' || c == '$' => {
					self.parse_jsx_attr(&mut attrs, &mut props, &mut client_directive, is_component);
				}
				_ => {
					miette::bail!("Unexpected character in JSX attrs: {:?}", self.peek());
				}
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

	fn parse_jsx_attr(
		&mut self,
		attrs: &mut Vec<Attribute>,
		props: &mut Vec<PropAssignment>,
		client_directive: &mut Option<ClientDirective>,
		is_component: bool,
	) {
		let attr_name = self.read_ident();

		if self.peek() == Some(':') {
			self.advance();
			let ns_part = self.read_ident();
			if attr_name == "client" {
				*client_directive = match ns_part.as_str() {
					"load" => Some(ClientDirective::Load),
					"visible" => Some(ClientDirective::Visible),
					"idle" => Some(ClientDirective::Idle),
					_ => None,
				};
				return;
			}
			if attr_name == "on" {
				let handler = if self.peek() == Some('{') {
					self.read_brace_expr()
				} else {
					self.read_attr_value_string()
				};
				attrs.push(Attribute {
					name: format!("on{}", ns_part),
					value: AttrValue::Event {
						event: ns_part,
						handler,
						dependencies: Vec::new(),
					},
				});
				return;
			}

			self.skip_ws();
			if self.peek() == Some('=') {
				self.advance();
				self.skip_ws();
				let val = self.read_attr_value();
				let attr_val = AttrValue::Static(val);
				let pa = PropAssignment {
					name: format!("{}:{}", attr_name, ns_part),
					value: attr_val,
				};
				if is_component {
					props.push(pa);
				} else {
					attrs.push(Attribute {
						name: pa.name,
						value: pa.value,
					});
				}
			}
			return;
		}

		self.skip_ws();
		if self.peek() == Some('=') {
			self.advance();
			self.skip_ws();
			let raw = self.read_attr_value();
			let attr_value = if raw.contains('(') || raw.contains("$signal") {
				AttrValue::Dynamic {
					expression: raw,
					dependencies: Vec::new(),
				}
			} else {
				AttrValue::Static(raw)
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

	fn read_attr_value(&mut self) -> String {
		if self.peek() == Some('{') {
			self.read_brace_expr()
		} else if self.peek() == Some('"') || self.peek() == Some('\'') {
			self.read_attr_value_string()
		} else {
			self.read_ident()
		}
	}

	pub fn parse_jsx_children(
		&mut self,
		lowerer: &mut JsxLower,
		child_ids: &mut Vec<NodeId>,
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
					let mut depth = 1i32;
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
