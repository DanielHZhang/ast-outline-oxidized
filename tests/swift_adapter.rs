mod common;

use ast_outline_oxidized::core::{KIND_CLASS, KIND_FIELD, KIND_FUNCTION, KIND_INTERFACE, KIND_STRUCT};
use common::{find_decl, parse_temp};

#[test]
fn swift_collects_imports_types_functions_and_properties() {
  let parsed = parse_temp(
    "Service.swift",
    "import Foundation\n\nprotocol Repository { }\nstruct User { }\nclass UserService { }\nfunc loadUser() -> User { User() }\nlet maxUsers = 10\n",
  );

  assert_eq!(parsed.language, "swift");
  assert!(parsed.imports.iter().any(|import| import == "import Foundation"));
  assert_eq!(
    find_decl(&parsed.declarations, "Repository").unwrap().kind.as_str(),
    KIND_INTERFACE
  );
  assert_eq!(
    find_decl(&parsed.declarations, "User").unwrap().kind.as_str(),
    KIND_STRUCT
  );
  assert_eq!(
    find_decl(&parsed.declarations, "UserService").unwrap().kind.as_str(),
    KIND_CLASS
  );
  assert_eq!(
    find_decl(&parsed.declarations, "loadUser").unwrap().kind.as_str(),
    KIND_FUNCTION
  );
  assert_eq!(
    find_decl(&parsed.declarations, "maxUsers").unwrap().kind.as_str(),
    KIND_FIELD
  );
}
