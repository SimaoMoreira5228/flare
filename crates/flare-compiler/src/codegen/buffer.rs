use sourcemap::SourceMapBuilder;

use crate::ir::Span;

pub struct CodeBuffer {
	lines: Vec<String>,
	indent_level: usize,
	indent_str: &'static str,
	builder: SourceMapBuilder,
	current_line: u32,
	source_lines: Vec<usize>,
}

impl CodeBuffer {
	pub fn new(source: &str, path: &str) -> Self {
		let mut source_lines = vec![0];
		for (i, c) in source.char_indices() {
			if c == '\n' {
				source_lines.push(i + 1);
			}
		}

		let mut builder = SourceMapBuilder::new(None);
		let src_id = builder.add_source(path);
		builder.set_source_contents(src_id, Some(source));

		Self {
			lines: Vec::new(),
			indent_level: 0,
			indent_str: "\t",
			builder,
			current_line: 0,
			source_lines,
		}
	}

	pub fn line(&mut self, text: impl Into<String>) {
		self.line_with_span(text, None);
	}

	pub fn line_with_span(&mut self, text: impl Into<String>, span: Option<Span>) {
		let text = text.into();
		let indent = self.indent_str.repeat(self.indent_level);
		let full_line = if text.is_empty() {
			String::new()
		} else {
			format!("{}{}", indent, text)
		};

		if let Some(s) = span {
			let (src_line, src_col) = self.offset_to_line_col(s.start);
			self.builder
				.add(self.current_line, indent.len() as u32, src_line, src_col, None, None, false);
		}

		self.lines.push(full_line);
		self.current_line += 1;
	}

	pub fn line_raw(&mut self, text: impl Into<String>) {
		self.lines.push(text.into());
		self.current_line += 1;
	}

	pub fn indent(&mut self) {
		self.indent_level += 1;
	}

	pub fn dedent(&mut self) {
		self.indent_level = self.indent_level.saturating_sub(1);
	}

	fn offset_to_line_col(&self, offset: usize) -> (u32, u32) {
		let line = match self.source_lines.binary_search(&offset) {
			Ok(l) => l,
			Err(l) => l - 1,
		};
		let col = offset - self.source_lines[line];
		(line as u32, col as u32)
	}

	pub fn into_output(self) -> (String, String) {
		let js = self.lines.join("\n");
		let mut map_buf = Vec::new();
		if self.builder.into_sourcemap().to_writer(&mut map_buf).is_err() || map_buf.is_empty() {
			return (js, String::new());
		}
		let map_str = String::from_utf8(map_buf).unwrap_or_default();
		(js, map_str)
	}
}

impl Default for CodeBuffer {
	fn default() -> Self {
		Self::new("", "")
	}
}
