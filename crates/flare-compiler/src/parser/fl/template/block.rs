use super::super::FlParser;
use crate::ir::*;
use crate::parser::lex;

pub(super) fn parse_block(parser: &mut FlParser, parent_children: Option<&mut Vec<IRNode>>) -> Result<(), miette::Report> {
	parser.advance();
	parser.advance();
	let start_pos = parser.pos - 2;
	let kind = parser.read_ident();
	match kind.as_str() {
		"if" => parse_if_block(parser, parent_children, start_pos),
		"each" => parse_each_block(parser, parent_children, start_pos),
		"await" => parse_await_block(parser, parent_children, start_pos),
		_ => Err(miette::miette!("Unknown block type: {kind}")),
	}
}

fn parse_if_block(
	parser: &mut FlParser,
	parent_children: Option<&mut Vec<IRNode>>,
	start_pos: usize,
) -> Result<(), miette::Report> {
	parser.skip_ws();
	let mut condition = String::new();
	while parser.peek().is_some() && parser.peek() != Some('}') {
		condition.push(parser.advance().unwrap());
	}
	parser.expect_char('}')?;
	let mut consequent = Vec::new();
	super::element::parse_children(parser, &mut consequent)?;
	let mut alternate = Vec::new();
	parser.skip_ws();
	if parser.peek() == Some('{') && parser.peek_nth(1) == Some(':') {
		parser.advance();
		parser.advance();
		parser.read_ident();
		parser.expect_char('}')?;
		super::element::parse_children(parser, &mut alternate)?;
	}
	parser.skip_ws();
	if parser.starts_with("{/if}") {
		for _ in 0..5 {
			parser.advance();
		}
	}
	let id = parser.lowerer.next_id();
	super::push_node(
		parser,
		parent_children,
		IRNode::BlockIf(BlockIf {
			id,
			condition: condition.trim().to_string(),
			dependencies: Vec::new(),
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

fn parse_each_block(
	parser: &mut FlParser,
	parent_children: Option<&mut Vec<IRNode>>,
	start_pos: usize,
) -> Result<(), miette::Report> {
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
	let mut key_name = None;
	parser.skip_ws();
	if parser.peek() == Some('(') {
		parser.advance();
		let mut key = String::new();
		while parser.peek().is_some() && parser.peek() != Some(')') {
			key.push(parser.advance().unwrap());
		}
		parser.expect_char(')')?;
		key_name = Some(key.trim().to_string());
	}
	parser.expect_char('}')?;
	let mut body = Vec::new();
	super::element::parse_children(parser, &mut body)?;
	parser.skip_ws();
	if parser.starts_with("{/each}") {
		for _ in 0..7 {
			parser.advance();
		}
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
			key_name,
			dependencies: Vec::new(),
			body,
			span: Span {
				start: start_pos,
				end: parser.pos,
			},
		}),
	);
	Ok(())
}

fn parse_await_block(
	parser: &mut FlParser,
	parent_children: Option<&mut Vec<IRNode>>,
	start_pos: usize,
) -> Result<(), miette::Report> {
	parser.skip_ws();
	let mut expression = String::new();
	while parser.peek().is_some() && parser.peek() != Some('}') {
		expression.push(parser.advance().unwrap());
	}
	parser.expect_char('}')?;

	let mut pending = Vec::new();
	let mut then_name = None;
	let mut then_body = Vec::new();
	let mut catch_name = None;
	let mut catch_body = Vec::new();
	let mut phase = 0u8; // 0=pending, 1=then, 2=catch

	loop {
		parser.skip_ws();
		if parser.starts_with("{/await}") {
			for _ in 0..8 {
				parser.advance();
			}
			break;
		}
		if parser.starts_with("{:then") {
			parser.advance();
			parser.advance();
			parser.advance();
			parser.advance();
			parser.advance();
			parser.advance();
			parser.skip_ws();
			let mut name = String::new();
			while parser.peek().is_some() && parser.peek() != Some('}') {
				name.push(parser.advance().unwrap());
			}
			parser.expect_char('}')?;
			then_name = Some(name.trim().to_string());
			phase = 1;
			continue;
		}
		if parser.starts_with("{:catch") {
			parser.advance();
			parser.advance();
			parser.advance();
			parser.advance();
			parser.advance();
			parser.advance();
			parser.advance();
			parser.skip_ws();
			let mut name = String::new();
			while parser.peek().is_some() && parser.peek() != Some('}') {
				name.push(parser.advance().unwrap());
			}
			parser.expect_char('}')?;
			catch_name = Some(name.trim().to_string());
			phase = 2;
			continue;
		}
		match phase {
			0 => super::element::parse_children(parser, &mut pending)?,
			1 => super::element::parse_children(parser, &mut then_body)?,
			_ => super::element::parse_children(parser, &mut catch_body)?,
		}
	}

	let id = parser.lowerer.next_id();
	super::push_node(
		parser,
		parent_children,
		IRNode::BlockAwait(BlockAwait {
			id,
			expression: expression.trim().to_string(),
			dependencies: Vec::new(),
			pending,
			then_name,
			then_body,
			catch_name,
			catch_body,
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
				super::read_attr_value(parser)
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
					dependencies: Vec::new(),
				},
			});
			attrs.push(Attribute {
				name: format!("on{}", capitalize_first(&directive)),
				value: AttrValue::Event {
					event: "input".to_string(),
					handler: format!("(e) => {}.set(e.target.value)", expr),
					dependencies: Vec::new(),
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

fn capitalize_first(s: &str) -> String {
	let mut c = s.chars();
	match c.next() {
		None => String::new(),
		Some(f) => f.to_uppercase().to_string() + c.as_str(),
	}
}
