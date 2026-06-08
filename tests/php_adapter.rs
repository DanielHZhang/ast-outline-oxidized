mod common;

use ast_outline_oxidized::core::{KIND_CLASS, KIND_FUNCTION, KIND_INTERFACE, KIND_NAMESPACE};
use common::{find_decl, parse_temp};

#[test]
fn php_collects_namespace_imports_types_and_functions() {
  let parsed = parse_temp(
    "Service.php",
    "<?php\nnamespace Demo\\Service;\n\nuse Demo\\Model\\User;\n\ninterface Repository {}\nclass UserService implements Repository {}\nfunction load_user() {}\n",
  );

  assert_eq!(parsed.language, "php");
  assert!(parsed.imports.iter().any(|import| import == "use Demo\\Model\\User"));
  assert_eq!(
    find_decl(&parsed.declarations, "Demo").unwrap().kind.as_str(),
    KIND_NAMESPACE
  );
  assert_eq!(
    find_decl(&parsed.declarations, "Repository").unwrap().kind.as_str(),
    KIND_INTERFACE
  );
  assert_eq!(
    find_decl(&parsed.declarations, "UserService").unwrap().kind.as_str(),
    KIND_CLASS
  );
  assert_eq!(
    find_decl(&parsed.declarations, "load_user").unwrap().kind.as_str(),
    KIND_FUNCTION
  );
}
