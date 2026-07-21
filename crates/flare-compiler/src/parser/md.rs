use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use miette::Result;
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

use crate::ir::*;
use crate::parser::flare::{self, FlParser, template};
use crate::parser::jsx::lower::JsxLower;

pub fn parse_md(source: &str) -> Result<ComponentIR> {
	let (content, scripts, styles) = extract_blocks(source);
	let mut lowerer = JsxLower::new(source);

	for s in scripts {
		let mut parser = FlParser {
			lowerer,
			pos: 0,
			chars: s.chars().collect(),
		};
		if let Some(start) = s.find('>') {
			parser.pos = start + 1;
		}

		flare::script::parse_declarations(&mut parser)?;
		lowerer = parser.lowerer;
	}

	for s in styles {
		if let Some(start) = s.find('>')
			&& let Some(end) = s.rfind('<')
		{
			let css = s[start + 1..end].to_string();
			let mut hasher = DefaultHasher::new();
			css.hash(&mut hasher);
			let hash = format!("md-{:x}", hasher.finish());

			lowerer.styles.push(ScopedStyle {
				hash,
				css,
				global: false,
			});
		}
	}

	let mut options = Options::empty();
	options.insert(Options::ENABLE_STRIKETHROUGH);
	options.insert(Options::ENABLE_TABLES);
	options.insert(Options::ENABLE_FOOTNOTES);
	options.insert(Options::ENABLE_TASKLISTS);
	options.insert(Options::ENABLE_HEADING_ATTRIBUTES);

	let parser = Parser::new_ext(&content, options);
	let mut nodes = Vec::new();
	let mut stack: Vec<IRNode> = Vec::new();

	for event in parser {
		match event {
			Event::Start(tag) => {
				let node = match tag {
					Tag::Heading { level, .. } => {
						let tag_name = format!("h{}", level as u32);
						IRNode::Element(ElementNode {
							id: lowerer.next_id(),
							tag: tag_name,
							attrs: Vec::new(),
							spreads: vec![],
							key: None,
							children: Vec::new(),
							is_static: false,
							span: Span::default(),
						})
					}
					Tag::Paragraph => IRNode::Element(ElementNode {
						id: lowerer.next_id(),
						tag: "p".to_string(),
						attrs: Vec::new(),
						spreads: vec![],
						key: None,
						children: Vec::new(),
						is_static: false,
						span: Span::default(),
					}),
					Tag::Strong => IRNode::Element(ElementNode {
						id: lowerer.next_id(),
						tag: "strong".to_string(),
						attrs: Vec::new(),
						spreads: vec![],
						key: None,
						children: Vec::new(),
						is_static: false,
						span: Span::default(),
					}),
					Tag::Emphasis => IRNode::Element(ElementNode {
						id: lowerer.next_id(),
						tag: "em".to_string(),
						attrs: Vec::new(),
						spreads: vec![],
						key: None,
						children: Vec::new(),
						is_static: false,
						span: Span::default(),
					}),
					Tag::Link { dest_url, .. } => {
						let attrs = vec![Attribute {
							name: "href".to_string(),
							value: AttrValue::Static(dest_url.to_string()),
						}];
						IRNode::Element(ElementNode {
							id: lowerer.next_id(),
							tag: "a".to_string(),
							attrs,
							spreads: vec![],
							key: None,
							children: Vec::new(),
							is_static: false,
							span: Span::default(),
						})
					}
					Tag::List(ordered) => IRNode::Element(ElementNode {
						id: lowerer.next_id(),
						tag: if ordered.is_some() {
							"ol".to_string()
						} else {
							"ul".to_string()
						},
						attrs: Vec::new(),
						spreads: vec![],
						key: None,
						children: Vec::new(),
						is_static: false,
						span: Span::default(),
					}),
					Tag::Item => IRNode::Element(ElementNode {
						id: lowerer.next_id(),
						tag: "li".to_string(),
						attrs: Vec::new(),
						spreads: vec![],
						key: None,
						children: Vec::new(),
						is_static: false,
						span: Span::default(),
					}),
					Tag::CodeBlock(_) => IRNode::Element(ElementNode {
						id: lowerer.next_id(),
						tag: "pre".to_string(),
						attrs: Vec::new(),
						spreads: vec![],
						key: None,
						children: Vec::new(),
						is_static: false,
						span: Span::default(),
					}),
					Tag::BlockQuote(_) => IRNode::Element(ElementNode {
						id: lowerer.next_id(),
						tag: "blockquote".to_string(),
						attrs: Vec::new(),
						spreads: vec![],
						key: None,
						children: Vec::new(),
						is_static: false,
						span: Span::default(),
					}),
					Tag::Table(_) => IRNode::Element(ElementNode {
						id: lowerer.next_id(),
						tag: "table".to_string(),
						attrs: Vec::new(),
						spreads: vec![],
						key: None,
						children: Vec::new(),
						is_static: false,
						span: Span::default(),
					}),
					Tag::TableHead => IRNode::Element(ElementNode {
						id: lowerer.next_id(),
						tag: "thead".to_string(),
						attrs: Vec::new(),
						spreads: vec![],
						key: None,
						children: Vec::new(),
						is_static: false,
						span: Span::default(),
					}),
					Tag::TableRow => IRNode::Element(ElementNode {
						id: lowerer.next_id(),
						tag: "tr".to_string(),
						attrs: Vec::new(),
						spreads: vec![],
						key: None,
						children: Vec::new(),
						is_static: false,
						span: Span::default(),
					}),
					Tag::TableCell => {
						let is_thead = stack
							.last()
							.is_some_and(|p| matches!(p, IRNode::Element(e) if e.tag == "thead"));
						IRNode::Element(ElementNode {
							id: lowerer.next_id(),
							tag: if is_thead { "th".to_string() } else { "td".to_string() },
							attrs: Vec::new(),
							spreads: vec![],
							key: None,
							children: Vec::new(),
							is_static: false,
							span: Span::default(),
						})
					}
					_ => continue,
				};
				stack.push(node);
			}
			Event::End(tag) => {
				if let Some(mut node) = stack.pop() {
					if let TagEnd::CodeBlock = tag
						&& let IRNode::Element(ref mut el) = node
					{
						let code_el = ElementNode {
							id: lowerer.next_id(),
							tag: "code".to_string(),
							attrs: Vec::new(),
							spreads: vec![],
							key: None,
							children: el.children.drain(..).collect(),
							is_static: false,
							span: Span::default(),
						};
						el.children.push(IRNode::Element(code_el));
					}

					if let Some(parent) = stack.last_mut() {
						if let IRNode::Element(p_el) = parent {
							p_el.children.push(node);
						}
					} else {
						nodes.push(node);
					}
				}
			}
			Event::Text(text) => {
				let sub_nodes = parse_reactive_text(&text, &mut lowerer);
				if let Some(parent) = stack.last_mut() {
					if let IRNode::Element(p_el) = parent {
						p_el.children.extend(sub_nodes);
					}
				} else {
					nodes.extend(sub_nodes);
				}
			}
			Event::Code(code) => {
				let el = ElementNode {
					id: lowerer.next_id(),
					tag: "code".to_string(),
					attrs: Vec::new(),
					spreads: vec![],
					key: None,
					children: vec![IRNode::Text(TextNode {
						id: lowerer.next_id(),
						value: code.to_string(),
						span: Span::default(),
					})],
					is_static: false,
					span: Span::default(),
				};
				if let Some(parent) = stack.last_mut() {
					if let IRNode::Element(p_el) = parent {
						p_el.children.push(IRNode::Element(el));
					}
				} else {
					nodes.push(IRNode::Element(el));
				}
			}
			Event::Html(html) | Event::InlineHtml(html) => {
				let mut html_nodes = Vec::new();
				let mut parser = FlParser {
					lowerer,
					pos: 0,
					chars: html.chars().collect(),
				};
				if template::element::parse_children(&mut parser, &mut html_nodes).is_ok() {
					lowerer = parser.lowerer;
					if let Some(parent) = stack.last_mut() {
						if let IRNode::Element(p_el) = parent {
							p_el.children.extend(html_nodes);
						}
					} else {
						nodes.extend(html_nodes);
					}
				} else {
					lowerer = parser.lowerer;
				}
			}
			_ => {}
		}
	}

	let mut ir = lowerer.take_ir();
	ir.root = nodes;
	Ok(ir)
}

fn extract_blocks(source: &str) -> (String, Vec<String>, Vec<String>) {
	let mut content = source.to_string();
	let mut scripts = Vec::new();
	let mut styles = Vec::new();

	let mut i = 0;
	while i < content.len() {
		let remaining = &content[i..];
		if let Some(start) = remaining.find("<script") {
			let line_start = remaining[..start].rfind('\n').map(|idx| idx + 1).unwrap_or(0);
			if remaining[line_start..start].trim().is_empty()
				&& let Some(end) = remaining[start..].find("</script>")
			{
				let full_start = i + start;
				let full_end = i + start + end + 9;
				scripts.push(content[full_start..full_end].to_string());
				content.replace_range(full_start..full_end, "");
				continue;
			}
		}

		if let Some(start) = remaining.find("<style") {
			let line_start = remaining[..start].rfind('\n').map(|idx| idx + 1).unwrap_or(0);
			if remaining[line_start..start].trim().is_empty()
				&& let Some(end) = remaining[start..].find("</style>")
			{
				let full_start = i + start;
				let full_end = i + start + end + 8;
				styles.push(content[full_start..full_end].to_string());
				content.replace_range(full_start..full_end, "");
				continue;
			}
		}

		if let Some(next_line) = remaining.find('\n') {
			i += next_line + 1;
		} else {
			break;
		}
	}

	(content, scripts, styles)
}

fn parse_reactive_text(text: &str, lowerer: &mut JsxLower) -> Vec<IRNode> {
	let mut nodes = Vec::new();
	let mut current = text;

	while let Some(start) = current.find('{') {
		if let Some(end) = current[start..].find('}') {
			if start > 0 {
				nodes.push(IRNode::Text(TextNode {
					id: lowerer.next_id(),
					value: current[..start].to_string(),
					span: Span::default(),
				}));
			}
			let expression = current[start + 1..start + end].to_string();
			nodes.push(IRNode::ReactiveText(ReactiveTextNode {
				id: lowerer.next_id(),
				expression,
				span: Span::default(),
			}));
			current = &current[start + end + 1..];
		} else {
			break;
		}
	}

	if !current.is_empty() {
		nodes.push(IRNode::Text(TextNode {
			id: lowerer.next_id(),
			value: current.to_string(),
			span: Span::default(),
		}));
	}

	nodes
}
