/// FIXME: add source map tracking for each emitted line.

#[derive(Debug)]
pub struct CodeBuffer {
	lines: Vec<String>,
	indent_level: usize,
	indent_str: &'static str,
}

impl CodeBuffer {
	pub fn new() -> Self {
		Self {
			lines: Vec::new(),
			indent_level: 0,
			indent_str: "\t",
		}
	}

	pub fn line(&mut self, text: impl Into<String>) {
		let text = text.into();
		if text.is_empty() {
			self.lines.push(String::new());
		} else {
			self.lines
				.push(format!("{}{}", self.indent_str.repeat(self.indent_level), text));
		}
	}

	pub fn line_raw(&mut self, text: impl Into<String>) {
		self.lines.push(text.into());
	}

	pub fn indent(&mut self) {
		self.indent_level += 1;
	}

	pub fn dedent(&mut self) {
		self.indent_level = self.indent_level.saturating_sub(1);
	}

	pub fn into_string(self) -> String {
		self.lines.join("\n")
	}
}

impl Default for CodeBuffer {
	fn default() -> Self {
		Self::new()
	}
}
