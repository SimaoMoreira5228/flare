#![deny(warnings)]

pub mod analyzer;
pub mod codegen;
pub mod ir;
pub mod optimizer;
pub mod parser;
pub mod remote;
pub mod util;

use codegen::{BuildTarget, CodegenOutput};
use miette::Result;
use parser::SourceFile;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

#[derive(Debug, Clone)]
pub struct Compiler {
	target: BuildTarget,
	route_params: Vec<String>,
}

impl Default for Compiler {
	fn default() -> Self {
		Self {
			target: BuildTarget::Client,
			route_params: Vec::new(),
		}
	}
}

impl Compiler {
	pub fn new() -> Self {
		Self::default()
	}

	pub fn target(mut self, target: BuildTarget) -> Self {
		self.target = target;
		self
	}

	pub fn route_params(mut self, params: Vec<String>) -> Self {
		self.route_params = params;
		self
	}

	pub fn compile(&self, source: SourceFile) -> Result<CodegenOutput> {
		let route_params = &self.route_params;
		match source {
			SourceFile::Jsx { ref path, .. } | SourceFile::Flare { ref path, .. } | SourceFile::Md { ref path, .. } => {
				let path = path.clone();
				let component = parser::parse(source)?;
				let analysis = analyzer::analyze(component)?;
				codegen::codegen(analysis, self.target, &path, route_params)
			}
			SourceFile::Remote { path, content } => {
				let functions = remote::parse_remote(&content, &path)?;
				let js_code = if self.target == BuildTarget::Server {
					let mut s = content.clone();
					s.push_str(&remote::generate_server_registrations(&functions));
					s
				} else {
					remote::generate_client_wrappers(&functions)
				};
				let dts_code = Some(remote::generate_type_declarations(&functions));
				let file_id = crate::util::hash_string(&path);
				Ok(CodegenOutput {
					file_id,
					js_code,
					js_map: None,
					dts_code,
					css_code: None,
					props: vec![],
				})
			}
		}
	}

	pub fn compile_all(&self, sources: Vec<SourceFile>) -> Vec<Result<CodegenOutput>> {
		#[cfg(not(target_arch = "wasm32"))]
		{
			use rayon::prelude::*;
			sources.into_par_iter().map(|s| self.compile(s)).collect()
		}
		#[cfg(target_arch = "wasm32")]
		{
			sources.into_iter().map(|s| self.compile(s)).collect()
		}
	}
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn compile_wasm(
	source_type: &str,
	path: &str,
	content: &str,
	target: &str,
	route_params: &str,
) -> core::result::Result<String, String> {
	let build_target = match target {
		"server" => BuildTarget::Server,
		_ => BuildTarget::Client,
	};

	let rp: Vec<String> = if route_params.is_empty() {
		Vec::new()
	} else {
		serde_json::from_str(route_params).unwrap_or_default()
	};

	let source_file = match source_type {
		"jsx" => SourceFile::Jsx {
			path: path.into(),
			content: content.into(),
		},
		"flare" => SourceFile::Flare {
			path: path.into(),
			content: content.into(),
		},
		"md" => SourceFile::Md {
			path: path.into(),
			content: content.into(),
		},
		"remote" => SourceFile::Remote {
			path: path.into(),
			content: content.into(),
		},
		_ => return Err("Invalid source type".into()),
	};

	let compiler = Compiler::new().target(build_target).route_params(rp);
	let result = compiler.compile(source_file).map_err(|e| format!("{:?}", e))?;

	serde_json::to_string(&result).map_err(|e| e.to_string())
}
