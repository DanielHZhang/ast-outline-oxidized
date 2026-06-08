mod common;

use ast_outline_oxidized::core::{KIND_ENUM, KIND_ENUM_MEMBER, KIND_FIELD, KIND_INTERFACE, KIND_METHOD, KIND_STRUCT};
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
  assert_eq!(find_decl(&repo.children, "new").unwrap().kind.as_str(), KIND_METHOD);
  assert_eq!(find_decl(&repo.children, "save").unwrap().kind.as_str(), KIND_METHOD);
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
  let busy = find_decl(&state.children, "Busy").unwrap();
  assert_eq!(busy.kind.as_str(), KIND_ENUM_MEMBER);
  assert_eq!(busy.signature, "Busy(String)");
}

#[test]
fn rust_struct_derives_and_fields_are_included() {
  let parsed = parse_temp(
    "inventory.rs",
    "#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]\npub struct Sku(pub u64);\n\n#[derive(Debug, Clone, Eq, PartialEq)]\npub struct Account {\n    pub id: u64,\n    pub tier: AccountTier,\n    pub region: String,\n}\n",
  );

  let sku = find_decl(&parsed.declarations, "Sku").unwrap();
  assert_eq!(sku.attrs, vec!["#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]"]);
  let tuple_field = find_decl(&sku.children, "0").unwrap();
  assert_eq!(tuple_field.kind.as_str(), KIND_FIELD);
  assert_eq!(tuple_field.signature, "pub u64");

  let account = find_decl(&parsed.declarations, "Account").unwrap();
  assert_eq!(account.attrs, vec!["#[derive(Debug, Clone, Eq, PartialEq)]"]);
  assert_eq!(find_decl(&account.children, "id").unwrap().signature, "pub id: u64");
  assert_eq!(
    find_decl(&account.children, "tier").unwrap().signature,
    "pub tier: AccountTier"
  );
  assert_eq!(
    find_decl(&account.children, "region").unwrap().signature,
    "pub region: String"
  );
}

#[test]
fn malformed_rust_keeps_heuristic_detectable_declarations() {
  let parsed = parse_temp("broken.rs", "use crate::x;\n\npub struct Broken {\n");

  assert!(find_decl(&parsed.declarations, "Broken").is_some());
}
