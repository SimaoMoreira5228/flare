use std::io::{self, BufRead, Write};

fn main() -> miette::Result<()> {
	let args: Vec<String> = std::env::args().collect();
	let is_watch = args.get(1).map(|s| s.as_str()) == Some("--watch");

	if is_watch {
		eprintln!("flare-dev: watch mode started");
		let stdin = io::stdin();
		for line in stdin.lock().lines() {
			match line {
				Ok(l) if l == "exit" => break,
				Ok(l) if l.starts_with("compile:") => {
					let path = l.trim_start_matches("compile:");
					match compile_file(path) {
						Ok(json) => {
							println!("{json}");
							let _ = io::stdout().flush();
						}
						Err(e) => eprintln!("flare-dev error: {e:?}"),
					}
				}
				Ok(_) => {}
				Err(e) => eprintln!("flare-dev: read error: {e}"),
			}
		}
	} else {
		let path = args
			.get(1)
			.ok_or_else(|| miette::miette!("Usage: flare-dev <file> [--watch]"))?;
		let json = compile_file(path).map_err(|e| miette::miette!("{e}"))?;
		println!("{json}");
	}

	Ok(())
}

fn compile_file(path: &str) -> Result<String, miette::Report> {
	let source = std::fs::read_to_string(path).map_err(|e| miette::miette!("Failed to read {path}: {e}"))?;

	let source_file = if path.ends_with(".fl") {
		flare_compiler::parser::SourceFile::Fl(source)
	} else {
		flare_compiler::parser::SourceFile::Jsx(source)
	};

	let output = flare_compiler::compile(source_file).map_err(|e| miette::miette!("{e}"))?;
	serde_json::to_string(&output).map_err(|e| miette::miette!("JSON error: {e}"))
}
