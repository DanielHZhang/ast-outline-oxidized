mod common;

use ast_outline_oxidized::core::{
	KIND_ENUM, KIND_ENUM_MEMBER, KIND_INTERFACE, KIND_METHOD, KIND_NAMESPACE, KIND_STRUCT,
};
use common::{find_decl, parse_temp};

#[test]
fn rust_tree_sitter_nesting_and_imports() {
	let parsed = parse_temp(
		"lib.rs",
		"use crate::model::User;\nmod schema;\n\npub struct Repo;\n\nimpl Repo {\n    pub fn new() -> Self {\n        Self\n    }\n\n    fn save(&self, user: User) {\n        let _ = user;\n    }\n}\n",
	);

	assert!(parsed.imports.iter().any(|import| import == "use crate::model::User"));
	assert!(parsed.imports.iter().any(|import| import == "mod schema"));
	let repo = find_decl(&parsed.declarations, "Repo").unwrap();
	assert_eq!(repo.kind.as_str(), KIND_STRUCT);
	let impl_repo = parsed
		.declarations
		.iter()
		.find(|declaration| {
			declaration.kind == KIND_NAMESPACE
				&& declaration.name.contains("Repo")
				&& declaration.children.iter().any(|child| child.name == "new")
		})
		.unwrap();
	assert_eq!(
		find_decl(&impl_repo.children, "new").unwrap().kind.as_str(),
		KIND_METHOD
	);
	assert_eq!(
		find_decl(&impl_repo.children, "save").unwrap().kind.as_str(),
		KIND_METHOD
	);
}

#[test]
fn rust_traits_and_enum_variants_are_nested() {
	let parsed = parse_temp(
		"model.rs",
		"pub trait Repository {\n    fn save(&self);\n}\n\npub enum State {\n    Idle,\n    Busy(String),\n}\n",
	);

	let trait_decl = find_decl(&parsed.declarations, "Repository").unwrap();
	assert_eq!(trait_decl.kind.as_str(), KIND_INTERFACE);
	assert_eq!(
		find_decl(&trait_decl.children, "save").unwrap().kind.as_str(),
		KIND_METHOD
	);

	let state = find_decl(&parsed.declarations, "State").unwrap();
	assert_eq!(state.kind.as_str(), KIND_ENUM);
	assert_eq!(
		find_decl(&state.children, "Idle").unwrap().kind.as_str(),
		KIND_ENUM_MEMBER
	);
	assert_eq!(
		find_decl(&state.children, "Busy").unwrap().kind.as_str(),
		KIND_ENUM_MEMBER
	);
}

#[test]
fn malformed_rust_keeps_heuristic_detectable_declarations() {
	let parsed = parse_temp("broken.rs", "use crate::x;\n\npub struct Broken {\n");

	assert!(find_decl(&parsed.declarations, "Broken").is_some());
}
