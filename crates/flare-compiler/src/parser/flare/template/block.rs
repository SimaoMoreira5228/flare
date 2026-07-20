use super::super::FlParser;
use crate::ir::*;
use crate::parser::lex;

pub(crate) fn parse_if_statement(
	parser: &mut FlParser,
	parent_children: Option<&mut Vec<IRNode>>,
) -> Result<(), miette::Report> {
	let start_pos = parser.pos;
	parser.skip_ws();
	parser.expect_char('(')?;
	let mut condition = String::new();
	let mut depth = 1i32;
	while parser.pos < parser.chars.len() && depth > 0 {
		match parser.chars[parser.pos] {
			'(' => depth += 1,
			')' => depth -= 1,
			_ => {}
		}
		if depth > 0 {
			condition.push(parser.chars[parser.pos]);
			parser.pos += 1;
		}
	}
	if depth == 0 {
		parser.pos += 1;
	}
	parser.skip_ws();
	parser.expect_char('{')?;
	let mut consequent = Vec::new();
	super::element::parse_children_internal(parser, &mut consequent, true)?;
	if parser.peek() == Some('}') {
		parser.advance();
	}
	let mut alternate = Vec::new();
	parser.skip_ws();
	let saved = parser.pos;
	let mut word = String::new();
	while parser.peek().map(|c| c.is_alphabetic() || c == '_').unwrap_or(false) {
		word.push(parser.advance().unwrap());
	}
	if word == "else" {
		parser.skip_ws();
		if parser.peek().map(|c| c.is_alphabetic() || c == '_').unwrap_or(false) {
			let saved2 = parser.pos;
			let mut next_word = String::new();
			while parser.peek().map(|c| c.is_alphabetic() || c == '_').unwrap_or(false) {
				next_word.push(parser.advance().unwrap());
			}
			if next_word == "if" {
				parse_if_statement(parser, Some(&mut alternate))?;
			} else {
				parser.pos = saved2;
				if parser.peek() == Some('{') {
					parser.advance();
					super::element::parse_children_internal(parser, &mut alternate, true)?;
					if parser.peek() == Some('}') {
						parser.advance();
					}
				}
			}
		} else if parser.peek() == Some('{') {
			parser.advance();
			super::element::parse_children_internal(parser, &mut alternate, true)?;
			if parser.peek() == Some('}') {
				parser.advance();
			}
		}
	} else {
		parser.pos = saved;
	}
	let id = parser.lowerer.next_id();
	super::push_node(
		parser,
		parent_children,
		IRNode::BlockIf(BlockIf {
			id,
			condition: condition.trim().to_string(),
			consequent,
			alternate,
			span: Span {
				start: start_pos,
				end: parser.pos,
			},
		}),
	);
	Ok(())
}

pub(crate) fn parse_for_statement(
	parser: &mut FlParser,
	parent_children: Option<&mut Vec<IRNode>>,
) -> Result<(), miette::Report> {
	let start_pos = parser.pos;
	parser.skip_ws();
	parser.expect_char('(')?;
	parser.skip_ws();
	let mut item_name = String::new();
	while parser
		.peek()
		.map(|c| c.is_alphanumeric() || c == '_' || c == '$')
		.unwrap_or(false)
	{
		item_name.push(parser.advance().unwrap());
	}
	parser.skip_ws();
	let mut index_name = None;
	if parser.peek() == Some(',') {
		parser.advance();
		parser.skip_ws();
		let mut idx = String::new();
		while parser
			.peek()
			.map(|c| c.is_alphanumeric() || c == '_' || c == '$')
			.unwrap_or(false)
		{
			idx.push(parser.advance().unwrap());
		}
		index_name = Some(idx);
		parser.skip_ws();
	}
	let mut keyword = String::new();
	while parser.peek().map(|c| c.is_alphabetic() || c == '_').unwrap_or(false) {
		keyword.push(parser.advance().unwrap());
	}
	parser.skip_ws();
	let mut depth = 1i32;
	let mut iterable = String::new();
	while parser.pos < parser.chars.len() && depth > 0 {
		match parser.chars[parser.pos] {
			'(' => depth += 1,
			')' => depth -= 1,
			_ => {}
		}
		if depth > 0 {
			iterable.push(parser.chars[parser.pos]);
			parser.pos += 1;
		}
	}
	if depth == 0 {
		parser.pos += 1;
	}
	parser.skip_ws();
	parser.expect_char('{')?;
	let mut body = Vec::new();
	super::element::parse_children_internal(parser, &mut body, true)?;
	if parser.peek() == Some('}') {
		parser.advance();
	}
	let id = parser.lowerer.next_id();
	super::push_node(
		parser,
		parent_children,
		IRNode::BlockEach(BlockEach {
			id,
			iterable: iterable.trim().to_string(),
			item_name,
			index_name,
			key_name: None,
			body,
			span: Span {
				start: start_pos,
				end: parser.pos,
			},
		}),
	);
	Ok(())
}

pub(crate) fn parse_while_statement(
	parser: &mut FlParser,
	parent_children: Option<&mut Vec<IRNode>>,
) -> Result<(), miette::Report> {
	let start_pos = parser.pos;
	parser.skip_ws();
	parser.expect_char('(')?;
	let mut depth = 1i32;
	let mut condition = String::new();
	while parser.pos < parser.chars.len() && depth > 0 {
		match parser.chars[parser.pos] {
			'(' => depth += 1,
			')' => depth -= 1,
			_ => {}
		}
		if depth > 0 {
			condition.push(parser.chars[parser.pos]);
			parser.pos += 1;
		}
	}
	if depth == 0 {
		parser.pos += 1;
	}
	parser.skip_ws();
	parser.expect_char('{')?;
	let mut body = Vec::new();
	super::element::parse_children_internal(parser, &mut body, true)?;
	if parser.peek() == Some('}') {
		parser.advance();
	}
	let id = parser.lowerer.next_id();
	super::push_node(
		parser,
		parent_children,
		IRNode::BlockWhile(BlockWhile {
			id,
			condition: condition.trim().to_string(),
			body,
			span: Span {
				start: start_pos,
				end: parser.pos,
			},
		}),
	);
	Ok(())
}

pub(crate) fn parse_switch_statement(
	parser: &mut FlParser,
	parent_children: Option<&mut Vec<IRNode>>,
) -> Result<(), miette::Report> {
	let start_pos = parser.pos;
	parser.skip_ws();
	parser.expect_char('(')?;
	let mut depth = 1i32;
	let mut expression = String::new();
	while parser.pos < parser.chars.len() && depth > 0 {
		match parser.chars[parser.pos] {
			'(' => depth += 1,
			')' => depth -= 1,
			_ => {}
		}
		if depth > 0 {
			expression.push(parser.chars[parser.pos]);
			parser.pos += 1;
		}
	}
	if depth == 0 {
		parser.pos += 1;
	}
	parser.skip_ws();
	parser.expect_char('{')?;
	let mut cases = Vec::new();
	loop {
		parser.skip_ws();
		if parser.peek() == Some('}') {
			parser.advance();
			break;
		}
		let saved = parser.pos;
		let mut kw = String::new();
		while parser.peek().map(|c| c.is_alphabetic() || c == '_').unwrap_or(false) {
			kw.push(parser.advance().unwrap());
		}
		match kw.as_str() {
			"case" => {
				parser.skip_ws();
				let mut value = String::new();
				while parser.peek().is_some() && parser.peek() != Some(':') {
					value.push(parser.advance().unwrap());
				}
				parser.expect_char(':')?;
				parser.skip_ws();
				let mut body = Vec::new();
				super::element::parse_children_internal(parser, &mut body, true)?;
				cases.push(SwitchCase {
					value: Some(value.trim().to_string()),
					body,
				});
			}
			"default" => {
				parser.expect_char(':')?;
				parser.skip_ws();
				let mut body = Vec::new();
				super::element::parse_children_internal(parser, &mut body, true)?;
				cases.push(SwitchCase { value: None, body });
			}
			_ => {
				parser.pos = saved;
				break;
			}
		}
	}
	let id = parser.lowerer.next_id();
	super::push_node(
		parser,
		parent_children,
		IRNode::BlockSwitch(BlockSwitch {
			id,
			expression: expression.trim().to_string(),
			cases,
			span: Span {
				start: start_pos,
				end: parser.pos,
			},
		}),
	);
	Ok(())
}

pub(super) fn parse_attr_or_directive(
	parser: &mut FlParser,
	attrs: &mut Vec<Attribute>,
	props: &mut Vec<PropAssignment>,
	client_directive: &mut Option<ClientDirective>,
	is_component: bool,
) {
	if parser.starts_with("@") {
		parser.advance();
		let event = parser.read_ident();
		let handler = if parser.peek() == Some('=') {
			parser.advance();
			parser.skip_ws();
			super::read_attr_value(parser)
		} else {
			String::new()
		};
		attrs.push(Attribute {
			name: format!("on{event}"),
			value: AttrValue::Event { event, handler },
		});
		return;
	}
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
		if name == "bind" {
			let val = if parser.peek() == Some('=') {
				parser.advance();
				parser.skip_ws();
				super::read_attr_value(parser)
			} else {
				String::new()
			};
			let expr = val.trim().trim_start_matches('{').trim_end_matches('}').trim().to_string();
			attrs.push(Attribute {
				name: directive.clone(),
				value: AttrValue::Dynamic {
					expression: format!("{}()", expr),
				},
			});
			attrs.push(Attribute {
				name: format!("on{}", capitalize_first(&directive)),
				value: AttrValue::Event {
					event: "input".to_string(),
					handler: format!("(e) => {}.set(e.target.value)", expr),
				},
			});
			return;
		}
		parser.skip_ws();
		let val = if parser.peek() == Some('=') {
			parser.advance();
			parser.skip_ws();
			super::read_attr_value(parser)
		} else {
			"true".to_string()
		};
		let pa = PropAssignment {
			name: format!("{name}:{directive}"),
			value: AttrValue::Static(val),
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
		let val = super::read_attr_value(parser);
		let av = if lex::is_likely_dynamic(&val) {
			AttrValue::Dynamic { expression: val }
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

fn capitalize_first(s: &str) -> String {
	crate::util::capitalize(s)
}
