use miette::Result;

use super::FlParser;
use crate::ir::*;

pub(super) fn parse_template(parser: &mut FlParser, _source: &str) -> Result<()> {
	loop {
		parser.skip_ws();
		if parser.peek() == Some('<') {
			parse_element(parser, None)?;
		} else if parser.peek() == Some('{') && parser.peek_nth(1) == Some('#') {
			parse_block(parser, None)?;
		} else {
			break;
		}
	}
	Ok(())
}

fn push_node(parser: &mut FlParser, parent_children: Option<&mut Vec<IRNode>>, node: IRNode) {
	match parent_children {
		Some(children) => children.push(node),
		None => parser.lowerer.root.push(node),
	}
}

fn parse_element(parser: &mut FlParser, parent_children: Option<&mut Vec<IRNode>>) -> Result<()> {
	parser.expect_char('<')?;
	parser.skip_ws();
	if parser.peek() == Some('{') && parser.peek_nth(1) == Some('#') {
		return parse_block(parser, parent_children);
	}
	let tag = read_tag_name(parser);
	if tag == "slot" || tag == "Slot" {
		return parse_slot(parser, parent_children);
	}
	let is_component = tag.chars().next().map_or(false, |c| c.is_uppercase());
	let mut attrs = Vec::new();
	let mut props = Vec::new();
	let mut client_directive = None;

	loop {
		parser.skip_ws();
		match parser.peek() {
			Some('/') => {
				parser.advance();
				parser.expect_char('>')?;
				let id = parser.lowerer.next_id();
				let node = if is_component {
					IRNode::Component(ComponentNode {
						id,
						name: tag,
						props,
						children: Vec::new(),
						client_directive,
					})
				} else {
					IRNode::Element(ElementNode {
						id,
						tag,
						attrs,
						children: Vec::new(),
						is_static: true,
					})
				};
				push_node(parser, parent_children, node);
				return Ok(());
			}
			Some('>') => {
				parser.advance();
				break;
			}
			Some(c) if c.is_alphanumeric() || c == '_' || c == '$' => {
				parse_attr_or_directive(parser, &mut attrs, &mut props, &mut client_directive, is_component);
			}
			_ => miette::bail!("Unexpected char in attrs: {:?}", parser.peek()),
		}
	}

	let mut children = Vec::new();
	parse_children(parser, &mut children)?;

	parser.skip_ws();
	if parser.peek() == Some('<') && parser.peek_nth(1) == Some('/') {
		parser.advance();
		parser.advance();
		while parser.peek().is_some() && parser.peek() != Some('>') {
			parser.advance();
		}
		parser.advance();
	}

	let id = parser.lowerer.next_id();
	let node = if is_component {
		IRNode::Component(ComponentNode {
			id,
			name: tag,
			props,
			children,
			client_directive,
		})
	} else {
		let is_static = children.is_empty() && attrs.iter().all(|a| matches!(a.value, AttrValue::Static(_)));
		IRNode::Element(ElementNode {
			id,
			tag,
			attrs,
			children,
			is_static,
		})
	};
	push_node(parser, parent_children, node);
	Ok(())
}

fn parse_slot(parser: &mut FlParser, parent_children: Option<&mut Vec<IRNode>>) -> Result<()> {
	let id = parser.lowerer.next_id();
	parser.skip_ws();
	let mut slot_name = None;
	while parser.peek().is_some() && parser.peek() != Some('>') && parser.peek() != Some('/') {
		parser.skip_ws();
		let attr = parser.read_ident();
		parser.skip_ws();
		if parser.peek() == Some('=') {
			parser.advance();
			parser.skip_ws();
			let val = read_attr_value(parser);
			if attr == "name" {
				slot_name = Some(val);
			}
		}
	}
	if parser.peek() == Some('/') {
		parser.advance();
	}
	parser.expect_char('>')?;
	push_node(
		parser,
		parent_children,
		IRNode::Slot(SlotNode {
			id,
			name: slot_name,
			fallback: Vec::new(),
		}),
	);
	Ok(())
}

fn parse_children(parser: &mut FlParser, children: &mut Vec<IRNode>) -> Result<()> {
	loop {
		parser.skip_ws();
		match parser.peek() {
			Some('<') if parser.peek_nth(1) == Some('/') => return Ok(()),
			Some('<') if parser.peek_nth(1) == Some('{') => {
				parser.advance();
				parse_block(parser, Some(children))?;
			}
			Some('<') => {
				parse_element(parser, Some(children))?;
			}
			Some('{') => {
				if parser.peek_nth(1) == Some('#') {
					parse_block(parser, Some(children))?;
					continue;
				}
				if parser.peek_nth(1) == Some(':') || parser.peek_nth(1) == Some('/') {
					return Ok(());
				}
				parser.advance();
				let mut depth = 1i32;
				let mut expr = String::new();
				while parser.pos < parser.chars.len() && depth > 0 {
					match parser.chars[parser.pos] {
						'{' => {
							depth += 1;
							if depth > 1 {
								expr.push('{');
							}
							parser.pos += 1;
						}
						'}' => {
							depth -= 1;
							if depth > 0 {
								expr.push('}');
							}
							parser.pos += 1;
						}
						c => {
							expr.push(c);
							parser.pos += 1;
						}
					}
				}
				let trimmed = expr.trim().to_string();
				if !trimmed.is_empty() {
					children.push(IRNode::ReactiveText(ReactiveTextNode {
						id: parser.lowerer.next_id(),
						expression: trimmed,
						dependencies: Vec::new(),
					}));
				}
			}
			Some(_) => {
				let text = read_text(parser).trim().to_string();
				if !text.is_empty() {
					children.push(IRNode::Text(TextNode {
						id: parser.lowerer.next_id(),
						value: text,
					}));
				}
			}
			None => break,
		}
	}
	Ok(())
}

fn parse_block(parser: &mut FlParser, parent_children: Option<&mut Vec<IRNode>>) -> Result<()> {
	parser.advance();
	parser.advance();
	let kind = parser.read_ident();
	match kind.as_str() {
		"if" => {
			parser.skip_ws();
			let mut condition = String::new();
			while parser.peek().is_some() && parser.peek() != Some('}') {
				condition.push(parser.advance().unwrap());
			}
			parser.expect_char('}')?;
			let mut consequent = Vec::new();
			parse_children(parser, &mut consequent)?;
			let mut alternate = Vec::new();
			parser.skip_ws();
			if parser.peek() == Some('{') && parser.peek_nth(1) == Some(':') {
				parser.advance();
				parser.advance();
				parser.read_ident();
				parser.expect_char('}')?;
				parse_children(parser, &mut alternate)?;
			}
			parser.skip_ws();
			if parser.starts_with("{/if}") {
				for _ in 0..5 {
					parser.advance();
				}
			}
			let id = parser.lowerer.next_id();
			push_node(
				parser,
				parent_children,
				IRNode::BlockIf(BlockIf {
					id,
					condition: condition.trim().to_string(),
					dependencies: Vec::new(),
					consequent,
					alternate,
				}),
			);
		}
		"each" => {
			let mut iterable = String::new();
			while parser.peek().is_some() && parser.peek() != Some('}') && !parser.starts_with("as ") {
				iterable.push(parser.advance().unwrap());
			}
			parser.skip_ws();
			let _ = parser.read_ident();
			let item_name = parser.read_ident();
			let mut index_name = None;
			parser.skip_ws();
			if parser.peek() == Some(',') {
				parser.advance();
				index_name = Some(parser.read_ident());
			}
			parser.expect_char('}')?;
			let mut body = Vec::new();
			parse_children(parser, &mut body)?;
			parser.skip_ws();
			if parser.starts_with("{/each}") {
				for _ in 0..7 {
					parser.advance();
				}
			}
			let id = parser.lowerer.next_id();
			push_node(
				parser,
				parent_children,
				IRNode::BlockEach(BlockEach {
					id,
					iterable: iterable.trim().to_string(),
					item_name,
					index_name,
					dependencies: Vec::new(),
					body,
				}),
			);
		}
		_ => miette::bail!("Unknown block type: {kind}"),
	}
	Ok(())
}

fn parse_attr_or_directive(
	parser: &mut FlParser,
	attrs: &mut Vec<Attribute>,
	props: &mut Vec<PropAssignment>,
	client_directive: &mut Option<ClientDirective>,
	is_component: bool,
) {
	let name = parser.read_ident();
	if parser.peek() == Some(':') {
		parser.advance();
		let directive = parser.read_ident();
		if name == "client" {
			*client_directive = match directive.as_str() {
				"load" => Some(ClientDirective::Load),
				"visible" => Some(ClientDirective::Visible),
				"idle" => Some(ClientDirective::Idle),
				_ => None,
			};
			return;
		}
		if name == "on" {
			let handler = if parser.peek() == Some('=') {
				parser.advance();
				parser.skip_ws();
				read_attr_value(parser)
			} else {
				String::new()
			};
			attrs.push(Attribute {
				name: format!("on{directive}"),
				value: AttrValue::Event {
					event: directive,
					handler,
					dependencies: Vec::new(),
				},
			});
			return;
		}
		parser.skip_ws();
		let val = if parser.peek() == Some('=') {
			parser.advance();
			parser.skip_ws();
			read_attr_value(parser)
		} else {
			"true".to_string()
		};
		let av = AttrValue::Static(val);
		let pa = PropAssignment {
			name: format!("{name}:{directive}"),
			value: av,
		};
		if is_component {
			props.push(pa);
		} else {
			attrs.push(Attribute {
				name: pa.name,
				value: pa.value,
			});
		}
		return;
	}
	parser.skip_ws();
	if parser.peek() == Some('=') {
		parser.advance();
		parser.skip_ws();
		let val = read_attr_value(parser);
		let av = if val.contains('(') || val.contains("$signal") {
			AttrValue::Dynamic {
				expression: val,
				dependencies: Vec::new(),
			}
		} else {
			AttrValue::Static(val)
		};
		if is_component {
			props.push(PropAssignment { name, value: av });
		} else {
			attrs.push(Attribute { name, value: av });
		}
	} else {
		let av = AttrValue::Static("true".to_string());
		if is_component {
			props.push(PropAssignment { name, value: av });
		} else {
			attrs.push(Attribute { name, value: av });
		}
	}
}

fn read_tag_name(parser: &mut FlParser) -> String {
	let mut s = String::new();
	while let Some(c) = parser.peek() {
		if c.is_alphanumeric() || c == '_' || c == '$' || c == '.' || c == '-' {
			s.push(c);
			parser.advance();
		} else {
			break;
		}
	}
	s
}

fn read_attr_value(parser: &mut FlParser) -> String {
	parser.skip_ws();
	if parser.peek() == Some('{') {
		let mut depth = 1i32;
		let mut s = String::new();
		parser.advance();
		while parser.pos < parser.chars.len() && depth > 0 {
			match parser.chars[parser.pos] {
				'{' => {
					depth += 1;
					s.push('{');
					parser.pos += 1;
				}
				'}' => {
					depth -= 1;
					if depth > 0 {
						s.push('}');
					}
					parser.pos += 1;
				}
				c => {
					s.push(c);
					parser.pos += 1;
				}
			}
		}
		s
	} else if parser.peek() == Some('"') || parser.peek() == Some('\'') {
		let quote = parser.advance().unwrap();
		let mut s = String::new();
		while let Some(c) = parser.peek() {
			if c == quote {
				parser.advance();
				break;
			}
			s.push(c);
			parser.advance();
		}
		s
	} else {
		parser.read_ident()
	}
}

fn read_text(parser: &mut FlParser) -> String {
	let mut s = String::new();
	while let Some(c) = parser.peek() {
		if c == '<' || c == '{' {
			break;
		}
		s.push(c);
		parser.advance();
	}
	s
}
