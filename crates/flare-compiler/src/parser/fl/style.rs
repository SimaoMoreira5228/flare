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
	parser.skip_ws();

	let mut is_scoped = false;
	if parser.starts_with("scoped") || parser.starts_with("scoped>") {
		is_scoped = true;
	}

	while parser.peek().is_some() && parser.peek() != Some('>') {
		if parser.starts_with("scoped") {
			is_scoped = true;
		}
		parser.advance();
	}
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

	if !trimmed.is_empty() && is_scoped {
		let mut hasher = DefaultHasher::new();
		trimmed.hash(&mut hasher);
		let hash = format!("{:x}", hasher.finish());
		parser.lowerer.styles.push(ScopedStyle { hash, css: trimmed });
	}

	Ok(())
}
