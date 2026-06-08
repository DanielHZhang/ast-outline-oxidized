mod common;

use ast_outline_oxidized::core::{KIND_CLASS, KIND_FIELD, KIND_FUNCTION, KIND_INTERFACE, KIND_NAMESPACE};
use common::{find_decl, parse_temp};

#[test]
fn scala_collects_package_traits_classes_and_values() {
  let parsed = parse_temp(
    "Service.scala",
    "package demo.service\n\nimport scala.concurrent.Future\n\ntrait Repository\ncase class User(id: String)\nclass UserService\ndef loadUser() = User(\"1\")\nval maxUsers = 10\n",
  );

  assert_eq!(parsed.language, "scala");
  assert!(parsed.imports.iter().any(|import| import == "package demo.service"));
  assert!(
    parsed
      .imports
      .iter()
      .any(|import| import == "import scala.concurrent.Future")
  );
  assert_eq!(
    find_decl(&parsed.declarations, "demo").unwrap().kind.as_str(),
    KIND_NAMESPACE
  );
  assert_eq!(
    find_decl(&parsed.declarations, "Repository").unwrap().kind.as_str(),
    KIND_INTERFACE
  );
  assert_eq!(
    find_decl(&parsed.declarations, "User").unwrap().kind.as_str(),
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
