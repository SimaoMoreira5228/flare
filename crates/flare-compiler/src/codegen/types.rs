use crate::ir::ComponentIR;

pub fn generate_types(component: &ComponentIR, template_props: &[String], route_params: &[String]) -> Option<String> {
	if template_props.is_empty() && component.derived.is_empty() && route_params.is_empty() {
		return None;
	}

	let mut dts = String::new();
	dts.push_str("// Flare types\n");

	if !template_props.is_empty() {
		dts.push_str("export interface ComponentProps {\n");
		for p in template_props {
			dts.push_str(&format!("\t{}?: any;\n", p));
		}
		dts.push_str("}\n\n");
	}

	if !route_params.is_empty() {
		dts.push_str("export interface RouteParams {\n");
		for p in route_params {
			dts.push_str(&format!("\t{}: string;\n", p));
		}
		dts.push_str("}\n\n");
	}

	if !component.derived.is_empty() {
		dts.push_str("export interface ComputedProps {\n");
		for d in &component.derived {
			let t = infer_type_from_expr(&d.body);
			dts.push_str(&format!("\treadonly {}: () => {};\n", d.name, t));
		}
		dts.push_str("}\n\n");
	}

	let mut final_type = if !template_props.is_empty() {
		"ComponentProps".to_string()
	} else {
		"Record<string, any>".to_string()
	};
	if !route_params.is_empty() {
		final_type = format!("{} & RouteParams", final_type);
	}
	dts.push_str(&format!("export default function(props: {}): any;\n", final_type));

	Some(dts)
}

fn infer_type_from_expr(expr: &str) -> &'static str {
	let e = expr.trim();
	if e.is_empty() || e == "undefined" {
		return "any";
	}
	if e == "null" {
		return "null";
	}
	if e == "true" || e == "false" {
		return "boolean";
	}
	if e.parse::<i64>().is_ok() {
		return "number";
	}
	if e.parse::<f64>().is_ok() {
		return "number";
	}
	if let Some(s) = e.strip_prefix('-')
		&& let Ok(_) = s.parse::<i64>()
	{
		return "number";
	}
	if (e.starts_with('"') && e.ends_with('"'))
		|| (e.starts_with('\'') && e.ends_with('\''))
		|| (e.starts_with('`') && e.ends_with('`'))
	{
		return "string";
	}
	if e.starts_with('[') {
		return "any[]";
	}
	if e.starts_with('{') && !e.starts_with("{}") {
		return "Record<string, any>";
	}

	if let Some(stripped) = e.strip_prefix("new ") {
		let rest = stripped.trim_start();
		if let Some(end) = rest.find(['(', ' ', '\t', '\n']) {
			let name = &rest[..end];
			return match name {
				"String" => "string",
				"Number" => "number",
				"Boolean" => "boolean",
				"Date" => "Date",
				"RegExp" => "RegExp",
				"Map" => "Map<any, any>",
				"Set" => "Set<any>",
				"Array" => "any[]",
				"Error" | "TypeError" | "RangeError" | "SyntaxError" => "Error",
				_ => "any",
			};
		}
	}

	if e.starts_with('!') || e.starts_with("!!") {
		return "boolean";
	}

	if let Some(q) = e.find(" ? ")
		&& let Some(c) = e.rfind(" : ")
	{
		let if_true = e[q + 3..c].trim();
		let if_false = e[c + 3..].trim();
		let t_true = infer_type_from_expr(if_true);
		let t_false = infer_type_from_expr(if_false);
		if t_true == t_false {
			return t_true;
		}
	}

	if e.contains(" ?? ") {
		return "any";
	}

	if e.ends_with(".length") || e.ends_with(".size") {
		return "number";
	}
	if e.ends_with(".toString()") {
		return "string";
	}
	if e.ends_with(".join()") || e.ends_with(".join(") {
		return "string";
	}

	if let Some(open) = e.find('(') {
		let name = e[..open].trim();
		if name.ends_with(".includes")
			|| name.ends_with(".has")
			|| name.ends_with(".some")
			|| name.ends_with(".every")
			|| name.ends_with(".isArray")
		{
			return "boolean";
		}
		if name.ends_with(".split")
			|| name.ends_with(".replace")
			|| name.ends_with(".replaceAll")
			|| name.ends_with(".trim")
			|| name.ends_with(".toUpperCase")
			|| name.ends_with(".toLowerCase")
			|| name.ends_with(".concat")
			|| name.ends_with(".slice")
			|| name.ends_with(".substring")
			|| name.ends_with(".substr")
			|| name.ends_with(".charAt")
			|| name.ends_with(".padStart")
			|| name.ends_with(".padEnd")
		{
			return "string";
		}
		if name == "String" || name.starts_with("String(") {
			return "string";
		}
		if name == "Number" || name.starts_with("Number(") || name == "parseInt" || name == "parseFloat" {
			return "number";
		}
		if name == "Boolean" || name.starts_with("Boolean(") {
			return "boolean";
		}
		if name == "typeof" {
			return "string";
		}
	}

	let arith_ops = [
		" + ", " - ", " * ", " / ", " % ", " ** ", " | ", " & ", " ^ ", " << ", " >> ", " >>> ",
	];
	for op in &arith_ops {
		if e.contains(op) {
			return "number";
		}
	}

	let cmp_ops = [" === ", " !== ", " == ", " != ", " >= ", " <= ", " > ", " < "];
	for op in &cmp_ops {
		if e.contains(op) {
			return "boolean";
		}
	}

	if e.starts_with("typeof ") || e.starts_with("instanceof ") {
		return "boolean";
	}

	"any"
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn infer_boolean() {
		assert_eq!(infer_type_from_expr("true"), "boolean");
		assert_eq!(infer_type_from_expr("false"), "boolean");
		assert_eq!(infer_type_from_expr("!active"), "boolean");
		assert_eq!(infer_type_from_expr("!!active"), "boolean");
	}

	#[test]
	fn infer_number() {
		assert_eq!(infer_type_from_expr("0"), "number");
		assert_eq!(infer_type_from_expr("42"), "number");
		assert_eq!(infer_type_from_expr("-1"), "number");
		assert_eq!(infer_type_from_expr("3.14"), "number");
		assert_eq!(infer_type_from_expr("count + 1"), "number");
		assert_eq!(infer_type_from_expr("count * 2"), "number");
		assert_eq!(infer_type_from_expr("a - b"), "number");
		assert_eq!(infer_type_from_expr("a / b"), "number");
		assert_eq!(infer_type_from_expr("items.length"), "number");
	}

	#[test]
	fn infer_string() {
		assert_eq!(infer_type_from_expr(r#""hello""#), "string");
		assert_eq!(infer_type_from_expr("'world'"), "string");
		assert_eq!(infer_type_from_expr("value.toString()"), "string");
		assert_eq!(infer_type_from_expr("String(value)"), "string");
	}

	#[test]
	fn infer_comparison() {
		assert_eq!(infer_type_from_expr("a === b"), "boolean");
		assert_eq!(infer_type_from_expr("a > b"), "boolean");
		assert_eq!(infer_type_from_expr("a >= b"), "boolean");
		assert_eq!(infer_type_from_expr("a !== b"), "boolean");
	}

	#[test]
	fn infer_array() {
		assert_eq!(infer_type_from_expr("[]"), "any[]");
		assert_eq!(infer_type_from_expr("[1, 2, 3]"), "any[]");
	}

	#[test]
	fn infer_object() {
		assert_eq!(infer_type_from_expr("{ a: 1 }"), "Record<string, any>");
	}

	#[test]
	fn infer_null() {
		assert_eq!(infer_type_from_expr("null"), "null");
	}

	#[test]
	fn infer_none() {
		assert_eq!(infer_type_from_expr(""), "any");
		assert_eq!(infer_type_from_expr("undefined"), "any");
	}

	#[test]
	fn infer_new() {
		assert_eq!(infer_type_from_expr("new Date()"), "Date");
		assert_eq!(infer_type_from_expr("new Map()"), "Map<any, any>");
		assert_eq!(infer_type_from_expr("new Set()"), "Set<any>");
		assert_eq!(infer_type_from_expr("new Error('x')"), "Error");
	}

	#[test]
	fn infer_ternary() {
		assert_eq!(infer_type_from_expr("ok ? 1 : 2"), "number");
		assert_eq!(infer_type_from_expr("ok ? 'a' : 'b'"), "string");
		assert_eq!(infer_type_from_expr("ok ? 1 : 'b'"), "any");
	}
}
