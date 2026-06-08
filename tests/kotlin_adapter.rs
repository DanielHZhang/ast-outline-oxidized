mod common;

use ast_outline_oxidized::core::{KIND_CLASS, KIND_FIELD, KIND_FUNCTION, KIND_NAMESPACE};
use common::{find_decl, parse_temp};

#[test]
fn kotlin_collects_package_classes_functions_and_properties() {
  let parsed = parse_temp(
    "service.kt",
    "package demo.service\n\nimport demo.User\n\ndata class UserDto(val id: String)\nclass UserService { }\nfun loadUser(): User = User()\nval maxUsers = 10\n",
  );

  assert_eq!(parsed.language, "kotlin");
  assert!(parsed.imports.iter().any(|import| import == "package demo.service"));
  assert!(parsed.imports.iter().any(|import| import == "import demo.User"));
  assert_eq!(
    find_decl(&parsed.declarations, "demo").unwrap().kind.as_str(),
    KIND_NAMESPACE
  );
  assert_eq!(
    find_decl(&parsed.declarations, "UserDto").unwrap().kind.as_str(),
    KIND_CLASS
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
