// SAFETY: JSX/fl identifiers are ASCII — `$`, `_`, alphanumeric
pub fn is_ident_char(c: u8) -> bool {
	c.is_ascii_alphanumeric() || c == b'_' || c == b'$'
}

pub fn is_signal_referenced(expr: &str, name: &str) -> bool {
	if name.is_empty() || expr.is_empty() {
		return false;
	}
	let expr_bytes = expr.as_bytes();
	let mut search = 0;
	while let Some(pos) = expr[search..].find(name) {
		let abs = search + pos;
		let after = abs + name.len();
		let before_ok = abs == 0 || !is_ident_char(expr_bytes[abs - 1]);
		let after_ok = after >= expr_bytes.len() || !is_ident_char(expr_bytes[after]);
		if before_ok && after_ok {
			return true;
		}
		search = abs + 1;
		if search >= expr.len() {
			break;
		}
	}
	false
}
