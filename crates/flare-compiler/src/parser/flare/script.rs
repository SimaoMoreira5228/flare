use miette::Result;

use super::FlParser;
use crate::ir::*;

fn strip_arrow(body: &str) -> String {
	let t = body.trim();
	if let Some(rest) = t.strip_prefix("() => ") {
		return rest.to_string();
	}
	if let Some(rest) = t.strip_prefix("()=> ") {
		return rest.to_string();
	}
	if let Some(rest) = t.strip_prefix("()=>") {
		return rest.to_string();
	}
	body.to_string()
}

pub fn parse_script_block(parser: &mut FlParser, _source: &str) -> Result<()> {
	parser.advance();
	for _ in 0..6 {
		parser.advance();
	}
	parser.skip_ws();

	while parser.peek() == Some(' ') || parser.peek() == Some('\t') {
		parser.advance();
	}
	if parser.peek() == Some('l') {
		while parser.peek() != Some('>') && parser.peek().is_some() {
			parser.advance();
		}
	}
	parser.expect_char('>')?;

	parse_declarations(parser)?;

	while parser.starts_with("</") {
		while parser.peek().is_some() && parser.peek() != Some('>') {
			parser.advance();
		}
		if parser.peek() == Some('>') {
			parser.advance();
		}
	}
	Ok(())
}

pub fn parse_declarations(parser: &mut FlParser) -> Result<()> {
	loop {
		parser.skip_ws();
		if parser.starts_with("</") {
			return Ok(());
		}
		if parser.pos >= parser.chars.len() || parser.peek() == Some('<') || parser.peek() == Some('{') {
			return Ok(());
		}

		if parser.starts_with("let ")
			|| parser.starts_with("let\t")
			|| parser.starts_with("const ")
			|| parser.starts_with("const\t")
			|| parser.starts_with("var ")
			|| parser.starts_with("var\t")
		{
			while parser.peek().map(|c| !c.is_whitespace()).unwrap_or(false) {
				parser.advance();
			}
			parser.skip_ws();
			let name = parser.read_ident();
			parser.skip_ws();

			if parser.peek() == Some(':') {
				parser.advance();
				while let Some(c) = parser.peek() {
					if c.is_alphanumeric()
						|| c == '_' || c == '$'
						|| c == '|' || c == '<'
						|| c == '>' || c == '['
						|| c == ']' || c == '('
						|| c == ')' || c == '.'
						|| c == ','
					{
						parser.advance();
					} else {
						break;
					}
				}
				parser.skip_ws();
			}

			if parser.peek() == Some('=') {
				parser.advance();
				parser.skip_ws();
				let callee = parser.read_ident();
				let body = if parser.peek() == Some('(') {
					parser.advance();
					let start = parser.pos;
					let mut depth = 1i32;
					while parser.pos < parser.chars.len() && depth > 0 {
						match parser.chars[parser.pos] {
							'(' => depth += 1,
							')' => depth -= 1,
							_ => {}
						}
						parser.pos += 1;
					}
					let end = parser.pos - 1;
					strip_arrow(&parser.chars[start..end].iter().collect::<String>())
				} else {
					String::new()
				};
				match callee.as_str() {
					"$signal" | "flare_signal" => {
						let id = parser.lowerer.next_id();
						parser.lowerer.signals.push(SignalDecl {
							id,
							name,
							initial_value: if body.is_empty() { None } else { Some(body) },
						});
					}
					"$derived" | "flare_derived" => {
						let id = parser.lowerer.next_id();
						parser.lowerer.derived.push(DerivedDecl { id, name, body });
					}
					"$await" | "flare_await" => {
						let id = parser.lowerer.next_id();
						parser.lowerer.awaits.push(AwaitDecl { id, name, body });
					}
					_ => {}
				}
			}

			if parser.peek() == Some(';') {
				parser.advance();
			}
			continue;
		}

		if parser.starts_with("$effect") || parser.starts_with("flare_effect") {
			let callee = parser.read_ident();
			let body = if parser.peek() == Some('(') {
				parser.advance();
				let start = parser.pos;
				let mut depth = 1i32;
				while parser.pos < parser.chars.len() && depth > 0 {
					match parser.chars[parser.pos] {
						'(' => depth += 1,
						')' => depth -= 1,
						_ => {}
					}
					parser.pos += 1;
				}
				let end = parser.pos - 1;
				strip_arrow(&parser.chars[start..end].iter().collect::<String>())
			} else {
				String::new()
			};
			if callee == "$effect" || callee == "flare_effect" {
				let id = parser.lowerer.next_id();
				parser.lowerer.effects.push(EffectDecl { id, body });
			}
			if parser.peek() == Some(';') {
				parser.advance();
			}
			continue;
		}

		break Ok(());
	}
}
