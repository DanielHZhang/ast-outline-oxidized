use std::fs;

use ast_outline_oxidized::adapters::AdapterRegistry;
use ast_outline_oxidized::core::{
	Core, Declaration, KIND_BLOCK, KIND_CLASS, KIND_CTOR, KIND_ENUM, KIND_ENUM_MEMBER, KIND_FIELD, KIND_FUNCTION,
	KIND_INTERFACE, KIND_METHOD, KIND_NAMESPACE, KIND_STRUCT, KIND_YAML_KEY, OutlineOptions,
};
use ast_outline_oxidized::grep::{GrepEngine, GrepOptions};
use ast_outline_oxidized::render::Renderer;

fn find_decl<'a>(declarations: &'a [Declaration], name: &str) -> Option<&'a Declaration> {
	declarations.iter().find_map(|declaration| {
		if declaration.name == name {
			Some(declaration)
		} else {
			find_decl(&declaration.children, name)
		}
	})
}

#[test]
fn python_outline_show_and_imports() {
	let dir = tempfile::tempdir().unwrap();
	let path = dir.path().join("service.py");
	fs::write(
        &path,
        "from .models import User\n\nclass UserService:\n    def get_by_id(self, id):\n        return User(id)\n\ndef helper():\n    return 1\n",
    )
    .unwrap();

	let parsed = AdapterRegistry::parse_file(&path).unwrap();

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
fn rust_tree_sitter_nesting_and_imports() {
	let dir = tempfile::tempdir().unwrap();
	let path = dir.path().join("lib.rs");
	fs::write(
        &path,
        "use crate::model::User;\nmod schema;\n\npub struct Repo;\n\nimpl Repo {\n    pub fn new() -> Self {\n        Self\n    }\n\n    fn save(&self, user: User) {\n        let _ = user;\n    }\n}\n",
    )
    .unwrap();

	let parsed = AdapterRegistry::parse_file(&path).unwrap();

	assert!(parsed.imports.iter().any(|import| import == "use crate::model::User"));
	assert!(parsed.imports.iter().any(|import| import == "mod schema"));
	let repo = find_decl(&parsed.declarations, "Repo").unwrap();
	assert_eq!(repo.kind.as_str(), KIND_STRUCT);
	let impl_repo = parsed
		.declarations
		.iter()
		.find(|declaration| {
			declaration.kind == KIND_NAMESPACE
				&& declaration.name.contains("Repo")
				&& declaration.children.iter().any(|child| child.name == "new")
		})
		.unwrap();
	assert_eq!(
		impl_repo
			.children
			.iter()
			.find(|child| child.name == "new")
			.unwrap()
			.kind
			.as_str(),
		KIND_METHOD
	);
	assert_eq!(
		impl_repo
			.children
			.iter()
			.find(|child| child.name == "save")
			.unwrap()
			.kind
			.as_str(),
		KIND_METHOD
	);
}

#[test]
fn python_tree_sitter_declarations_and_source_ranges() {
	let dir = tempfile::tempdir().unwrap();
	let path = dir.path().join("service.py");
	fs::write(
        &path,
        "import os\nfrom functools import wraps\n\ndef deco(fn):\n    return fn\n\n@deco\nclass Service(Base):\n    \"\"\"Service docs.\"\"\"\n    version = 1\n\n    def __init__(self):\n        self.ready = True\n\n    @deco\n    def load(self):\n        return os.getcwd()\n\nasync def fetch():\n    return \"ok\"\n",
    )
    .unwrap();

	let parsed = AdapterRegistry::parse_file(&path).unwrap();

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
		find_decl(&service.children, "__init__").unwrap().kind.as_str(),
		KIND_CTOR
	);
	assert_eq!(find_decl(&service.children, "load").unwrap().kind.as_str(), KIND_METHOD);
	let fetch = find_decl(&parsed.declarations, "fetch").unwrap();
	assert_eq!(fetch.kind.as_str(), KIND_FUNCTION);
	assert!(!fetch.docs_inside);

	let matches = Core::find_symbols(&parsed, "load");
	assert_eq!(matches.len(), 1);
	assert!(matches[0].source.contains("return os.getcwd()"));
}

#[test]
fn typescript_tree_sitter_service_shape_and_dynamic_imports() {
	let dir = tempfile::tempdir().unwrap();
	let path = dir.path().join("service.ts");
	fs::write(
        &path,
        "import { User } from './model';\nimport type { BasePort } from './ports';\n\n/** Public port. */\nexport interface RepoPort extends BasePort {\n  id: string;\n  load(id: string): Promise<User>;\n}\n\nexport type ServiceOptions = { eager?: boolean };\n\nexport enum State { Idle, Busy = 'busy' }\n\nexport class UserService extends BaseService implements RepoPort {\n  private cache = new Map<string, User>();\n\n  constructor(private readonly options: ServiceOptions) {}\n\n  public async load(id: string): Promise<User> {\n    const lazy = await import('./lazy');\n    return lazy.load(id);\n  }\n}\n\nexport const createService = () => new UserService({});\n",
    )
    .unwrap();

	let parsed = AdapterRegistry::parse_file(&path).unwrap();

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
fn js_tsx_and_structural_callback_blocks_parse() {
	let dir = tempfile::tempdir().unwrap();
	let js_path = dir.path().join("service.js");
	fs::write(
		&js_path,
		"import api from './api';\n\nexport class JsService {\n  run() { return api.run(); }\n}\n",
	)
	.unwrap();
	let js = AdapterRegistry::parse_file(&js_path).unwrap();
	assert!(js.imports.iter().any(|import| import == "import api from './api'"));
	assert_eq!(
		find_decl(&js.declarations, "JsService").unwrap().kind.as_str(),
		KIND_CLASS
	);

	let path = dir.path().join("component.tsx");
	fs::write(
        &path,
        "import React from 'react';\n\ntype Props = { label: string };\n\nexport function Button(props: Props) {\n  return <button>{props.label}</button>;\n}\n\ndescribe('Button', () => {\n  it('loads lazily', async () => {\n    await import('./lazy');\n  });\n});\n",
    )
    .unwrap();

	let parsed = AdapterRegistry::parse_file(&path).unwrap();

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
			.any(|declaration| { declaration.kind.as_str() == KIND_BLOCK && declaration.name.contains("describe") })
	);
}

#[test]
fn malformed_sources_keep_heuristic_detectable_declarations() {
	let dir = tempfile::tempdir().unwrap();
	let rust_path = dir.path().join("broken.rs");
	fs::write(&rust_path, "use crate::x;\n\npub struct Broken {\n").unwrap();
	let rust = AdapterRegistry::parse_file(&rust_path).unwrap();
	assert!(find_decl(&rust.declarations, "Broken").is_some());

	let py_path = dir.path().join("broken.py");
	fs::write(&py_path, "def salvage():\n    return 1\n\nclass Broken:\n").unwrap();
	let python = AdapterRegistry::parse_file(&py_path).unwrap();
	assert!(find_decl(&python.declarations, "salvage").is_some());
	assert!(find_decl(&python.declarations, "Broken").is_some());

	let ts_path = dir.path().join("broken.ts");
	fs::write(&ts_path, "import thing from './thing';\n\nexport class Broken {\n").unwrap();
	let typescript = AdapterRegistry::parse_file(&ts_path).unwrap();
	assert!(
		typescript
			.imports
			.iter()
			.any(|import| import == "import thing from './thing'")
	);
	assert!(find_decl(&typescript.declarations, "Broken").is_some());
}

#[test]
fn yaml_outline_handles_quoted_keys() {
	let dir = tempfile::tempdir().unwrap();
	let path = dir.path().join("config.yaml");
	fs::write(
		&path,
		"service:\n  \"quoted-key\": true\n  'single.key': value\n  items:\n    - name: first\n",
	)
	.unwrap();

	let parsed = AdapterRegistry::parse_file(&path).unwrap();

	assert_eq!(parsed.language, "yaml");
	assert_eq!(parsed.declarations[0].kind.as_str(), KIND_YAML_KEY);
	assert_eq!(parsed.declarations[0].name.as_str(), "service");
	assert!(
		parsed.declarations[0]
			.children
			.iter()
			.any(|child| child.name == "quoted-key")
	);
	assert!(
		parsed.declarations[0]
			.children
			.iter()
			.any(|child| child.name == "single.key")
	);
}

#[test]
fn digest_and_grep_smoke() {
	let dir = tempfile::tempdir().unwrap();
	let path = dir.path().join("lib.rs");
	fs::write(
		&path,
		"use crate::model::User;\n\npub struct Repo { }\n\npub fn save(user: User) {\n    user.persist();\n}\n",
	)
	.unwrap();

	let parsed = AdapterRegistry::parse_file(&path).unwrap();
	let digest = Renderer::render_digest(std::slice::from_ref(&parsed), &Default::default(), None);
	assert!(digest.contains("Repo") || digest.contains("save"));

	let options = GrepOptions {
		patterns: vec!["User".into()],
		regex: false,
		case_insensitive: false,
		word: false,
		include_noise: false,
		max_count: None,
		kind_filter: None,
		files_with_matches: false,
		count: false,
	};
	let grep = GrepEngine::run(&parsed, &options);
	assert!(!grep.matches.is_empty());

	let rendered = GrepEngine::render(&[grep], &options);
	assert!(rendered.contains("## imports") || rendered.contains("## matches"));
}
