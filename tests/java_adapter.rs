mod common;

use ast_outline_oxidized::core::{KIND_CLASS, KIND_INTERFACE, KIND_NAMESPACE, KIND_RECORD};
use common::{find_decl, parse_temp};

#[test]
fn java_collects_package_import_and_type_declarations() {
  let parsed = parse_temp(
    "UserService.java",
    "package com.example.demo;\n\nimport java.util.List;\n\npublic interface Repository { }\npublic record UserDto(String id) { }\npublic class UserService { }\n",
  );

  assert_eq!(parsed.language, "java");
  assert!(parsed.imports.iter().any(|import| import == "package com.example.demo"));
  assert!(parsed.imports.iter().any(|import| import == "import java.util.List"));
  assert_eq!(
    find_decl(&parsed.declarations, "com").unwrap().kind.as_str(),
    KIND_NAMESPACE
  );
  assert_eq!(
    find_decl(&parsed.declarations, "Repository").unwrap().kind.as_str(),
    KIND_INTERFACE
  );
  assert_eq!(
    find_decl(&parsed.declarations, "UserDto").unwrap().kind.as_str(),
    KIND_RECORD
  );
  assert_eq!(
    find_decl(&parsed.declarations, "UserService").unwrap().kind.as_str(),
    KIND_CLASS
  );
}
