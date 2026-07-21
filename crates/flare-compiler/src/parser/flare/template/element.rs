use miette::Result;

use super::super::FlParser;
use super::block::parse_attr_or_directive;
use crate::ir::*;

pub fn parse_element(parser: &mut FlParser, parent_children: Option<&mut Vec<IRNode>>) -> Result<()> {
	let start_pos = parser.pos;
	parser.expect_char('<')?;
	parser.skip_ws();
	let tag = super::read_tag_name(parser);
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
						spreads: vec![],
						key: None,
						children: Vec::new(),
						is_static: true,
						span: Span {
							start: start_pos,
							end: parser.pos,
						},
					})
				};
				push_node(parser, parent_children, node);
				return Ok(());
			}
			Some('>') => {
				parser.advance();
				break;
			}
			Some(c) if c.is_alphanumeric() || c == '_' || c == '$' || c == '@' => {
				parse_attr_or_directive(parser, &mut attrs, &mut props, &mut client_directive, is_component);
			}
			_ => {
				let msg = format!("Unexpected char in attrs: {:?}", parser.peek());
				return Err(crate::parser::error::unexpected(&parser.lowerer.source, parser.pos, &msg).into());
			}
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
			spreads: vec![],
			key: None,
			children,
			is_static,
			span: Span {
				start: start_pos,
				end: parser.pos,
			},
		})
	};
	push_node(parser, parent_children, node);
	Ok(())
}

fn peek_is_keyword(parser: &FlParser, keyword: &str) -> bool {
	let prefix: String = (0..keyword.len()).filter_map(|i| parser.peek_nth(i)).collect();
	if prefix != keyword {
		return false;
	}
	let next = parser.peek_nth(keyword.len());
	matches!(next, Some('(') | Some(' ') | Some('\t') | Some('\n') | Some('\r'))
}

fn push_node(parser: &mut FlParser, parent_children: Option<&mut Vec<IRNode>>, node: IRNode) {
	match parent_children {
		Some(children) => children.push(node),
		None => parser.lowerer.root.push(node),
	}
}

pub fn parse_children(parser: &mut FlParser, children: &mut Vec<IRNode>) -> Result<()> {
	parse_children_internal(parser, children, false)
}

pub fn parse_children_internal(parser: &mut FlParser, children: &mut Vec<IRNode>, in_block: bool) -> Result<()> {
	loop {
		parser.skip_ws();
		match parser.peek() {
			Some('<') if parser.peek_nth(1) == Some('/') => return Ok(()),
			Some('<') => {
				parse_element(parser, Some(&mut *children))?;
			}
			Some('{') => {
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
							let id = parser.lowerer.next_id();
							children.push(IRNode::UnsafeHtml(UnsafeHtmlNode {
								id,
								expression: trimmed,
								span: Span {
									start: parser.pos - expr.len() - 7,
									end: parser.pos,
								},
							}));
						}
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
					let id = parser.lowerer.next_id();
					if trimmed == "children" {
						children.push(IRNode::Slot(SlotNode {
							id,
							name: None,
							fallback: Vec::new(),
							span: Span {
								start: parser.pos - expr.len() - 2,
								end: parser.pos,
							},
						}));
					} else {
						children.push(IRNode::ReactiveText(ReactiveTextNode {
							id,
							expression: trimmed,
							span: Span {
								start: parser.pos - expr.len() - 2,
								end: parser.pos,
							},
						}));
					}
				}
			}
			Some('}') if in_block => return Ok(()),
			Some(_) => {
				if peek_is_keyword(parser, "if") {
					for _ in 0..2 {
						parser.advance();
					}
					super::block::parse_if_statement(parser, Some(&mut *children))?;
					continue;
				}
				if peek_is_keyword(parser, "for") {
					for _ in 0..3 {
						parser.advance();
					}
					super::block::parse_for_statement(parser, Some(&mut *children))?;
					continue;
				}
				if peek_is_keyword(parser, "while") {
					for _ in 0..5 {
						parser.advance();
					}
					super::block::parse_while_statement(parser, Some(&mut *children))?;
					continue;
				}
				if peek_is_keyword(parser, "switch") {
					for _ in 0..6 {
						parser.advance();
					}
					super::block::parse_switch_statement(parser, Some(&mut *children))?;
					continue;
				}
				let start = parser.pos;
				let text = super::read_text(parser).trim().to_string();
				if !text.is_empty() {
					let id = parser.lowerer.next_id();
					children.push(IRNode::Text(TextNode {
						id,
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
