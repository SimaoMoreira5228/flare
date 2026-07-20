use miette::{Diagnostic, NamedSource, SourceSpan};
use thiserror::Error;

type Source = NamedSource<String>;

pub fn byte_offset(source: &str, char_pos: usize) -> usize {
	source.char_indices().nth(char_pos).map(|(i, _)| i).unwrap_or(source.len())
}

pub fn source_span(source: &str, start_char: usize, end_char: usize) -> SourceSpan {
	let start = byte_offset(source, start_char);
	let end = byte_offset(source, end_char);
	SourceSpan::new(start.into(), end - start)
}

#[derive(Debug, Error, Diagnostic)]
pub enum FlareError {
	#[error("Expected '{expected}', found '{found}'")]
	#[diagnostic(help("Check your syntax"))]
	ExpectedChar {
		expected: char,
		found: char,
		#[source_code]
		src: Source,
		#[label("this character was unexpected")]
		span: SourceSpan,
	},

	#[error("Expected '{expected}', got end of file")]
	#[diagnostic(help("You may have forgotten to close a construct"))]
	ExpectedEof {
		expected: char,
		#[source_code]
		src: Source,
		#[label("unexpected end of file here")]
		span: SourceSpan,
	},

	#[error("{message}")]
	#[diagnostic()]
	UnexpectedToken {
		message: String,
		#[source_code]
		src: Source,
		#[label("here")]
		span: SourceSpan,
	},

	#[error("{message}")]
	#[diagnostic(help("{help}"))]
	UnexpectedTokenWithHelp {
		message: String,
		help: String,
		#[source_code]
		src: Source,
		#[label("here")]
		span: SourceSpan,
	},
}

pub fn expected_char(source: &str, pos: usize, expected: char, found: char) -> FlareError {
	FlareError::ExpectedChar {
		expected,
		found,
		src: NamedSource::new("", source.to_string()),
		span: source_span(source, pos, pos + 1),
	}
}

pub fn expected_eof(source: &str, pos: usize, expected: char) -> FlareError {
	FlareError::ExpectedEof {
		expected,
		src: NamedSource::new("", source.to_string()),
		span: source_span(source, pos, pos),
	}
}

pub fn unexpected(source: &str, pos: usize, message: &str) -> FlareError {
	FlareError::UnexpectedToken {
		message: message.to_string(),
		src: NamedSource::new("", source.to_string()),
		span: source_span(source, pos, (pos + 1).min(source.len())),
	}
}

pub fn unexpected_with_help(source: &str, pos: usize, message: &str, help: &str) -> FlareError {
	FlareError::UnexpectedTokenWithHelp {
		message: message.to_string(),
		help: help.to_string(),
		src: NamedSource::new("", source.to_string()),
		span: source_span(source, pos, (pos + 1).min(source.len())),
	}
}
