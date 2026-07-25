#![deny(warnings)]

use std::io::Write;

use flare_compiler::codegen::BuildTarget;
use tokio::io::{self, AsyncReadExt};

#[tokio::main]
async fn main() -> miette::Result<()> {
	let args: Vec<String> = std::env::args().collect();
	let mode = args.get(1).map(|s| s.as_str());

	match mode {
		Some("create") => {
			let name = args
				.get(2)
				.ok_or_else(|| miette::miette!("Usage: flare create <project-name> [--template <template>]"))?;
			let mut template = "skeleton";
			for i in 2..args.len() {
				if args[i] == "--template" && i + 1 < args.len() {
					template = &args[i + 1];
				}
			}
			run_create(name, template).await
		}
		Some("build") => run_build().await,
		Some("--watch-json") => run_watch_json().await,
		Some(path) if !path.starts_with('-') => {
			let source = std::fs::read_to_string(path).map_err(|e| miette::miette!("Failed to read {path}: {e}"))?;
			let output = compile_source(path, &source, BuildTarget::Client, &[])?;
			let json = serde_json::to_string(&output).map_err(|e| miette::miette!("Serialization failed: {e}"))?;
			println!("{}", json);
			Ok(())
		}
		_ => {
			println!("Flare Framework CLI");
			println!("Usage:");
			println!("  flare create <name>    Create a new project");
			println!("  flare build            Build the project for production");
			println!("  flare <file>           Compile a single file");
			println!("  flare --watch-json     Start compiler in JSON IPC mode");
			Ok(())
		}
	}
}

async fn run_build() -> miette::Result<()> {
	println!("🔨 Building Flare project...");

	let status = std::process::Command::new("pnpm")
		.arg("build")
		.status()
		.map_err(|e| miette::miette!("Failed to run pnpm build: {e}"))?;

	if !status.success() {
		return Err(miette::miette!("pnpm build failed"));
	}

	println!("✅ Build complete!");
	Ok(())
}

async fn run_create(name: &str, template: &str) -> miette::Result<()> {
	println!("🚀 Creating new Flare project: {} (template: {})...", name, template);
	let root = std::path::Path::new(name);
	if root.exists() {
		return Err(miette::miette!("Directory already exists: {name}"));
	}

	match template {
		"skeleton" => {
			std::fs::create_dir_all(root.join("src/routes")).map_err(|e| miette::miette!("{e}"))?;
			std::fs::create_dir_all(root.join("public")).map_err(|e| miette::miette!("{e}"))?;

			write_file(
				root.join("package.json"),
				include_str!("../templates/skeleton/package.json").replace("{{name}}", name),
			)?;
			write_file(
				root.join("vite.config.js"),
				include_str!("../templates/skeleton/vite.config.js"),
			)?;
			write_file(
				root.join("src/routes/page.flare"),
				include_str!("../templates/skeleton/src/routes/page.flare"),
			)?;
		}
		"blog" => {
			std::fs::create_dir_all(root.join("src/routes/blog/hello-world")).map_err(|e| miette::miette!("{e}"))?;
			std::fs::create_dir_all(root.join("public")).map_err(|e| miette::miette!("{e}"))?;

			write_file(
				root.join("package.json"),
				include_str!("../templates/skeleton/package.json").replace("{{name}}", name),
			)?;
			write_file(
				root.join("vite.config.js"),
				include_str!("../templates/skeleton/vite.config.js"),
			)?;
			write_file(
				root.join("src/routes/layout.flare"),
				include_str!("../templates/blog/src/routes/layout.flare"),
			)?;
			write_file(
				root.join("src/routes/blog/page.md"),
				include_str!("../templates/blog/src/routes/blog/page.md"),
			)?;
			write_file(
				root.join("src/routes/blog/hello-world/page.md"),
				include_str!("../templates/blog/src/routes/blog/hello-world/page.md"),
			)?;
		}
		_ => return Err(miette::miette!("Unknown template: {template}")),
	}

	println!("Project created! Next steps:");
	println!("  cd {}", name);
	println!("  pnpm install");
	println!("  pnpm dev");

	Ok(())
}

#[derive(serde::Deserialize)]
struct CompileRequest {
	id: i64,
	path: String,
	code: Option<String>,
	code_file: Option<String>,
	target: Option<String>,
	route_params: Option<Vec<String>>,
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
					_ => BuildTarget::Client,
				};

				let source = match (&msg.code, &msg.code_file) {
					(Some(code), _) => code.clone(),
					(_, Some(file)) => match std::fs::read_to_string(file) {
						Ok(s) => s,
						Err(e) => {
							let resp =
								serde_json::json!({ "id": msg.id, "error": format!("Cannot read code file {file}: {e}") });
							send_response(resp);
							return;
						}
					},
					(None, None) => {
						let resp = serde_json::json!({ "id": msg.id, "error": "No code or code_file provided".to_string() });
						send_response(resp);
						return;
					}
				};

				let route_params = msg.route_params.unwrap_or_default();
				match compile_source(&msg.path, &source, target, &route_params) {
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
	let s = match serde_json::to_string(&resp) {
		Ok(s) => s,
		Err(e) => {
			eprintln!("flare-dev: response serialization failed: {e}");
			return;
		}
	};
	let len = s.len() as u32;
	let mut stdout = std::io::stdout();
	let _ = stdout.write_all(&len.to_be_bytes());
	let _ = stdout.write_all(s.as_bytes());
	let _ = stdout.flush();
}

fn write_file(path: impl AsRef<std::path::Path>, content: impl AsRef<[u8]>) -> miette::Result<()> {
	let path = path.as_ref();
	if let Some(parent) = path.parent() {
		std::fs::create_dir_all(parent).map_err(|e| miette::miette!("Failed to create directory {parent:?}: {e}"))?;
	}
	std::fs::write(path, content).map_err(|e| miette::miette!("Failed to write {path:?}: {e}"))?;
	Ok(())
}

fn compile_source(
	path: &str,
	source: &str,
	target: BuildTarget,
	route_params: &[String],
) -> miette::Result<flare_compiler::codegen::CodegenOutput> {
	let source_file = if path.ends_with(".remote.ts") {
		flare_compiler::parser::SourceFile::Remote {
			path: path.to_string(),
			content: source.to_string(),
		}
	} else if path.ends_with(".flare") {
		flare_compiler::parser::SourceFile::Flare {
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
		.route_params(route_params.to_vec())
		.compile(source_file)
		.map_err(|e| miette::miette!("{e}"))
}
