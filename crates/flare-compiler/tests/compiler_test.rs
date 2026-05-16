use std::path::Path;

use flare_compiler::Compiler;
use flare_compiler::codegen::{BuildTarget, CodegenOutput};
use flare_compiler::ir::{IRNode, walk};
use flare_compiler::parser::SourceFile;
use insta::assert_json_snapshot;

fn compiler() -> Compiler {
	Compiler::new().target(BuildTarget::Client)
}

fn fixture(name: &str) -> String {
	let path = Path::new(env!("CARGO_MANIFEST_DIR"))
		.join("tests")
		.join("fixtures")
		.join(name);
	std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("Failed to read fixture {name}: {e}"))
}

fn compile_jsx(source: &str) -> CodegenOutput {
	compiler()
		.compile(SourceFile::Jsx {
			path: "test.jsx".to_string(),
			content: source.to_string(),
		})
		.unwrap()
}

fn compile_fl(source: &str) -> CodegenOutput {
	compiler()
		.compile(SourceFile::Fl {
			path: "test.fl".to_string(),
			content: source.to_string(),
		})
		.unwrap()
}

fn parse_jsx(source: &str) -> flare_compiler::ir::ComponentIR {
	flare_compiler::parser::parse(SourceFile::Jsx {
		path: "test.jsx".to_string(),
		content: source.to_string(),
	})
	.unwrap()
}

fn parse_fl(source: &str) -> flare_compiler::ir::ComponentIR {
	flare_compiler::parser::parse(SourceFile::Fl {
		path: "test.fl".to_string(),
		content: source.to_string(),
	})
	.unwrap()
}

fn node_counts(ir: &flare_compiler::ir::ComponentIR) -> serde_json::Value {
	let mut counts = serde_json::Map::new();
	let mut walk = |node: &IRNode| {
		let label = match node {
			IRNode::Element(_) => "element",
			IRNode::Text(_) => "text",
			IRNode::ReactiveText(_) => "reactive_text",
			IRNode::Component(_) => "component",
			IRNode::Slot(_) => "slot",
			IRNode::BlockIf(_) => "block_if",
			IRNode::BlockEach(_) => "block_each",
			IRNode::BlockAwait(_) => "block_await",
			IRNode::Fragment(_) => "fragment",
		};
		*counts.entry(label).or_insert(serde_json::Value::Number(0.into())) =
			serde_json::Value::Number(match counts.get(label) {
				Some(serde_json::Value::Number(n)) => serde_json::Number::from(n.as_u64().unwrap_or(0) + 1),
				_ => serde_json::Number::from(1),
			});
	};
	walk::walk_nodes(&ir.root, &mut walk);
	serde_json::Value::Object(counts)
}

fn summary(output: &CodegenOutput) -> serde_json::Value {
	serde_json::json!({
		"js_lines": output.js_code.lines().count(),
		"has_dts": output.dts_code.is_some(),
		"has_css": output.css_code.is_some(),
	})
}

#[test]
fn jsx_counter_parse() {
	let ir = parse_jsx(&fixture("counter.jsx"));
	assert_json_snapshot!("jsx_counter_parse__signals", &ir.signals);
	assert_json_snapshot!("jsx_counter_parse__derived", &ir.derived);
	assert_json_snapshot!("jsx_counter_parse__nodes", node_counts(&ir));
	assert_json_snapshot!("jsx_counter_parse__exports", &ir.exports);
}

#[test]
fn jsx_counter_compile() {
	let output = compile_jsx(&fixture("counter.jsx"));
	assert_json_snapshot!("jsx_counter_compile__summary", summary(&output));
	insta::assert_snapshot!("jsx_counter_compile__js", &output.js_code);
}

#[test]
fn jsx_todos_compile() {
	let output = compile_jsx(&fixture("todos.tsx"));
	assert_json_snapshot!("jsx_todos_compile__summary", summary(&output));
	insta::assert_snapshot!("jsx_todos_compile__js", &output.js_code);
}

#[test]
fn fl_component_parse() {
	let ir = parse_fl(&fixture("component.fl"));
	assert_json_snapshot!("fl_component_parse__signals", &ir.signals);
	assert_json_snapshot!("fl_component_parse__derived", &ir.derived);
	assert_json_snapshot!("fl_component_parse__nodes", node_counts(&ir));
	assert_json_snapshot!("fl_component_parse__styles_len", ir.styles.len());
}

#[test]
fn fl_component_compile() {
	let output = compile_fl(&fixture("component.fl"));
	assert_json_snapshot!("fl_component_compile__summary", summary(&output));
	insta::assert_snapshot!("fl_component_compile__js", &output.js_code);

	assert!(output.css_code.is_some(), ".fl with <style scoped> should emit CSS");
}

#[test]
fn fl_blocks_parse() {
	let ir = parse_fl(&fixture("blocks.fl"));
	assert_json_snapshot!("fl_blocks_parse__signals", &ir.signals);
	assert_json_snapshot!("fl_blocks_parse__nodes", node_counts(&ir));

	let flat = {
		let mut v = Vec::new();
		walk::flatten_nodes(&ir.root, &mut v);
		v
	};
	let has_block_if = flat.iter().any(|n| matches!(n, IRNode::BlockIf(_)));
	let has_block_each = flat.iter().any(|n| matches!(n, IRNode::BlockEach(_)));
	assert!(has_block_if, "blocks.fl should produce a BlockIf node");
	assert!(has_block_each, "blocks.fl should produce a BlockEach node");
}

#[test]
fn fl_blocks_compile() {
	let output = compile_fl(&fixture("blocks.fl"));
	assert_json_snapshot!("fl_blocks_compile__summary", summary(&output));
	insta::assert_snapshot!("fl_blocks_compile__js", &output.js_code);
}

#[test]
fn fl_await_parse() {
	let ir = parse_fl(&fixture("await.fl"));
	assert_json_snapshot!("fl_await_parse__nodes", node_counts(&ir));

	let flat = {
		let mut v = Vec::new();
		walk::flatten_nodes(&ir.root, &mut v);
		v
	};
	let has_await = flat.iter().any(|n| matches!(n, IRNode::BlockAwait(_)));
	assert!(has_await, "await.fl should produce a BlockAwait node");
}

#[test]
fn fl_await_compile() {
	let output = compile_fl(&fixture("await.fl"));
	assert_json_snapshot!("fl_await_compile__summary", summary(&output));
	insta::assert_snapshot!("fl_await_compile__js", &output.js_code);
}

#[test]
fn jsx_roundtrip_deterministic() {
	let a = compile_jsx(&fixture("counter.jsx"));
	let b = compile_jsx(&fixture("counter.jsx"));
	assert_eq!(a.js_code, b.js_code, "compilation must be deterministic");
}

#[test]
fn fl_roundtrip_deterministic() {
	let a = compile_fl(&fixture("component.fl"));
	let b = compile_fl(&fixture("component.fl"));
	assert_eq!(a.js_code, b.js_code, "compilation must be deterministic");
}

#[test]
fn jsx_partial_input_is_lenient() {
	let result = compiler().compile(SourceFile::Jsx {
		path: "test.jsx".to_string(),
		content: "export default function Broken() { return <div>ok </div> }".to_string(),
	});
	assert!(result.is_ok(), "valid partial component should compile");
}

#[test]
fn fl_unknown_block_type() {
	let result = compiler().compile(SourceFile::Fl {
		path: "test.fl".to_string(),
		content: "<script>let x = 1;</script>{#foobar}x{/foobar}".to_string(),
	});
	assert!(result.is_err(), "unknown block type should error");
}

#[test]
fn jsx_empty_component() {
	let output = compile_jsx("export default function Empty() { return <div></div>; }");
	insta::assert_snapshot!("jsx_empty_compile__js", &output.js_code);
}

#[test]
fn fl_empty_component() {
	let output = compile_fl("<script>let x = $signal(0);</script><span>{x()}</span>");
	insta::assert_snapshot!("fl_empty_compile__js", &output.js_code);
}
