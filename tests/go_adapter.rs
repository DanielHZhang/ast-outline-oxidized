mod common;

use ast_outline_oxidized::core::{KIND_FUNCTION, KIND_NAMESPACE, KIND_STRUCT};
use common::{find_decl, parse_temp};

#[test]
fn go_collects_package_imports_structs_and_functions() {
  let parsed = parse_temp(
    "service.go",
    "package service\n\nimport \"fmt\"\n\ntype UserService struct {\n  Name string\n}\n\nfunc LoadUser() {\n  fmt.Println(\"ok\")\n}\n",
  );

  assert_eq!(parsed.language, "go");
  assert!(parsed.imports.iter().any(|import| import == "package service"));
  assert!(parsed.imports.iter().any(|import| import == "import \"fmt\""));
  assert_eq!(
    find_decl(&parsed.declarations, "service").unwrap().kind.as_str(),
    KIND_NAMESPACE
  );
  assert_eq!(
    find_decl(&parsed.declarations, "UserService").unwrap().kind.as_str(),
    KIND_STRUCT
  );
  assert_eq!(
    find_decl(&parsed.declarations, "LoadUser").unwrap().kind.as_str(),
    KIND_FUNCTION
  );
}
