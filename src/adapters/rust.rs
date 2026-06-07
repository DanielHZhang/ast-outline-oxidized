use crate::core::*;
use regex::Regex;

use super::{ImportRegion, ParseParts, TreeParseContext, TreeParsed, brace, select_tree_or_heuristic};

#[derive(Clone, Copy)]
enum RustOwner {
	Module,
	Impl,
	Trait,
}

pub(super) fn parse(text: &str) -> (ParseParts, usize, usize) {
	match TreeParseContext::parse_rust(text) {
		Ok(parsed) => select_tree_or_heuristic(parsed, || parse_heuristic(text)),
		Err(_) => (parse_heuristic(text), 0, 0),
	}
}

fn parse_heuristic(text: &str) -> ParseParts {
	let imports = text
		.lines()
		.filter(|l| l.trim_start().starts_with("use ") || l.trim_start().starts_with("mod "))
		.map(|l| l.trim().trim_end_matches(';').to_string())
		.collect();
	let re = Regex::new(
		r"(?m)^\s*(?P<vis>pub(?:\([^)]*\))?\s+)?(?P<kw>struct|enum|trait|impl|fn|async\s+fn|const\s+fn)\s+(?P<name>[A-Za-z_][\w]*)",
	)
	.unwrap();
	let decls = brace::named_capture_decls(text, &re);
	(decls, imports, Vec::new(), Vec::new())
}

impl<'a> TreeParseContext<'a> {
	fn parse_rust(text: &'a str) -> Result<TreeParsed, String> {
		let mut parser = tree_sitter::Parser::new();
		let language: tree_sitter::Language = tree_sitter_rust::LANGUAGE.into();
		parser.set_language(&language).map_err(|e| e.to_string())?;
		let tree = parser
			.parse(text, None)
			.ok_or_else(|| "tree-sitter rust parse failed".to_string())?;
		let root = tree.root_node();
		let ctx = Self::new(text);
		let error_count = Self::count_parse_errors(root);
		let mut imports = Vec::new();
		let mut import_regions = Vec::new();
		ctx.collect_rust_imports(root, &mut imports, &mut import_regions);
		let declarations = ctx.rust_declarations_in_container(root, RustOwner::Module);
		Ok(TreeParsed {
			parts: (declarations, imports, Vec::new(), import_regions),
			error_count,
			conditional_imports_count: 0,
		})
	}

	fn collect_rust_imports(
		&self,
		node: tree_sitter::Node<'_>,
		imports: &mut Vec<String>,
		import_regions: &mut Vec<ImportRegion>,
	) {
		let is_bodyless_mod = node.kind() == "mod_item" && self.rust_declaration_body(node).is_none();
		if matches!(node.kind(), "use_declaration" | "extern_crate_declaration") || is_bodyless_mod {
			imports.push(self.text_of(node).trim().trim_end_matches(';').to_string());
			import_regions.push((node.start_byte(), node.end_byte()));
		}
		for child in self.named_children(node) {
			self.collect_rust_imports(child, imports, import_regions);
		}
	}

	fn rust_declarations_in_container(&self, container: tree_sitter::Node<'_>, owner: RustOwner) -> Vec<Declaration> {
		let mut declarations = Vec::new();
		for child in self.named_children(container) {
			match child.kind() {
				"function_item" | "function_signature_item" => {
					if let Some(declaration) = self.rust_function_declaration(child, owner) {
						declarations.push(declaration);
					}
				}
				"struct_item" => {
					if let Some(declaration) = self.rust_named_item(child, KIND_STRUCT) {
						declarations.push(declaration);
					}
				}
				"enum_item" => {
					if let Some(mut declaration) = self.rust_named_item(child, KIND_ENUM) {
						declaration.children = self.rust_enum_variants(child);
						declarations.push(declaration);
					}
				}
				"trait_item" => {
					if let Some(mut declaration) = self.rust_named_item(child, KIND_INTERFACE) {
						declaration.native_kind = "trait".to_string();
						if let Some(body) = self.rust_declaration_body(child) {
							declaration.children = self.rust_declarations_in_container(body, RustOwner::Trait);
						}
						declarations.push(declaration);
					}
				}
				"impl_item" => {
					declarations.push(self.rust_impl_declaration(child));
				}
				"mod_item" if self.rust_declaration_body(child).is_some() => {
					if let Some(mut declaration) = self.rust_named_item(child, KIND_NAMESPACE) {
						if let Some(body) = self.rust_declaration_body(child) {
							declaration.children = self.rust_declarations_in_container(body, RustOwner::Module);
						}
						declarations.push(declaration);
					}
				}
				"const_item" | "static_item" | "type_item" => {
					if let Some(declaration) = self.rust_named_item(child, KIND_FIELD) {
						declarations.push(declaration);
					}
				}
				"declaration_list" => {
					declarations.extend(self.rust_declarations_in_container(child, owner));
				}
				_ => {}
			}
		}
		declarations
	}

	fn rust_named_item(&self, node: tree_sitter::Node<'_>, kind: &str) -> Option<Declaration> {
		let name = self
			.field_text(node, "name")
			.or_else(|| self.first_identifier_text(node))?;
		let mut declaration = self.declaration_from_node(node, kind, name, self.signature_header(node));
		self.attach_rust_metadata(&mut declaration, node);
		Some(declaration)
	}

	fn rust_function_declaration(&self, node: tree_sitter::Node<'_>, owner: RustOwner) -> Option<Declaration> {
		let name = self
			.field_text(node, "name")
			.or_else(|| self.first_identifier_text(node))?;
		let kind = match owner {
			RustOwner::Impl | RustOwner::Trait => KIND_METHOD,
			RustOwner::Module => KIND_FUNCTION,
		};
		let mut declaration = self.declaration_from_node(node, kind, name, self.signature_header(node));
		self.attach_rust_metadata(&mut declaration, node);
		Some(declaration)
	}

	fn rust_impl_declaration(&self, node: tree_sitter::Node<'_>) -> Declaration {
		let type_name = node
			.child_by_field_name("type")
			.map(|child| self.text_of(child).trim().to_string())
			.filter(|s| !s.is_empty())
			.unwrap_or_else(|| {
				self
					.signature_header(node)
					.trim_start_matches("impl")
					.trim()
					.to_string()
			});
		let name = if type_name.starts_with("impl") {
			type_name
		} else {
			format!("impl {type_name}")
		};
		let mut declaration = self.declaration_from_node(node, KIND_NAMESPACE, name, self.signature_header(node));
		self.attach_rust_metadata(&mut declaration, node);
		if let Some(body) = self.rust_declaration_body(node) {
			declaration.children = self.rust_declarations_in_container(body, RustOwner::Impl);
		}
		declaration
	}

	fn rust_declaration_body<'tree>(&self, node: tree_sitter::Node<'tree>) -> Option<tree_sitter::Node<'tree>> {
		node.child_by_field_name("body").or_else(|| {
			self
				.named_children(node)
				.into_iter()
				.find(|child| child.kind() == "declaration_list")
		})
	}

	fn rust_enum_variants(&self, node: tree_sitter::Node<'_>) -> Vec<Declaration> {
		let mut variants = Vec::new();
		self.collect_rust_enum_variants(node, &mut variants);
		variants
	}

	fn collect_rust_enum_variants(&self, node: tree_sitter::Node<'_>, variants: &mut Vec<Declaration>) {
		if node.kind() == "enum_variant" {
			if let Some(name) = self
				.field_text(node, "name")
				.or_else(|| self.first_identifier_text(node))
			{
				variants.push(self.declaration_from_node(node, KIND_ENUM_MEMBER, name, self.signature_header(node)));
			}
			return;
		}
		for child in self.named_children(node) {
			self.collect_rust_enum_variants(child, variants);
		}
	}

	fn attach_rust_metadata(&self, declaration: &mut Declaration, node: tree_sitter::Node<'_>) {
		let item_text = self.text_of(node);
		let signature = self.signature_header(node);
		declaration.visibility = if signature.contains("pub ") || signature.starts_with("pub(") {
			"public"
		} else {
			""
		}
		.to_string();
		for line in item_text.lines() {
			let trimmed = line.trim();
			if trimmed.starts_with("#[") || trimmed.starts_with("#![") {
				declaration.attrs.push(trimmed.to_string());
			} else if trimmed.starts_with("///") || trimmed.starts_with("//!") {
				declaration.docs.push(trimmed.to_string());
			} else if trimmed.is_empty() {
				continue;
			} else {
				break;
			}
		}
	}
}
