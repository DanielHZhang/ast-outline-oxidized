mod common;

use ast_outline_oxidized::core::{Core, KIND_CLASS, KIND_CTOR, KIND_FIELD, KIND_FUNCTION, KIND_METHOD, OutlineOptions};
use ast_outline_oxidized::render::Renderer;
use common::{find_decl, parse_temp};

#[test]
fn python_outline_show_and_imports() {
  let parsed = parse_temp(
    "service.py",
    "from .models import User\n\nclass UserService:\n    def get_by_id(self, id):\n        return User(id)\n\ndef helper():\n    return 1\n",
  );

  assert_eq!(parsed.language, "python");
  assert!(parsed.imports.iter().any(|import| import == "from .models import User"));

  let out = Renderer::render_outline(
    &parsed,
    &OutlineOptions {
      show_imports: true,
      ..OutlineOptions::default()
    },
  );
  assert!(out.contains("class UserService"));
  assert!(out.contains("def get_by_id"));
  assert!(out.contains("# imports: from .models import User"));

  let matches = Core::find_symbols(&parsed, "get_by_id");
  assert_eq!(matches.len(), 1);
  assert!(matches[0].source.contains("return User"));
}

#[test]
fn python_tree_sitter_declarations_and_source_ranges() {
  let parsed = parse_temp(
    "service.py",
    "import os\nfrom functools import wraps\n\ndef deco(fn):\n    return fn\n\n@deco\nclass Service(Base):\n    \"\"\"Service docs.\"\"\"\n    version = 1\n\n    def __init__(self):\n        self.ready = True\n\n    @deco\n    def load(self):\n        return os.getcwd()\n\nasync def fetch():\n    return \"ok\"\n",
  );

  assert!(parsed.imports.iter().any(|import| import == "import os"));
  assert!(
    parsed
      .imports
      .iter()
      .any(|import| import == "from functools import wraps")
  );
  let service = find_decl(&parsed.declarations, "Service").unwrap();
  assert_eq!(service.kind.as_str(), KIND_CLASS);
  assert!(service.bases.iter().any(|base| base == "Base"));
  assert!(service.docs_inside);
  assert_eq!(
    find_decl(&service.children, "version").unwrap().kind.as_str(),
    KIND_FIELD
  );
  assert_eq!(
    find_decl(&service.children, "__init__").unwrap().kind.as_str(),
    KIND_CTOR
  );
  assert_eq!(find_decl(&service.children, "load").unwrap().kind.as_str(), KIND_METHOD);
  let fetch = find_decl(&parsed.declarations, "fetch").unwrap();
  assert_eq!(fetch.kind.as_str(), KIND_FUNCTION);
  assert!(!fetch.docs_inside);
}

#[test]
fn malformed_python_keeps_heuristic_detectable_declarations() {
  let parsed = parse_temp("broken.py", "def salvage():\n    return 1\n\nclass Broken:\n");

  assert!(find_decl(&parsed.declarations, "salvage").is_some());
  assert!(find_decl(&parsed.declarations, "Broken").is_some());
}
