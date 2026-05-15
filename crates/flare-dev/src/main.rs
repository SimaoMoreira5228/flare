use std::io::{self, BufRead, Write};

fn main() -> miette::Result<()> {
	let args: Vec<String> = std::env::args().collect();
	let mode = args.get(1).map(|s| s.as_str());

	match mode {
		Some("--watch-json") => run_watch_json(),
		Some("--watch") => run_watch_legacy(),
		_ => {
			let path = args
				.get(1)
				.ok_or_else(|| miette::miette!("Usage: flare-dev <file> [--watch | --watch-json]"))?;
			let source = std::fs::read_to_string(path).map_err(|e| miette::miette!("Failed to read {path}: {e}"))?;
			let output = compile_source(path, &source)?;
			println!("{}", serde_json::to_string(&output).unwrap());
			Ok(())
		}
	}
}

fn run_watch_json() -> miette::Result<()> {
	eprintln!("flare-dev: JSON-line watch mode started");
	let stdin = io::stdin();
	for line in stdin.lock().lines() {
		let line = line.map_err(|e| miette::miette!("stdin error: {e}"))?;
		if line == "exit" || line.is_empty() {
			break;
		}
		if let Ok(msg) = serde_json::from_str::<serde_json::Value>(&line) {
			let id = msg["id"].as_i64().unwrap_or(0);
			let path = msg["path"].as_str().unwrap_or("");
			let code = msg["code"].as_str().unwrap_or("");

			match compile_source(path, code) {
				Ok(json) => {
					let resp = serde_json::json!({ "id": id, "js_code": json.js_code, "dts_code": json.dts_code, "css_code": json.css_code });
					println!("{}", serde_json::to_string(&resp).unwrap());
					let _ = io::stdout().flush();
				}
				Err(e) => {
					let resp = serde_json::json!({ "id": id, "error": format!("{e:?}") });
					println!("{}", serde_json::to_string(&resp).unwrap());
					let _ = io::stdout().flush();
				}
			}
		}
	}
	Ok(())
}

fn run_watch_legacy() -> miette::Result<()> {
	eprintln!("flare-dev: legacy watch mode started");
	let stdin = io::stdin();
	for line in stdin.lock().lines() {
		match line {
			Ok(l) if l == "exit" => break,
			Ok(l) if l.starts_with("compile:") => {
				let rest = l.trim_start_matches("compile:");
				let (path, code) = match rest.split_once('\x00') {
					Some((p, c)) => (p, c.to_string()),
					None => {
						let p = rest;
						let c = match std::fs::read_to_string(p) {
							Ok(c) => c,
							Err(e) => {
								eprintln!("flare-dev error: failed to read {p}: {e}");
								continue;
							}
						};
						(p, c)
					}
				};

				match compile_source(path, &code) {
					Ok(json) => {
						println!("{}", serde_json::to_string(&json).unwrap_or_else(|_| "{}".to_string()));
						let _ = io::stdout().flush();
					}
					Err(e) => eprintln!("flare-dev error: {e:?}"),
				}
			}
			Ok(_) => {}
			Err(e) => eprintln!("flare-dev: read error: {e}"),
		}
	}
	Ok(())
}

fn compile_source(path: &str, source: &str) -> miette::Result<flare_compiler::codegen::CodegenOutput> {
	let source_file = if path.ends_with(".remote.ts") {
		flare_compiler::parser::SourceFile::Remote(source.to_string())
	} else if path.ends_with(".fl") {
		flare_compiler::parser::SourceFile::Fl(source.to_string())
	} else {
		flare_compiler::parser::SourceFile::Jsx(source.to_string())
	};

	flare_compiler::Compiler::new()
		.target(flare_compiler::codegen::BuildTarget::Client)
		.compile(source_file)
		.map_err(|e| miette::miette!("{e}"))
}
