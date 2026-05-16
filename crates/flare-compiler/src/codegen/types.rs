use crate::ir::*;

pub fn generate_types(component: &ComponentIR) -> Option<String> {
	let has_state = !component.signals.is_empty() || !component.derived.is_empty();
	if !has_state {
		return None;
	}

	let mut dts = String::new();
	dts.push_str(&format!("// Flare types: {}\n", component.id));

	dts.push_str("export interface ComponentProps {\n");
	for sig in &component.signals {
		let t = infer_type(sig.initial_value.as_deref());
		dts.push_str(&format!("\t{}: {};\n", sig.name, t));
	}
	for d in &component.derived {
		let t = infer_type(Some(&d.body));
		dts.push_str(&format!("\treadonly {}: () => {};\n", d.name, t));
	}
	dts.push_str("}\n\n");
	dts.push_str("export default function(props: ComponentProps): any;\n");

	Some(dts)
}

fn infer_type(initial_value: Option<&str>) -> &'static str {
	match initial_value {
		None | Some("") | Some("undefined") => "any",
		Some(v) => infer_type_from_literal(v.trim()),
	}
}

fn infer_type_from_literal(lit: &str) -> &'static str {
	if lit == "true" || lit == "false" {
		return "boolean";
	}
	if lit.parse::<i64>().is_ok() || lit.parse::<f64>().is_ok() {
		return "number";
	}
	if (lit.starts_with('"') && lit.ends_with('"'))
		|| (lit.starts_with('\'') && lit.ends_with('\''))
		|| (lit.starts_with('`') && lit.ends_with('`'))
	{
		return "string";
	}
	if lit.starts_with('[') {
		return "any[]";
	}
	if lit.starts_with('{') {
		return "Record<string, any>";
	}
	if lit.starts_with("()") || lit.starts_with("(") {
		return "any";
	}
	if lit.starts_with("try") {
		return "void";
	}
	if let Some(q) = lit.find(" ? ")
		&& let Some(c) = lit.rfind(" : ")
	{
		let if_true = lit[q + 3..c].trim();
		let if_false = lit[c + 3..].trim();
		let t_true = infer_type_from_literal(if_true);
		let t_false = infer_type_from_literal(if_false);
		if t_true == t_false {
			return t_true;
		}
	}
	if let Some(c) = lit.find(" ?? ") {
		let rhs = lit[c + 4..].trim();
		let t_rhs = infer_type_from_literal(rhs);
		if t_rhs != "any" {
			return t_rhs;
		}
	}
	"any"
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn infer_boolean() {
		assert_eq!(infer_type(Some("true")), "boolean");
		assert_eq!(infer_type(Some("false")), "boolean");
	}

	#[test]
	fn infer_number() {
		assert_eq!(infer_type(Some("0")), "number");
		assert_eq!(infer_type(Some("42")), "number");
		assert_eq!(infer_type(Some("-1")), "number");
		assert_eq!(infer_type(Some("3.14")), "number");
	}

	#[test]
	fn infer_string() {
		assert_eq!(infer_type(Some(r#""hello""#)), "string");
		assert_eq!(infer_type(Some("'world'")), "string");
	}

	#[test]
	fn infer_array() {
		assert_eq!(infer_type(Some("[]")), "any[]");
		assert_eq!(infer_type(Some("[1, 2, 3]")), "any[]");
	}

	#[test]
	fn infer_object() {
		assert_eq!(infer_type(Some("{}")), "Record<string, any>");
	}

	#[test]
	fn infer_none() {
		assert_eq!(infer_type(None), "any");
		assert_eq!(infer_type(Some("")), "any");
		assert_eq!(infer_type(Some("undefined")), "any");
	}
}
