mod common;

use ast_outline_oxidized::core::{KIND_CLASS, KIND_NAMESPACE, KIND_STRUCT};
use common::{find_decl, parse_temp};

#[test]
fn cpp_collects_includes_namespaces_and_types() {
  let parsed = parse_temp(
    "widget.hpp",
    "#include <vector>\n#include \"base.h\"\n\nnamespace ui {\nstruct Point { int x; };\nclass Widget { };\n}\n",
  );

  assert_eq!(parsed.language, "cpp");
  assert!(parsed.imports.iter().any(|import| import == "#include <vector>"));
  assert!(parsed.imports.iter().any(|import| import == "#include \"base.h\""));
  assert_eq!(
    find_decl(&parsed.declarations, "ui").unwrap().kind.as_str(),
    KIND_NAMESPACE
  );
  assert_eq!(
    find_decl(&parsed.declarations, "Point").unwrap().kind.as_str(),
    KIND_STRUCT
  );
  assert_eq!(
    find_decl(&parsed.declarations, "Widget").unwrap().kind.as_str(),
    KIND_CLASS
  );
}
