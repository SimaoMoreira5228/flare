pub(crate) fn is_ident_char(c: char) -> bool {
	c.is_alphanumeric() || c == '_' || c == '$'
}

pub(crate) fn is_signal_referenced(expr: &str, name: &str) -> bool {
	if name.is_empty() || expr.is_empty() {
		return false;
	}
	let name_len = name.len();
	let expr_len = expr.len();
	let mut search = 0;
	while let Some(pos) = expr[search..].find(name) {
		let abs = search + pos;
		let after = abs + name_len;
		let before_ok = abs == 0 || expr[..abs].chars().next_back().is_none_or(|c| !is_ident_char(c));
		let after_ok = after >= expr_len || expr[after..].chars().next().is_none_or(|c| !is_ident_char(c));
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
