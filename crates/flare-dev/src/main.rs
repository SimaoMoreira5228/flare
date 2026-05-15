use std::io::Write;

use flare_compiler::codegen::BuildTarget;
use tokio::io::{self, AsyncReadExt};

#[tokio::main]
async fn main() -> miette::Result<()> {
	let args: Vec<String> = std::env::args().collect();
	let mode = args.get(1).map(|s| s.as_str());

	match mode {
		Some("--watch-json") => run_watch_json().await,
		_ => {
			let path = args
				.get(1)
				.ok_or_else(|| miette::miette!("Usage: flare-dev <file> [--watch-json]"))?;
			let source = std::fs::read_to_string(path).map_err(|e| miette::miette!("Failed to read {path}: {e}"))?;
			let output = compile_source(path, &source, BuildTarget::Client)?;
			println!("{}", serde_json::to_string(&output).unwrap());
			Ok(())
		}
	}
}

#[derive(serde::Deserialize)]
struct CompileRequest {
	id: i64,
	path: String,
	code: String,
	target: Option<String>,
}

async fn run_watch_json() -> miette::Result<()> {
	let mut stdin = io::stdin();

	loop {
		let mut len_buf = [0u8; 4];
		if stdin.read_exact(&mut len_buf).await.is_err() {
			break;
		}
		let len = u32::from_be_bytes(len_buf) as usize;
		let mut data = vec![0u8; len];
		if let Err(e) = stdin.read_exact(&mut data).await {
			eprintln!("flare-dev: error reading payload: {e}");
			break;
		}

		let line = match String::from_utf8(data) {
			Ok(s) => s,
			Err(_) => continue,
		};

		if line == "exit" || line.is_empty() {
			break;
		}

		tokio::spawn(async move {
			if let Ok(msg) = serde_json::from_str::<CompileRequest>(&line) {
				let target = match msg.target.as_deref() {
					Some("server") => BuildTarget::Server,
					Some("test") => BuildTarget::Test,
					_ => BuildTarget::Client,
				};

				match compile_source(&msg.path, &msg.code, target) {
					Ok(json) => {
						let resp = serde_json::json!({
							"id": msg.id,
							"file_id": json.file_id,
							"js_code": json.js_code,
							"js_map": json.js_map,
							"dts_code": json.dts_code,
							"css_code": json.css_code
						});
						send_response(resp);
					}
					Err(e) => {
						let resp = serde_json::json!({ "id": msg.id, "error": format!("{e:?}") });
						send_response(resp);
					}
				}
			}
		});
	}
	Ok(())
}

fn send_response(resp: serde_json::Value) {
	let s = serde_json::to_string(&resp).unwrap();
	let len = s.len() as u32;
	let mut stdout = std::io::stdout();
	let _ = stdout.write_all(&len.to_be_bytes());
	let _ = stdout.write_all(s.as_bytes());
	let _ = stdout.flush();
}

fn compile_source(path: &str, source: &str, target: BuildTarget) -> miette::Result<flare_compiler::codegen::CodegenOutput> {
	let source_file = if path.ends_with(".remote.ts") {
		flare_compiler::parser::SourceFile::Remote {
			path: path.to_string(),
			content: source.to_string(),
		}
	} else if path.ends_with(".fl") {
		flare_compiler::parser::SourceFile::Fl {
			path: path.to_string(),
			content: source.to_string(),
		}
	} else if path.ends_with(".md") {
		flare_compiler::parser::SourceFile::Md {
			path: path.to_string(),
			content: source.to_string(),
		}
	} else {
		flare_compiler::parser::SourceFile::Jsx {
			path: path.to_string(),
			content: source.to_string(),
		}
	};

	flare_compiler::Compiler::new()
		.target(target)
		.compile(source_file)
		.map_err(|e| miette::miette!("{e}"))
}
