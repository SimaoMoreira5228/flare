use miette::Result;

use super::super::FlParser;
use super::block::parse_attr_or_directive;
use crate::ir::*;

pub fn parse_element(parser: &mut FlParser, parent_children: Option<&mut Vec<IRNode>>) -> Result<()> {
	let start_pos = parser.pos;
	parser.expect_char('<')?;
	parser.skip_ws();
	if parser.peek() == Some('{') && parser.peek_nth(1) == Some('#') {
		return super::block::parse_block(parser, parent_children);
	}
	let tag = super::read_tag_name(parser);
	if tag == "slot" || tag == "Slot" {
		return parse_slot(parser, parent_children);
	}
	let is_component = tag.chars().next().is_some_and(|c| c.is_uppercase());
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
						span: Span {
							start: start_pos,
							end: parser.pos,
						},
					})
				} else {
					IRNode::Element(ElementNode {
						id,
						tag,
						attrs,
						children: Vec::new(),
						is_static: true,
						span: Span {
							start: start_pos,
							end: parser.pos,
						},
					})
				};
				super::push_node(parser, parent_children, node);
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
			span: Span {
				start: start_pos,
				end: parser.pos,
			},
		})
	} else {
		let is_static = children.is_empty() && attrs.iter().all(|a| matches!(a.value, AttrValue::Static(_)));
		IRNode::Element(ElementNode {
			id,
			tag,
			attrs,
			children,
			is_static,
			span: Span {
				start: start_pos,
				end: parser.pos,
			},
		})
	};
	super::push_node(parser, parent_children, node);
	Ok(())
}

fn parse_slot(parser: &mut FlParser, parent_children: Option<&mut Vec<IRNode>>) -> Result<()> {
	let start_pos = parser.pos;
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
			let val = super::read_attr_value(parser);
			if attr == "name" {
				slot_name = Some(val);
			}
		}
	}
	if parser.peek() == Some('/') {
		parser.advance();
	}
	parser.expect_char('>')?;
	super::push_node(
		parser,
		parent_children,
		IRNode::Slot(SlotNode {
			id,
			name: slot_name,
			fallback: Vec::new(),
			span: Span {
				start: start_pos,
				end: parser.pos,
			},
		}),
	);
	Ok(())
}

pub fn parse_children(parser: &mut FlParser, children: &mut Vec<IRNode>) -> Result<()> {
	loop {
		parser.skip_ws();
		match parser.peek() {
			Some('<') if parser.peek_nth(1) == Some('/') => return Ok(()),
			Some('<') if parser.peek_nth(1) == Some('{') => {
				parser.advance();
				super::block::parse_block(parser, Some(children))?;
			}
			Some('<') => {
				parse_element(parser, Some(children))?;
			}
			Some('{') => {
				if parser.peek_nth(1) == Some('#') {
					super::block::parse_block(parser, Some(children))?;
					continue;
				}
				if parser.peek_nth(1) == Some(':') || parser.peek_nth(1) == Some('/') {
					return Ok(());
				}
				if parser.peek_nth(1) == Some('@') {
					parser.advance();
					parser.advance();
					let directive = parser.read_ident();
					if directive == "html" {
						parser.skip_ws();
						let mut depth = 1i32;
						let mut expr = String::new();
						while parser.pos < parser.chars.len() && depth > 0 {
							match parser.chars[parser.pos] {
								'{' => depth += 1,
								'}' => depth -= 1,
								_ => {}
							}
							if depth > 0 {
								expr.push(parser.chars[parser.pos]);
								parser.pos += 1;
							}
						}
						if parser.peek() == Some('}') {
							parser.advance();
						}
						let trimmed = expr.trim().to_string();
						if !trimmed.is_empty() {
							children.push(IRNode::UnsafeHtml(UnsafeHtmlNode {
								id: parser.lowerer.next_id(),
								expression: trimmed,
								span: Span {
									start: parser.pos - expr.len() - 7,
									end: parser.pos,
								},
							}));
						}
						continue;
					}
					continue;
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
						span: Span {
							start: parser.pos - expr.len() - 2,
							end: parser.pos,
						},
					}));
				}
			}
			Some(_) => {
				let start = parser.pos;
				let text = super::read_text(parser).trim().to_string();
				if !text.is_empty() {
					children.push(IRNode::Text(TextNode {
						id: parser.lowerer.next_id(),
						value: text,
						span: Span { start, end: parser.pos },
					}));
				}
			}
			None => break,
		}
	}
	Ok(())
}
