pub mod codegen;
pub mod parser;

pub use codegen::*;
pub use parser::parse_remote;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct RemoteFunction {
	pub name: String,
	pub stable_id: String,
	pub fn_type: RemoteFnType,
	pub params_sig: String,
	pub return_type: Option<String>,
}

#[derive(Debug, PartialEq, Serialize)]
pub enum RemoteFnType {
	Query,
	LiveQuery,
	Command,
	Form,
	Prerender,
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn parse_single_query() {
		let source = r#"import { query } from 'flare/remote';
import * as db from '$lib/server/database';

export const getPost = query(async (slug) => {
  return db.find(slug);
});"#;
		let fns = parse_remote(source, "test.ts").unwrap();
		assert_eq!(fns.len(), 1);
		assert_eq!(fns[0].name, "getPost");
		assert_eq!(fns[0].fn_type, RemoteFnType::Query);
	}

	#[test]
	fn parse_live_query() {
		let source = r#"
export const getLivePost = query.live(async function*(slug) {
  yield slug;
});"#;
		let fns = parse_remote(source, "test.ts").unwrap();
		assert_eq!(fns.len(), 1);
		assert_eq!(fns[0].name, "getLivePost");
		assert_eq!(fns[0].fn_type, RemoteFnType::LiveQuery);
	}

	#[test]
	fn parse_multiple_exports() {
		let source = r#"
export const getPost = query(async (slug) => slug);
export const createPost = command(async (data) => data);
"#;
		let fns = parse_remote(source, "test.ts").unwrap();
		assert_eq!(fns.len(), 2);
		assert_eq!(fns[0].fn_type, RemoteFnType::Query);
		assert_eq!(fns[1].fn_type, RemoteFnType::Command);
	}

	#[test]
	fn generate_client_wrapper_output() {
		let fns = vec![RemoteFunction {
			stable_id: "test_getPost".into(),
			name: "getPost".into(),
			fn_type: RemoteFnType::Query,
			params_sig: String::new(),
			return_type: None,
		}];
		let out = codegen::generate_client_wrappers(&fns);
		assert!(out.contains("getPost"));
		assert!(out.contains("@flare/runtime/remote"));
	}

	#[test]
	fn generate_type_decls() {
		let fns = vec![RemoteFunction {
			stable_id: "test_getPost".into(),
			name: "getPost".into(),
			fn_type: RemoteFnType::Query,
			params_sig: String::new(),
			return_type: None,
		}];
		let out = codegen::generate_type_declarations(&fns);
		assert!(out.contains("getPost"));
		assert!(out.contains("Promise<any>"));
	}

	#[test]
	fn parse_params_sig() {
		let source = r#"
export const getPost = query(async (slug: string) => {
  return db.find(slug);
});"#;
		let fns = parse_remote(source, "test.ts").unwrap();
		assert_eq!(fns.len(), 1);
		assert_eq!(fns[0].name, "getPost");
		assert!(fns[0].params_sig.contains("slug"));
		assert!(fns[0].params_sig.contains("string"));
	}

	#[test]
	fn generate_type_with_params() {
		let fns = vec![RemoteFunction {
			stable_id: "test".into(),
			name: "getPost".into(),
			fn_type: RemoteFnType::Query,
			params_sig: "slug: string".into(),
			return_type: None,
		}];
		let out = codegen::generate_type_declarations(&fns);
		assert!(out.contains("slug: string"));
		assert!(!out.contains("any[]"));
	}

	#[test]
	fn generate_type_with_return() {
		let fns = vec![RemoteFunction {
			stable_id: "test".into(),
			name: "getPost".into(),
			fn_type: RemoteFnType::Query,
			params_sig: "id: number".into(),
			return_type: Some("Promise<{ title: string }>".into()),
		}];
		let out = codegen::generate_type_declarations(&fns);
		assert!(out.contains("id: number"));
		assert!(out.contains("Promise<{ title: string }>"));
		assert!(!out.contains("Promise<any>"));
	}
}
