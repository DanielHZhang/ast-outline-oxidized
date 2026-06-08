mod common;

use ast_outline_oxidized::core::{
  KIND_BLOCK, KIND_CLASS, KIND_CTOR, KIND_ENUM, KIND_ENUM_MEMBER, KIND_FIELD, KIND_FUNCTION, KIND_INTERFACE,
  KIND_METHOD,
};
use common::{find_decl, parse_temp};

#[test]
fn typescript_tree_sitter_service_shape_and_dynamic_imports() {
  let parsed = parse_temp(
    "service.ts",
    "import { User } from './model';\nimport type { BasePort } from './ports';\n\n/** Public port. */\nexport interface RepoPort extends BasePort {\n  id: string;\n  load(id: string): Promise<User>;\n}\n\nexport type ServiceOptions = { eager?: boolean };\n\nexport enum State { Idle, Busy = 'busy' }\n\nexport class UserService extends BaseService implements RepoPort {\n  private cache = new Map<string, User>();\n\n  constructor(private readonly options: ServiceOptions) {}\n\n  public async load(id: string): Promise<User> {\n    const lazy = await import('./lazy');\n    return lazy.load(id);\n  }\n}\n\nexport const createService = () => new UserService({});\n",
  );

  assert_eq!(parsed.language, "typescript");
  assert!(
    parsed
      .imports
      .iter()
      .any(|import| import == "import { User } from './model'")
  );
  assert!(
    parsed
      .imports
      .iter()
      .any(|import| import == "import type { BasePort } from './ports'")
  );
  assert_eq!(parsed.conditional_imports_count, 1);

  let repo = find_decl(&parsed.declarations, "RepoPort").unwrap();
  assert_eq!(repo.kind.as_str(), KIND_INTERFACE);
  assert!(repo.bases.iter().any(|base| base == "BasePort"));
  assert_eq!(find_decl(&repo.children, "id").unwrap().kind.as_str(), KIND_FIELD);
  assert_eq!(find_decl(&repo.children, "load").unwrap().kind.as_str(), KIND_METHOD);

  let state = find_decl(&parsed.declarations, "State").unwrap();
  assert_eq!(state.kind.as_str(), KIND_ENUM);
  assert!(
    state
      .children
      .iter()
      .any(|child| child.kind.as_str() == KIND_ENUM_MEMBER && child.name == "Idle")
  );

  let service = find_decl(&parsed.declarations, "UserService").unwrap();
  assert_eq!(service.kind.as_str(), KIND_CLASS);
  assert!(service.bases.iter().any(|base| base == "BaseService"));
  assert!(service.bases.iter().any(|base| base == "RepoPort"));
  assert_eq!(
    find_decl(&service.children, "constructor").unwrap().kind.as_str(),
    KIND_CTOR
  );
  assert_eq!(
    find_decl(&service.children, "cache").unwrap().visibility.as_str(),
    "private"
  );
  assert_eq!(
    find_decl(&parsed.declarations, "createService").unwrap().kind.as_str(),
    KIND_FUNCTION
  );
}

#[test]
fn javascript_tsx_and_structural_callback_blocks_parse() {
  let js = parse_temp(
    "service.js",
    "import api from './api';\n\nexport class JsService {\n  run() { return api.run(); }\n}\n",
  );
  assert!(js.imports.iter().any(|import| import == "import api from './api'"));
  assert_eq!(
    find_decl(&js.declarations, "JsService").unwrap().kind.as_str(),
    KIND_CLASS
  );

  let parsed = parse_temp(
    "component.tsx",
    "import React from 'react';\n\ntype Props = { label: string };\n\nexport function Button(props: Props) {\n  return <button>{props.label}</button>;\n}\n\ndescribe('Button', () => {\n  it('loads lazily', async () => {\n    await import('./lazy');\n  });\n});\n",
  );

  assert!(
    parsed
      .imports
      .iter()
      .any(|import| import == "import React from 'react'")
  );
  assert_eq!(parsed.conditional_imports_count, 1);
  assert_eq!(
    find_decl(&parsed.declarations, "Props").unwrap().kind.as_str(),
    KIND_FIELD
  );
  assert_eq!(
    find_decl(&parsed.declarations, "Button").unwrap().kind.as_str(),
    KIND_FUNCTION
  );
  assert!(
    parsed
      .declarations
      .iter()
      .any(|declaration| declaration.kind.as_str() == KIND_BLOCK && declaration.name.contains("describe"))
  );
}

#[test]
fn malformed_typescript_keeps_imports_and_heuristic_declarations() {
  let parsed = parse_temp("broken.ts", "import thing from './thing';\n\nexport class Broken {\n");

  assert!(
    parsed
      .imports
      .iter()
      .any(|import| import == "import thing from './thing'")
  );
  assert!(find_decl(&parsed.declarations, "Broken").is_some());
}
