use std::collections::HashMap;

use crate::ir::ComponentIR;

pub fn generate_types(component: &ComponentIR, template_props: &[String], route_params: &[String]) -> Option<String> {
	if template_props.is_empty() && component.derived.is_empty() && route_params.is_empty() && component.signals.is_empty() {
		return None;
	}

	let mut sig_types = HashMap::new();
	for sig in &component.signals {
		let t = sig.initial_value.as_deref().map(infer_literal_type).unwrap_or("any");
		sig_types.insert(sig.name.clone(), t.to_string());
	}

	let mut dts = String::new();
	dts.push_str("// Flare types\n");

	if !template_props.is_empty() {
		dts.push_str("export interface ComponentProps {\n");
		for p in template_props {
			let inferred = sig_types.get(p).cloned().unwrap_or_else(|| "any".to_string());
			dts.push_str(&format!("\t{}?: {};\n", p, inferred));
		}
		dts.push_str("}\n\n");
	}

	if !route_params.is_empty() {
		dts.push_str("export interface RouteParams {\n");
		for p in route_params {
			if let Some(idx) = p.find(':') {
				let name = &p[..idx];
				let typ = &p[idx + 1..];
				if !name.is_empty() && !typ.is_empty() {
					dts.push_str(&format!("\t{}: {};\n", name, typ));
				} else {
					dts.push_str(&format!("\t{}: string;\n", p));
				}
			} else {
				dts.push_str(&format!("\t{}: string;\n", p));
			}
		}
		dts.push_str("}\n\n");
	}

	if !component.signals.is_empty() {
		dts.push_str("export interface ComponentState {\n");
		for sig in &component.signals {
			let t = sig_types.get(&sig.name).cloned().unwrap_or_else(|| "any".to_string());
			dts.push_str(&format!("\t{}: {};\n", sig.name, t));
		}
		dts.push_str("}\n\n");
	}

	if !component.derived.is_empty() {
		dts.push_str("export interface ComputedProps {\n");
		for d in &component.derived {
			let t = infer_type_from_expr(&d.body, &sig_types);
			dts.push_str(&format!("\treadonly {}: {};\n", d.name, t));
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
	dts.push_str(&format!(
		"export default function(props: {}): import(\"@flare/runtime\").JSX.Element[];\n",
		final_type
	));

	dts.push_str("\nexport {};\n");

	Some(dts)
}

fn infer_literal_type(expr: &str) -> &'static str {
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
	if e.parse::<i64>().is_ok() || e.parse::<f64>().is_ok() {
		return "number";
	}
	if let Some(s) = e.strip_prefix('-')
		&& s.parse::<i64>().is_ok()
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
		if e.len() > 2 && e.ends_with(']') {
			let inner = e[1..e.len() - 1].trim();
			if inner.starts_with('\'') || inner.starts_with('"') {
				return "string[]";
			}
			if !inner.is_empty() {
				let first = inner.split(',').next().unwrap_or("").trim();
				if first.parse::<i64>().is_ok() || first.parse::<f64>().is_ok() {
					return "number[]";
				}
				if first == "true" || first == "false" {
					return "boolean[]";
				}
			}
		}
		return "any[]";
	}
	if e.starts_with('{') && !e.starts_with("{}") {
		return "Record<string, any>";
	}
	"any"
}

fn infer_type_from_expr(expr: &str, known_types: &HashMap<String, String>) -> String {
	let e = expr.trim();
	if e.is_empty() || e == "undefined" {
		return "any".to_string();
	}
	if e == "null" {
		return "null".to_string();
	}
	if e == "true" || e == "false" {
		return "boolean".to_string();
	}
	if e.parse::<i64>().is_ok() || e.parse::<f64>().is_ok() {
		return "number".to_string();
	}
	if let Some(s) = e.strip_prefix('-')
		&& s.parse::<i64>().is_ok()
	{
		return "number".to_string();
	}
	if (e.starts_with('"') && e.ends_with('"'))
		|| (e.starts_with('\'') && e.ends_with('\''))
		|| (e.starts_with('`') && e.ends_with('`'))
	{
		return "string".to_string();
	}
	if e.starts_with('[') {
		if e.len() > 2 && e.ends_with(']') {
			let inner = e[1..e.len() - 1].trim();
			if !inner.is_empty() {
				let parts = split_comma(inner);
				let types: Vec<String> = parts.iter().map(|p| infer_type_from_expr(p.trim(), known_types)).collect();
				let first = &types[0];
				if types.iter().all(|t| t == first) && *first != "any" {
					return format!("{}[]", first);
				}
			}
		}
		return "any[]".to_string();
	}
	if e.starts_with('{') && e.ends_with('}') && !e.starts_with("{}") {
		let inner = e[1..e.len() - 1].trim();
		let parts = split_comma(inner);
		let mut fields = Vec::new();
		for part in parts {
			let colon = part.find(':');
			if let Some(idx) = colon {
				let k = part[..idx].trim();
				let v = part[idx + 1..].trim();
				if !k.is_empty()
					&& !v.is_empty()
					&& k.chars()
						.all(|c| c.is_alphanumeric() || c == '_' || c == '$' || c == '"' || c == '\'')
				{
					let key = k.trim_matches('"').trim_matches('\'');
					let vt = infer_type_from_expr(v, known_types);
					fields.push(format!("\t{}: {};", key, vt));
				}
			}
		}
		if !fields.is_empty() {
			return format!("{{\n{}\n}}", fields.join("\n"));
		}
		return "Record<string, any>".to_string();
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
			}
			.to_string();
		}
	}

	if e.starts_with('!') || e.starts_with("!!") {
		return "boolean".to_string();
	}
	if e.ends_with(".length") || e.ends_with(".size") {
		return "number".to_string();
	}
	if e.ends_with(".toString()") {
		return "string".to_string();
	}

	if known_types.contains_key(e) {
		return known_types[e].clone();
	}

	if e.contains(" ?? ")
		&& let Some(idx) = e.find(" ?? ")
	{
		let right = e[idx + 4..].trim();
		return infer_type_from_expr(right, known_types) + " | null";
	}

	if e.contains("?.(") || e.starts_with('(') {
		return "any".to_string();
	}

	if let Some(q) = e.find(" ? ")
		&& let Some(c) = e.rfind(" : ")
	{
		let if_true = e[q + 3..c].trim();
		let if_false = e[c + 3..].trim();
		let t_true = infer_type_from_expr(if_true, known_types);
		let t_false = infer_type_from_expr(if_false, known_types);
		if t_true == t_false {
			return t_true;
		}
	}

	if let Some(open) = e.find('(') {
		let name = e[..open].trim();
		if name.ends_with(".includes")
			|| name.ends_with(".has")
			|| name.ends_with(".some")
			|| name.ends_with(".every")
			|| name.ends_with(".isArray")
		{
			return "boolean".to_string();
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
			|| name.ends_with(".charAt")
			|| name.ends_with(".padStart")
			|| name.ends_with(".padEnd")
		{
			return "string".to_string();
		}
		if name == "String" || name.starts_with("String(") {
			return "string".to_string();
		}
		if name == "Number" || name.starts_with("Number(") || name == "parseInt" || name == "parseFloat" {
			return "number".to_string();
		}
		if name == "Boolean" || name.starts_with("Boolean(") {
			return "boolean".to_string();
		}
		if name == "typeof" {
			return "string".to_string();
		}
	}

	let arith_ops = [
		" + ", " - ", " * ", " / ", " % ", " ** ", " | ", " & ", " ^ ", " << ", " >> ", " >>> ",
	];
	for op in &arith_ops {
		if e.contains(op) {
			return "number".to_string();
		}
	}

	let cmp_ops = [" === ", " !== ", " == ", " != ", " >= ", " <= ", " > ", " < "];
	for op in &cmp_ops {
		if e.contains(op) {
			return "boolean".to_string();
		}
	}

	if e.starts_with("typeof ") {
		return "string".to_string();
	}
	if e.starts_with("instanceof ") {
		return "boolean".to_string();
	}

	"any".to_string()
}

fn split_comma(s: &str) -> Vec<&str> {
	let mut parts = Vec::new();
	let mut start = 0usize;
	let mut depth = 0i32;
	let chars: Vec<char> = s.chars().collect();
	for i in 0..chars.len() {
		match chars[i] {
			'{' | '(' | '[' => depth += 1,
			'}' | ')' | ']' => depth -= 1,
			',' if depth == 0 => {
				parts.push(&s[start..i]);
				start = i + 1;
			}
			_ => {}
		}
	}
	if start < s.len() {
		parts.push(&s[start..]);
	}
	parts
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn infer_boolean() {
		assert_eq!(infer_literal_type("true"), "boolean");
		assert_eq!(infer_literal_type("false"), "boolean");
	}

	#[test]
	fn infer_number() {
		assert_eq!(infer_literal_type("0"), "number");
		assert_eq!(infer_literal_type("42"), "number");
		assert_eq!(infer_literal_type("-1"), "number");
		assert_eq!(infer_literal_type("3.14"), "number");
	}

	#[test]
	fn infer_string() {
		assert_eq!(infer_literal_type(r#""hello""#), "string");
		assert_eq!(infer_literal_type("'world'"), "string");
	}

	#[test]
	fn infer_signal_type() {
		let mut known = HashMap::new();
		known.insert("count".into(), "number".into());
		known.insert("name".into(), "string".into());
		assert_eq!(infer_type_from_expr("count", &known), "number");
		assert_eq!(infer_type_from_expr("name", &known), "string");
		assert_eq!(infer_type_from_expr("count + 1", &known), "number");
	}

	#[test]
	fn infer_nullish_coalescing() {
		let known = HashMap::new();
		assert_eq!(infer_type_from_expr("name ?? 'default'", &known), "string | null");
	}

	#[test]
	fn generate_types_with_signals() {
		let mut component = ComponentIR::default();
		component.signals.push(crate::ir::SignalDecl {
			id: 0,
			name: "count".into(),
			initial_value: Some("0".into()),
		});
		component.signals.push(crate::ir::SignalDecl {
			id: 1,
			name: "name".into(),
			initial_value: Some("'hello'".into()),
		});
		let result = generate_types(&component, &[], &[]);
		assert!(result.is_some());
		let dts = result.unwrap();
		assert!(dts.contains("ComponentState"));
		assert!(dts.contains("count: number"));
		assert!(dts.contains("name: string"));
	}
}
