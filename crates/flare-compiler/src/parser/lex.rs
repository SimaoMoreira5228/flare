pub fn peek(chars: &[char], pos: usize) -> Option<char> {
	chars.get(pos).copied()
}

pub fn peek_nth(chars: &[char], pos: usize, n: usize) -> Option<char> {
	chars.get(pos + n).copied()
}

pub fn advance(chars: &[char], pos: &mut usize) -> Option<char> {
	let c = chars.get(*pos).copied();
	*pos += 1;
	c
}

pub fn expect_advance(chars: &[char], pos: &mut usize) -> miette::Result<char> {
	match chars.get(*pos).copied() {
		Some(c) => {
			*pos += 1;
			Ok(c)
		}
		None => Err(miette::miette!("Unexpected end of input at position {}", *pos)),
	}
}

pub fn skip_ws(chars: &[char], pos: &mut usize) {
	while let Some(c) = peek(chars, *pos) {
		if c == ' ' || c == '\t' || c == '\n' || c == '\r' {
			*pos += 1;
		} else {
			break;
		}
	}
}

pub fn starts_with_word(chars: &[char], pos: usize, s: &str) -> bool {
	if !starts_with(chars, pos, s) {
		return false;
	}
	let next = pos + s.len();
	if next < chars.len() {
		let after = chars[next];
		if after.is_alphanumeric() || after == '_' || after == '$' {
			return false;
		}
	}
	true
}

pub fn starts_with(chars: &[char], pos: usize, s: &str) -> bool {
	let sc: Vec<char> = s.chars().collect();
	if pos + sc.len() > chars.len() {
		return false;
	}
	for (i, c) in sc.iter().enumerate() {
		if chars[pos + i] != *c {
			return false;
		}
	}
	true
}

pub fn expect_char(chars: &[char], pos: &mut usize, expected: char) -> miette::Result<()> {
	skip_ws(chars, pos);
	match advance(chars, pos) {
		Some(c) if c == expected => Ok(()),
		Some(c) => miette::bail!("Expected '{expected}', found '{c}'"),
		None => miette::bail!("Expected '{expected}', got EOF"),
	}
}

pub fn read_ident(chars: &[char], pos: &mut usize) -> String {
	skip_ws(chars, pos);
	let mut s = String::new();
	while let Some(c) = peek(chars, *pos) {
		if c.is_alphanumeric() || c == '_' || c == '$' {
			s.push(c);
			*pos += 1;
		} else {
			break;
		}
	}
	s
}

pub fn is_likely_dynamic(val: &str) -> bool {
	if val.contains("$signal") || val.contains("$derived") || val.contains("$effect") {
		return true;
	}

	val.as_bytes()
		.windows(2)
		.any(|w| w[0].is_ascii_alphanumeric() && w[1] == b'(')
}
