pub mod block;
pub mod element;

use miette::Result;

use super::FlParser;
use crate::ir::*;

pub fn parse_template(parser: &mut FlParser, _source: &str) -> Result<()> {
	let mut children = Vec::new();
	let result = element::parse_children_internal(parser, &mut children, false);
	parser.lowerer.root.extend(children);
	result
}

pub fn parse_template_into(parser: &mut FlParser, children: &mut Vec<IRNode>) -> Result<()> {
	element::parse_children_internal(parser, children, false)
}

fn push_node(parser: &mut FlParser, parent_children: Option<&mut Vec<IRNode>>, node: IRNode) {
	match parent_children {
		Some(children) => children.push(node),
		None => parser.lowerer.root.push(node),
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
