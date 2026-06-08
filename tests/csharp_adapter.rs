mod common;

use ast_outline_oxidized::core::{KIND_CLASS, KIND_INTERFACE, KIND_NAMESPACE};
use common::{find_decl, parse_temp};

#[test]
fn csharp_collects_using_namespace_and_types() {
  let parsed = parse_temp(
    "service.cs",
    "using System;\n\nnamespace Demo.Services {\n  public interface IRepository { }\n  public class UserService : IRepository { }\n}\n",
  );

  assert_eq!(parsed.language, "csharp");
  assert!(parsed.imports.iter().any(|import| import == "using System"));
  assert_eq!(
    find_decl(&parsed.declarations, "Demo").unwrap().kind.as_str(),
    KIND_NAMESPACE
  );
  assert_eq!(
    find_decl(&parsed.declarations, "IRepository").unwrap().kind.as_str(),
    KIND_INTERFACE
  );
  assert_eq!(
    find_decl(&parsed.declarations, "UserService").unwrap().kind.as_str(),
    KIND_CLASS
  );
}
