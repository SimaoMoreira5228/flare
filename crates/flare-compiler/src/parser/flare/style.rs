use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use miette::Result;

use super::FlParser;
use crate::ir::*;

pub(super) fn parse_style_block(parser: &mut FlParser, _source: &str) -> Result<()> {
	parser.advance();
	for _ in 0..5 {
		parser.advance();
	}
	let attr_start = parser.pos;
	while parser.peek().is_some() && parser.peek() != Some('>') {
		parser.advance();
	}
	let attrs: String = parser.chars[attr_start..parser.pos].iter().collect();
	let is_global = attrs.split_whitespace().any(|w| w == "global");
	parser.expect_char('>')?;

	let start = parser.pos;
	while parser.pos < parser.chars.len() && !parser.starts_with("</") {
		parser.pos += 1;
	}
	let css: String = parser.chars[start..parser.pos].iter().collect();
	let trimmed = css.trim().to_string();

	if parser.starts_with("</") {
		while parser.peek().is_some() && parser.peek() != Some('>') {
			parser.advance();
		}
		parser.advance();
	}

	if !trimmed.is_empty() {
		let mut hasher = DefaultHasher::new();
		trimmed.hash(&mut hasher);
		let hash = format!("{:x}", hasher.finish());
		parser.lowerer.styles.push(ScopedStyle {
			hash,
			css: trimmed,
			global: is_global,
		});
	}

	Ok(())
}
