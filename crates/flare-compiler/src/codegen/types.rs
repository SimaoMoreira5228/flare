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
		// SAFETY: derived signals are read-only — emit as getter type
		dts.push_str(&format!("\treadonly {}: {};\n", d.name, infer_type(Some(&d.body))));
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

// SAFETY: simple literal inference — no type narrowing across branches
fn infer_type_from_literal(lit: &str) -> &'static str {
	if lit == "true" || lit == "false" {
		return "boolean";
	}

	if let Ok(_) = lit.parse::<i64>() {
		return "number";
	}
	if let Ok(_) = lit.parse::<f64>() {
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
