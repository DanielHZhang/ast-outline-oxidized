use crate::core::*;
use regex::Regex;
use std::path::Path;

type NoiseRegion = (usize, usize, String);
type ImportRegion = (usize, usize);
type ParseParts = (Vec<Declaration>, Vec<String>, Vec<NoiseRegion>, Vec<ImportRegion>);
type IndentedDeclaration = (usize, Declaration);

#[derive(Clone, Debug)]
pub struct LanguageSpec {
	pub language: &'static str,
	pub display_name: &'static str,
	pub extensions: &'static [&'static str],
	pub basenames: &'static [&'static str],
}

pub struct AdapterRegistry;

impl AdapterRegistry {
	pub fn specs() -> &'static [LanguageSpec] {
		&[
			LanguageSpec {
				language: "csharp",
				display_name: "C#",
				extensions: &[".cs"],
				basenames: &[],
			},
			LanguageSpec {
				language: "cpp",
				display_name: "C++",
				extensions: &[
					".cpp", ".cc", ".cxx", ".c++", ".h", ".hpp", ".hh", ".hxx", ".h++", ".ipp", ".tpp", ".inl", ".cppm", ".ixx",
				],
				basenames: &[],
			},
			LanguageSpec {
				language: "python",
				display_name: "Python",
				extensions: &[".py", ".pyi"],
				basenames: &[],
			},
			LanguageSpec {
				language: "typescript",
				display_name: "TypeScript/JavaScript",
				extensions: &[".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs"],
				basenames: &[],
			},
			LanguageSpec {
				language: "java",
				display_name: "Java",
				extensions: &[".java"],
				basenames: &[],
			},
			LanguageSpec {
				language: "kotlin",
				display_name: "Kotlin",
				extensions: &[".kt", ".kts"],
				basenames: &[],
			},
			LanguageSpec {
				language: "scala",
				display_name: "Scala",
				extensions: &[".scala", ".sc"],
				basenames: &[],
			},
			LanguageSpec {
				language: "go",
				display_name: "Go",
				extensions: &[".go"],
				basenames: &[],
			},
			LanguageSpec {
				language: "rust",
				display_name: "Rust",
				extensions: &[".rs"],
				basenames: &[],
			},
			LanguageSpec {
				language: "php",
				display_name: "PHP",
				extensions: &[".php", ".phtml", ".phps", ".php8"],
				basenames: &[],
			},
			LanguageSpec {
				language: "ruby",
				display_name: "Ruby",
				extensions: &[".rb", ".rake", ".gemspec", ".ru"],
				basenames: &["Rakefile", "Gemfile"],
			},
			LanguageSpec {
				language: "lua",
				display_name: "Lua",
				extensions: &[".lua", ".wlua"],
				basenames: &[],
			},
			LanguageSpec {
				language: "css",
				display_name: "CSS",
				extensions: &[".css"],
				basenames: &[],
			},
			LanguageSpec {
				language: "scss",
				display_name: "SCSS",
				extensions: &[".scss"],
				basenames: &[],
			},
			LanguageSpec {
				language: "sql",
				display_name: "SQL",
				extensions: &[".sql"],
				basenames: &[],
			},
			LanguageSpec {
				language: "swift",
				display_name: "Swift",
				extensions: &[".swift"],
				basenames: &[],
			},
			LanguageSpec {
				language: "html",
				display_name: "HTML",
				extensions: &[".html", ".htm"],
				basenames: &[],
			},
			LanguageSpec {
				language: "markdown",
				display_name: "Markdown",
				extensions: &[".md", ".markdown", ".mdx", ".mdown"],
				basenames: &[],
			},
			LanguageSpec {
				language: "yaml",
				display_name: "YAML",
				extensions: &[".yaml", ".yml"],
				basenames: &[],
			},
		]
	}

	pub fn get(path: &Path) -> Option<&'static LanguageSpec> {
		let ext = path
			.extension()
			.map(|e| format!(".{}", e.to_string_lossy().to_lowercase()))
			.unwrap_or_default();
		let file_name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
		Self::specs()
			.iter()
			.find(|spec| spec.extensions.contains(&ext.as_str()) || spec.basenames.contains(&file_name))
	}

	pub fn supported_extensions() -> Vec<&'static str> {
		Self::specs()
			.iter()
			.flat_map(|s| s.extensions.iter().copied())
			.collect()
	}

	pub fn supported_languages() -> Vec<(&'static str, Vec<&'static str>)> {
		Self::specs()
			.iter()
			.map(|s| (s.display_name, s.extensions.to_vec()))
			.collect()
	}

	pub fn parse_file(path: &Path) -> Result<ParseResult, String> {
		let spec = Self::get(path).ok_or_else(|| format!("unsupported file type: {}", path.display()))?;
		let source = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
		Ok(GenericAdapter::new(spec.language).parse(path, source))
	}
}

struct GenericAdapter {
	language: &'static str,
}

impl GenericAdapter {
	fn new(language: &'static str) -> Self {
		Self { language }
	}

	fn parse(&self, path: &Path, source: Vec<u8>) -> ParseResult {
		let text = String::from_utf8_lossy(&source).into_owned();
		let line_count = text.lines().count().max(if text.is_empty() { 0 } else { 1 });
		let (parts, error_count, conditional_imports_count) = match self.language {
			"python" => self.parse_python(&text),
			"rust" => self.parse_rust(&text),
			"typescript" => self.parse_typescript(path, &text),
			"markdown" => (self.parse_markdown(&text), 0, 0),
			"yaml" => (self.parse_yaml(&text), 0, 0),
			"css" | "scss" => (self.parse_css(&text), 0, 0),
			"html" => (self.parse_html(&text), 0, 0),
			"sql" => (self.parse_sql(&text), 0, 0),
			"ruby" => (self.parse_ruby(&text), 0, 0),
			"lua" => (self.parse_lua(&text), 0, 0),
			_ => (self.parse_brace_language(&text), 0, 0),
		};
		let (declarations, imports, noise, import_regions) = parts;
		ParseResult {
			path: path.to_path_buf(),
			language: self.language.to_string(),
			source,
			line_count,
			declarations,
			error_count,
			imports,
			conditional_imports_count,
			noise_regions: noise,
			import_regions,
		}
	}

	fn parse_python(&self, text: &str) -> (ParseParts, usize, usize) {
		match TreeParseContext::parse_python(text) {
			Ok(parsed) => Self::select_tree_or_heuristic(parsed, || self.parse_python_heuristic(text)),
			Err(_) => (self.parse_python_heuristic(text), 0, 0),
		}
	}

	fn parse_rust(&self, text: &str) -> (ParseParts, usize, usize) {
		match TreeParseContext::parse_rust(text) {
			Ok(parsed) => Self::select_tree_or_heuristic(parsed, || self.parse_rust_heuristic(text)),
			Err(_) => (self.parse_rust_heuristic(text), 0, 0),
		}
	}

	fn parse_typescript(&self, path: &Path, text: &str) -> (ParseParts, usize, usize) {
		match TreeParseContext::parse_typescript(path, text) {
			Ok(parsed) => Self::select_tree_or_heuristic(parsed, || self.parse_brace_language(text)),
			Err(_) => (self.parse_brace_language(text), 0, 0),
		}
	}

	fn select_tree_or_heuristic<F>(parsed: TreeParsed, heuristic: F) -> (ParseParts, usize, usize)
	where
		F: FnOnce() -> ParseParts,
	{
		let tree_has_declarations = has_useful_declarations(&parsed.parts.0);
		if parsed.error_count == 0 {
			if tree_has_declarations {
				(parsed.parts, parsed.error_count, parsed.conditional_imports_count)
			} else {
				(heuristic(), 0, 0)
			}
		} else {
			let fallback = heuristic();
			let fallback_has_declarations = has_useful_declarations(&fallback.0);
			let parts = match (tree_has_declarations, fallback_has_declarations) {
				(true, true) => Self::merge_heuristic_parts(parsed.parts, fallback),
				(true, false) | (false, false) => parsed.parts,
				(false, true) => fallback,
			};
			let conditional_imports_count = if tree_has_declarations {
				parsed.conditional_imports_count
			} else {
				0
			};
			(parts, parsed.error_count, conditional_imports_count)
		}
	}

	fn merge_heuristic_parts(tree: ParseParts, fallback: ParseParts) -> ParseParts {
		let (mut declarations, mut imports, noise_regions, mut import_regions) = tree;
		let (fallback_declarations, fallback_imports, _, fallback_import_regions) = fallback;

		Self::merge_declarations(&mut declarations, fallback_declarations);
		Self::extend_unique(&mut imports, fallback_imports);
		Self::extend_unique(&mut import_regions, fallback_import_regions);

		(declarations, imports, noise_regions, import_regions)
	}

	fn merge_declarations(declarations: &mut Vec<Declaration>, fallback: Vec<Declaration>) {
		for mut candidate in fallback {
			if let Some(existing) = declarations
				.iter_mut()
				.find(|declaration| Self::same_declaration(declaration, &candidate))
			{
				Self::merge_declarations(&mut existing.children, std::mem::take(&mut candidate.children));
			} else {
				declarations.push(candidate);
			}
		}
		declarations.sort_by_key(|declaration| (declaration.start_byte, declaration.start_line));
	}

	fn same_declaration(left: &Declaration, right: &Declaration) -> bool {
		let names_overlap = !left.name.is_empty()
			&& !right.name.is_empty()
			&& (left.name == right.name || left.signature.contains(&right.name) || right.signature.contains(&left.name));

		left.start_line == right.start_line
			&& left.kind == right.kind
			&& (names_overlap || left.signature == right.signature)
	}

	fn extend_unique<T: PartialEq>(items: &mut Vec<T>, candidates: Vec<T>) {
		for candidate in candidates {
			if !items.contains(&candidate) {
				items.push(candidate);
			}
		}
	}

	fn parse_python_heuristic(&self, text: &str) -> ParseParts {
		let def_re = Regex::new(
            r"^(?P<indent>\s*)(?P<async>async\s+)?def\s+(?P<name>[A-Za-z_][\w]*)\s*\((?P<args>[^)]*)\)(?P<ret>\s*->\s*[^:]+)?\s*:",
        )
        .unwrap();
		let class_re = Regex::new(r"^(?P<indent>\s*)class\s+(?P<name>[A-Za-z_][\w]*)(?P<bases>\([^:]*\))?\s*:").unwrap();
		let field_re = Regex::new(r"^(?P<indent>\s*)(?P<name>[A-Za-z_][\w]*)\s*(:\s*[^=]+)?=").unwrap();
		let mut imports = Vec::new();
		let mut import_regions = Vec::new();
		let mut flat: Vec<IndentedDeclaration> = Vec::new();
		let line_starts = line_offsets(text.as_bytes());
		let lines: Vec<&str> = text.lines().collect();
		for (i, line) in lines.iter().enumerate() {
			let line_no = i + 1;
			let trimmed = line.trim();
			if trimmed.starts_with("import ") || trimmed.starts_with("from ") {
				imports.push(trimmed.to_string());
				import_regions.push((line_starts[i], line_starts.get(i + 1).copied().unwrap_or(text.len())));
			}
			if trimmed.starts_with('@') {
				continue;
			}
			if let Some(c) = class_re.captures(line) {
				let indent = c["indent"].len();
				let name = c["name"].to_string();
				let end = python_block_end(&lines, i, indent);
				let start_byte = line_starts[i];
				let end_byte = line_starts.get(end).copied().unwrap_or(text.len());
				let mut d = Declaration::new(KIND_CLASS, &name, trimmed, line_no, end).with_range(start_byte, end_byte);
				d.visibility = visibility_for_name(&name).to_string();
				if let Some(b) = c.name("bases") {
					d.bases = b
						.as_str()
						.trim_matches(&['(', ')'][..])
						.split(',')
						.map(|s| s.trim().to_string())
						.filter(|s| !s.is_empty())
						.collect();
				}
				attach_python_doc(&mut d, &lines, i + 1);
				flat.push((indent, d));
			} else if let Some(c) = def_re.captures(line) {
				let indent = c["indent"].len();
				let name = c["name"].to_string();
				let end = python_block_end(&lines, i, indent);
				let start_byte = line_starts[i];
				let end_byte = line_starts.get(end).copied().unwrap_or(text.len());
				let args = c.name("args").map(|m| m.as_str()).unwrap_or("");
				let ret = c.name("ret").map(|m| m.as_str()).unwrap_or("");
				let prefix = c.name("async").map(|m| m.as_str()).unwrap_or("");
				let sig = format!("{}def {}({}){}", prefix, name, args, ret);
				let kind = if name == "__init__" {
					KIND_CTOR
				} else if indent > 0 {
					KIND_METHOD
				} else {
					KIND_FUNCTION
				};
				let mut d = Declaration::new(kind, &name, sig, line_no, end).with_range(start_byte, end_byte);
				d.visibility = visibility_for_name(&name).to_string();
				attach_python_doc(&mut d, &lines, i + 1);
				flat.push((indent, d));
			} else if let Some(c) = field_re.captures(line) {
				let indent = c["indent"].len();
				let name = c["name"].to_string();
				if !["if", "while", "for", "return"].contains(&name.as_str()) {
					let mut d = Declaration::new(KIND_FIELD, &name, trimmed, line_no, line_no)
						.with_range(line_starts[i], line_starts.get(i + 1).copied().unwrap_or(text.len()));
					d.visibility = visibility_for_name(&name).to_string();
					flat.push((indent, d));
				}
			}
		}
		(nest_by_indent(flat), imports, Vec::new(), import_regions)
	}

	fn parse_markdown(&self, text: &str) -> ParseParts {
		let line_starts = line_offsets(text.as_bytes());
		let lines: Vec<&str> = text.lines().collect();
		let re = Regex::new(r"^(#{1,6})\s+(.+?)\s*$").unwrap();
		let mut flat = Vec::new();
		let mut in_code = false;
		for (i, line) in lines.iter().enumerate() {
			if line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~") {
				in_code = !in_code;
			}
			if in_code {
				continue;
			}
			if let Some(c) = re.captures(line) {
				let depth = c[1].len();
				let title = c[2].trim().to_string();
				let end = markdown_heading_end(&lines, i, depth);
				let d = Declaration::new(KIND_HEADING, title.clone(), line.trim(), i + 1, end)
					.with_range(line_starts[i], line_starts.get(end).copied().unwrap_or(text.len()));
				flat.push((depth, d));
			}
		}
		(nest_by_indent(flat), Vec::new(), Vec::new(), Vec::new())
	}

	fn parse_yaml(&self, text: &str) -> ParseParts {
		let key_re = Regex::new(r#"^(?P<indent>\s*)(-\s*)?(?P<key>[A-Za-z0-9_."'-]+)\s*:"#).unwrap();
		let line_starts = line_offsets(text.as_bytes());
		let lines: Vec<&str> = text.lines().collect();
		let mut flat = Vec::new();
		for (i, line) in lines.iter().enumerate() {
			if let Some(c) = key_re.captures(line) {
				let indent = c["indent"].len();
				let name = c["key"].trim_matches(&['\"', '\''][..]).to_string();
				let mut d = Declaration::new(KIND_YAML_KEY, &name, line.trim(), i + 1, i + 1)
					.with_range(line_starts[i], line_starts.get(i + 1).copied().unwrap_or(text.len()));
				d.match_names.push(name.clone());
				flat.push((indent, d));
			}
		}
		(nest_by_indent(flat), Vec::new(), Vec::new(), Vec::new())
	}

	fn parse_css(&self, text: &str) -> ParseParts {
		let line_starts = line_offsets(text.as_bytes());
		let mut decls = Vec::new();
		let re = Regex::new(r"(?m)^\s*([^@{}][^{]+|@(media|supports|layer|keyframes|mixin|function)[^{]+)\{").unwrap();
		for m in re.captures_iter(text) {
			let whole = m.get(0).unwrap();
			let sig = m[1].trim().to_string();
			let start_line = byte_to_line(&line_starts, whole.start());
			let end_byte = find_matching_brace(text, whole.end() - 1).unwrap_or(whole.end());
			let end_line = byte_to_line(&line_starts, end_byte);
			let kind = if sig.starts_with("@mixin") || sig.starts_with("@function") {
				KIND_MIXIN
			} else if sig.starts_with('@') {
				KIND_AT_RULE
			} else {
				KIND_RULE
			};
			let mut d = Declaration::new(kind, selector_name(&sig), sig.clone(), start_line, end_line)
				.with_range(whole.start(), end_byte);
			d.match_names = selector_tokens(&sig);
			decls.push(d);
		}
		(decls, Vec::new(), Vec::new(), Vec::new())
	}

	fn parse_html(&self, text: &str) -> ParseParts {
		let line_starts = line_offsets(text.as_bytes());
		let tag_re = Regex::new(r#"<(?P<tag>[A-Za-z][\w:-]*)(?P<attrs>[^>/]*)(/?)>"#).unwrap();
		let mut decls = Vec::new();
		let mut imports = Vec::new();
		for c in tag_re.captures_iter(text) {
			let m = c.get(0).unwrap();
			let tag = c.name("tag").unwrap().as_str().to_lowercase();
			if tag.starts_with('!') || tag == "meta" {
				continue;
			}
			let attrs = c.name("attrs").map(|m| m.as_str()).unwrap_or("");
			let sig = html_selector(&tag, attrs);
			if (tag == "script" && attrs.contains("src=")) || (tag == "link" && attrs.contains("href=")) {
				imports.push(m.as_str().to_string());
			}
			let start_line = byte_to_line(&line_starts, m.start());
			let end_line = start_line;
			let mut d = Declaration::new(KIND_HTML_ELEMENT, sig.clone(), sig.clone(), start_line, end_line)
				.with_range(m.start(), m.end());
			d.match_names = selector_tokens(&sig);
			decls.push(d);
		}
		(decls, imports, Vec::new(), Vec::new())
	}

	fn parse_sql(&self, text: &str) -> ParseParts {
		let line_starts = line_offsets(text.as_bytes());
		let table_re = Regex::new(r#"(?im)^\s*CREATE\s+(TABLE|VIEW)\s+(?:IF\s+NOT\s+EXISTS\s+)?([\w."]+)"#).unwrap();
		let col_re = Regex::new(r"(?m)^\s*([A-Za-z_][\w]*)\s+([A-Za-z][\w()]+)").unwrap();
		let mut decls = Vec::new();
		for c in table_re.captures_iter(text) {
			let m = c.get(0).unwrap();
			let kind = if c[1].eq_ignore_ascii_case("VIEW") {
				KIND_VIEW
			} else {
				KIND_TABLE
			};
			let name = c[2].trim_matches('"').to_string();
			let end_byte = text[m.start()..]
				.find(';')
				.map(|n| m.start() + n + 1)
				.unwrap_or(text.len());
			let mut d = Declaration::new(
				kind,
				name.clone(),
				m.as_str().trim(),
				byte_to_line(&line_starts, m.start()),
				byte_to_line(&line_starts, end_byte),
			)
			.with_range(m.start(), end_byte);
			for col in col_re.captures_iter(&text[m.end()..end_byte]) {
				let cm = col.get(0).unwrap();
				let absolute = m.end() + cm.start();
				d.children.push(
					Declaration::new(
						KIND_FIELD,
						col[1].to_string(),
						cm.as_str().trim(),
						byte_to_line(&line_starts, absolute),
						byte_to_line(&line_starts, absolute),
					)
					.with_range(absolute, absolute + cm.as_str().len()),
				);
			}
			decls.push(d);
		}
		(decls, Vec::new(), Vec::new(), Vec::new())
	}

	fn parse_ruby(&self, text: &str) -> ParseParts {
		let re = Regex::new(r"(?m)^\s*(class|module|def)\s+([A-Za-z_][\w:!?=]*)").unwrap();
		let imports = text
			.lines()
			.filter(|l| l.trim_start().starts_with("require") || l.trim_start().starts_with("load "))
			.map(|l| l.trim().to_string())
			.collect();
		(
			self.regex_decls(text, &re, |kw| {
				if kw == "def" {
					KIND_FUNCTION
				} else if kw == "module" {
					KIND_NAMESPACE
				} else {
					KIND_CLASS
				}
			}),
			imports,
			Vec::new(),
			Vec::new(),
		)
	}

	fn parse_lua(&self, text: &str) -> ParseParts {
		let re = Regex::new(r"(?m)^\s*(?:local\s+)?function\s+([A-Za-z_][\w.:]*)").unwrap();
		let line_starts = line_offsets(text.as_bytes());
		let mut decls = Vec::new();
		for c in re.captures_iter(text) {
			let m = c.get(0).unwrap();
			decls.push(
				Declaration::new(
					KIND_FUNCTION,
					c[1].to_string(),
					m.as_str().trim(),
					byte_to_line(&line_starts, m.start()),
					byte_to_line(&line_starts, m.start()),
				)
				.with_range(m.start(), m.end()),
			);
		}
		(decls, Vec::new(), Vec::new(), Vec::new())
	}

	fn parse_rust_heuristic(&self, text: &str) -> ParseParts {
		let imports = text
			.lines()
			.filter(|l| l.trim_start().starts_with("use ") || l.trim_start().starts_with("mod "))
			.map(|l| l.trim().trim_end_matches(';').to_string())
			.collect();
		let re = Regex::new(
            r"(?m)^\s*(?P<vis>pub(?:\([^)]*\))?\s+)?(?P<kw>struct|enum|trait|impl|fn|async\s+fn|const\s+fn)\s+(?P<name>[A-Za-z_][\w]*)",
        )
        .unwrap();
		let decls = self.named_capture_decls(text, &re);
		(decls, imports, Vec::new(), Vec::new())
	}

	fn parse_brace_language(&self, text: &str) -> ParseParts {
		let imports = text
			.lines()
			.filter_map(|l| {
				let t = l.trim();
				if t.starts_with("import ")
					|| t.starts_with("using ")
					|| t.starts_with("#include")
					|| t.starts_with("package ")
					|| t.starts_with("use ")
				{
					Some(t.trim_end_matches(';').to_string())
				} else {
					None
				}
			})
			.collect();
		let re = Regex::new(
            r"(?m)^\s*(?P<vis>public|private|protected|internal|export|static|final|abstract|open|sealed|async|suspend|override|virtual|partial|pub|extern|mut|readonly|const|let|var|fun|func|function|def|interface|class|struct|enum|record|namespace|package|type|protocol|extension|object|data\s+class|case\s+class|trait|void|[A-Za-z_][\w<>?\[\],.:*&]+\s+){0,8}(?P<kw>class|struct|interface|enum|record|namespace|package|function|func|fun|def|void|trait|type|protocol|extension|object|const|let|var)\s+(?P<name>[A-Za-z_$][\w$]*)",
        )
        .unwrap();
		let decls = self.named_capture_decls(text, &re);
		(decls, imports, Vec::new(), Vec::new())
	}

	fn named_capture_decls(&self, text: &str, re: &Regex) -> Vec<Declaration> {
		let line_starts = line_offsets(text.as_bytes());
		let mut decls = Vec::new();
		for c in re.captures_iter(text) {
			let m = c.get(0).unwrap();
			let kw = c.name("kw").map(|m| m.as_str()).unwrap_or("");
			let name = c.name("name").map(|m| m.as_str()).unwrap_or("");
			if name.is_empty() {
				continue;
			}
			let kind = kind_for_keyword(kw, m.as_str());
			let end_byte = text[m.end()..]
				.find('{')
				.and_then(|open_rel| find_matching_brace(text, m.end() + open_rel))
				.unwrap_or_else(|| {
					line_starts
						.get(byte_to_line(&line_starts, m.start()))
						.copied()
						.unwrap_or(text.len())
				});
			let mut d = Declaration::new(
				kind,
				name,
				m.as_str().trim(),
				byte_to_line(&line_starts, m.start()),
				byte_to_line(&line_starts, end_byte),
			)
			.with_range(m.start(), end_byte);
			let sig = m.as_str();
			d.visibility = if sig.contains("private") {
				"private"
			} else if sig.contains("protected") {
				"protected"
			} else if sig.contains("public") || sig.contains("pub ") {
				"public"
			} else {
				""
			}
			.to_string();
			if kind != KIND_CLASS
				&& kind != KIND_STRUCT
				&& kind != KIND_INTERFACE
				&& kind != KIND_ENUM
				&& kind != KIND_RECORD
				&& kind != KIND_NAMESPACE
			{
				d.kind = KIND_FUNCTION.to_string();
			}
			decls.push(d);
		}
		decls
	}

	fn regex_decls<F>(&self, text: &str, re: &Regex, mapper: F) -> Vec<Declaration>
	where
		F: Fn(&str) -> &'static str,
	{
		let line_starts = line_offsets(text.as_bytes());
		let mut decls = Vec::new();
		for c in re.captures_iter(text) {
			let m = c.get(0).unwrap();
			let kw = c.get(1).map(|m| m.as_str()).unwrap_or("");
			let name = c
				.get(2)
				.map(|m| m.as_str())
				.unwrap_or_else(|| c.get(1).map(|m| m.as_str()).unwrap_or(""));
			decls.push(
				Declaration::new(
					mapper(kw),
					name,
					m.as_str().trim(),
					byte_to_line(&line_starts, m.start()),
					byte_to_line(&line_starts, m.start()),
				)
				.with_range(m.start(), m.end()),
			);
		}
		decls
	}
}

struct TreeParsed {
	parts: ParseParts,
	error_count: usize,
	conditional_imports_count: usize,
}

#[derive(Clone, Copy)]
enum RustOwner {
	Module,
	Impl,
	Trait,
}

#[derive(Clone, Copy)]
enum PythonOwner {
	Module,
	Class,
}

#[derive(Clone, Copy)]
enum TypeScriptOwner {
	Module,
	Class,
	Interface,
	Enum,
}

struct TreeParseContext<'a> {
	text: &'a str,
	line_starts: Vec<usize>,
}

impl<'a> TreeParseContext<'a> {
	fn new(text: &'a str) -> Self {
		Self {
			text,
			line_starts: line_offsets(text.as_bytes()),
		}
	}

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

	fn parse_python(text: &'a str) -> Result<TreeParsed, String> {
		let mut parser = tree_sitter::Parser::new();
		let language: tree_sitter::Language = tree_sitter_python::LANGUAGE.into();
		parser.set_language(&language).map_err(|e| e.to_string())?;
		let tree = parser
			.parse(text, None)
			.ok_or_else(|| "tree-sitter python parse failed".to_string())?;
		let root = tree.root_node();
		let ctx = Self::new(text);
		let error_count = Self::count_parse_errors(root);
		let mut imports = Vec::new();
		let mut import_regions = Vec::new();
		ctx.collect_python_imports(root, &mut imports, &mut import_regions);
		let noise_regions = ctx.collect_python_noise(root);
		let declarations = ctx.python_declarations_in_container(root, PythonOwner::Module);
		Ok(TreeParsed {
			parts: (declarations, imports, noise_regions, import_regions),
			error_count,
			conditional_imports_count: 0,
		})
	}

	fn parse_typescript(path: &Path, text: &'a str) -> Result<TreeParsed, String> {
		let mut parser = tree_sitter::Parser::new();
		let is_tsx = path
			.extension()
			.and_then(|extension| extension.to_str())
			.is_some_and(|extension| matches!(extension.to_ascii_lowercase().as_str(), "tsx" | "jsx"));
		let language: tree_sitter::Language = if is_tsx {
			tree_sitter_typescript::LANGUAGE_TSX.into()
		} else {
			tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()
		};
		parser.set_language(&language).map_err(|e| e.to_string())?;
		let tree = parser
			.parse(text, None)
			.ok_or_else(|| "tree-sitter typescript parse failed".to_string())?;
		let root = tree.root_node();
		let ctx = Self::new(text);
		let error_count = Self::count_parse_errors(root);
		let mut imports = Vec::new();
		let mut import_regions = Vec::new();
		ctx.collect_typescript_imports(root, &mut imports, &mut import_regions);
		let declarations = ctx.typescript_declarations_in_container(root, TypeScriptOwner::Module);
		Ok(TreeParsed {
			parts: (declarations, imports, Vec::new(), import_regions),
			error_count,
			conditional_imports_count: ctx.count_typescript_dynamic_imports(root),
		})
	}

	fn count_parse_errors(node: tree_sitter::Node<'_>) -> usize {
		let mut count = usize::from(node.is_error() || node.is_missing());
		for i in 0..node.child_count() {
			if let Some(child) = node.child(i) {
				count += Self::count_parse_errors(child);
			}
		}
		count
	}

	fn named_children<'tree>(&self, node: tree_sitter::Node<'tree>) -> Vec<tree_sitter::Node<'tree>> {
		(0..node.named_child_count())
			.filter_map(|i| node.named_child(i))
			.collect()
	}

	fn text_of(&self, node: tree_sitter::Node<'_>) -> &str {
		self.text.get(node.start_byte()..node.end_byte()).unwrap_or_default()
	}

	fn field_text(&self, node: tree_sitter::Node<'_>, field: &str) -> Option<String> {
		node
			.child_by_field_name(field)
			.map(|child| clean_identifier(self.text_of(child)))
			.filter(|s| !s.is_empty())
	}

	fn first_identifier_text(&self, node: tree_sitter::Node<'_>) -> Option<String> {
		self.named_children(node).into_iter().find_map(|child| {
			if child.kind().ends_with("identifier") {
				let name = clean_identifier(self.text_of(child));
				(!name.is_empty()).then_some(name)
			} else {
				None
			}
		})
	}

	fn node_start_line(&self, node: tree_sitter::Node<'_>) -> usize {
		byte_to_line(&self.line_starts, node.start_byte())
	}

	fn node_end_line(&self, node: tree_sitter::Node<'_>) -> usize {
		let end_byte = node
			.end_byte()
			.saturating_sub(usize::from(node.end_byte() > node.start_byte()));
		byte_to_line(&self.line_starts, end_byte)
	}

	fn signature_header(&self, node: tree_sitter::Node<'_>) -> String {
		let mut header = String::new();
		for line in self.text_of(node).lines() {
			let trimmed = line.trim();
			if trimmed.is_empty()
				|| trimmed.starts_with("#[")
				|| trimmed.starts_with("#![")
				|| trimmed.starts_with("///")
				|| trimmed.starts_with("//!")
				|| trimmed.starts_with('@')
			{
				continue;
			}
			if !header.is_empty() {
				header.push(' ');
			}
			header.push_str(trimmed);
			if trimmed.contains('{') || trimmed.ends_with(':') || trimmed.ends_with(';') {
				break;
			}
		}
		let before_body = header
			.split_once('{')
			.map(|(before, _)| before)
			.unwrap_or(&header)
			.trim_end_matches(';')
			.trim();
		before_body.to_string()
	}

	fn declaration_from_node(
		&self,
		node: tree_sitter::Node<'_>,
		kind: &str,
		name: String,
		signature: String,
	) -> Declaration {
		Declaration::new(
			kind,
			name,
			signature,
			self.node_start_line(node),
			self.node_end_line(node),
		)
		.with_range(node.start_byte(), node.end_byte())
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

	fn collect_typescript_imports(
		&self,
		root: tree_sitter::Node<'_>,
		imports: &mut Vec<String>,
		import_regions: &mut Vec<ImportRegion>,
	) {
		for child in self.named_children(root) {
			if child.kind() == "import_statement" {
				imports.push(self.normalized_statement_text(child));
				import_regions.push((child.start_byte(), child.end_byte()));
			}
		}
	}

	fn normalized_statement_text(&self, node: tree_sitter::Node<'_>) -> String {
		let mut normalized = String::new();
		for part in self.text_of(node).trim().trim_end_matches(';').split_whitespace() {
			if !normalized.is_empty() {
				normalized.push(' ');
			}
			normalized.push_str(part);
		}
		normalized
	}

	fn count_typescript_dynamic_imports(&self, root: tree_sitter::Node<'_>) -> usize {
		self.count_typescript_dynamic_imports_in_scope(root, false)
	}

	fn count_typescript_dynamic_imports_in_scope(&self, node: tree_sitter::Node<'_>, in_scope: bool) -> usize {
		if node.kind() == "import_statement" {
			return 0;
		}
		let scoped = in_scope || self.is_typescript_conditional_import_scope(node);
		let is_dynamic_import = node.kind() == "call_expression"
			&& self.text_of(node).trim_start().starts_with("import")
			&& self.text_of(node).contains('(');
		let mut count = usize::from(scoped && is_dynamic_import);
		for child in self.named_children(node) {
			count += self.count_typescript_dynamic_imports_in_scope(child, scoped);
		}
		count
	}

	fn is_typescript_conditional_import_scope(&self, node: tree_sitter::Node<'_>) -> bool {
		matches!(
			node.kind(),
			"function_declaration"
				| "function"
				| "function_expression"
				| "arrow_function"
				| "generator_function"
				| "method_definition"
				| "class_declaration"
				| "abstract_class_declaration"
				| "if_statement"
				| "for_statement"
				| "for_in_statement"
				| "while_statement"
				| "do_statement"
				| "switch_statement"
				| "try_statement"
				| "catch_clause"
		)
	}

	fn typescript_declarations_in_container(
		&self,
		container: tree_sitter::Node<'_>,
		owner: TypeScriptOwner,
	) -> Vec<Declaration> {
		let mut declarations = Vec::new();
		for child in self.named_children(container) {
			match child.kind() {
				"export_statement" => {
					if let Some(declaration) = self.typescript_export_declaration(child, owner) {
						declarations.push(declaration);
					}
				}
				"class_declaration" | "abstract_class_declaration" => {
					if let Some(declaration) = self.typescript_class_declaration(child, child) {
						declarations.push(declaration);
					}
				}
				"interface_declaration" => {
					if let Some(declaration) = self.typescript_interface_declaration(child, child) {
						declarations.push(declaration);
					}
				}
				"enum_declaration" => {
					if let Some(declaration) = self.typescript_enum_declaration(child, child) {
						declarations.push(declaration);
					}
				}
				"type_alias_declaration" => {
					if let Some(declaration) = self.typescript_named_declaration(child, child, KIND_FIELD) {
						declarations.push(declaration);
					}
				}
				"function_declaration" | "generator_function_declaration" => {
					if let Some(declaration) = self.typescript_function_declaration(child, child, owner) {
						declarations.push(declaration);
					}
				}
				"lexical_declaration" | "variable_declaration" => {
					declarations.extend(self.typescript_variable_declarations(child, owner));
				}
				"expression_statement" => {
					if let Some(declaration) = self.typescript_structural_block(child, child) {
						declarations.push(declaration);
					}
				}
				"method_definition" | "abstract_method_signature" | "method_signature" => {
					if matches!(owner, TypeScriptOwner::Class | TypeScriptOwner::Interface)
						&& let Some(declaration) = self.typescript_method_declaration(child, owner)
					{
						declarations.push(declaration);
					}
				}
				"public_field_definition" | "field_definition" | "property_signature" => {
					if matches!(owner, TypeScriptOwner::Class | TypeScriptOwner::Interface)
						&& let Some(declaration) = self.typescript_field_declaration(child)
					{
						declarations.push(declaration);
					}
				}
				"enum_assignment" | "property_identifier" | "identifier" | "string" => {
					if matches!(owner, TypeScriptOwner::Enum)
						&& let Some(declaration) = self.typescript_enum_member_declaration(child)
					{
						declarations.push(declaration);
					}
				}
				_ => {}
			}
		}
		declarations
	}

	fn typescript_export_declaration(&self, node: tree_sitter::Node<'_>, owner: TypeScriptOwner) -> Option<Declaration> {
		for child in self.named_children(node) {
			match child.kind() {
				"class_declaration" | "abstract_class_declaration" => {
					return self.typescript_class_declaration(child, node);
				}
				"interface_declaration" => {
					return self.typescript_interface_declaration(child, node);
				}
				"enum_declaration" => return self.typescript_enum_declaration(child, node),
				"type_alias_declaration" => {
					return self.typescript_named_declaration(child, node, KIND_FIELD);
				}
				"function_declaration" | "generator_function_declaration" => {
					return self.typescript_function_declaration(child, node, owner);
				}
				"lexical_declaration" | "variable_declaration" => {
					return self.typescript_variable_declarations(child, owner).into_iter().next();
				}
				_ => {}
			}
		}
		None
	}

	fn typescript_class_declaration(
		&self,
		node: tree_sitter::Node<'_>,
		range_node: tree_sitter::Node<'_>,
	) -> Option<Declaration> {
		let name = self
			.field_text(node, "name")
			.or_else(|| self.first_identifier_text(node))?;
		let mut declaration =
			self.declaration_from_node(range_node, KIND_CLASS, name.clone(), self.signature_header(range_node));
		self.attach_typescript_metadata(&mut declaration, range_node, &name);
		declaration.bases = self.typescript_bases(node);
		if let Some(body) = self.typescript_declaration_body(node) {
			declaration.children = self.typescript_declarations_in_container(body, TypeScriptOwner::Class);
		}
		Some(declaration)
	}

	fn typescript_interface_declaration(
		&self,
		node: tree_sitter::Node<'_>,
		range_node: tree_sitter::Node<'_>,
	) -> Option<Declaration> {
		let name = self
			.field_text(node, "name")
			.or_else(|| self.first_identifier_text(node))?;
		let mut declaration = self.declaration_from_node(
			range_node,
			KIND_INTERFACE,
			name.clone(),
			self.signature_header(range_node),
		);
		self.attach_typescript_metadata(&mut declaration, range_node, &name);
		declaration.bases = self.typescript_bases(node);
		if let Some(body) = self.typescript_declaration_body(node) {
			declaration.children = self.typescript_declarations_in_container(body, TypeScriptOwner::Interface);
		}
		Some(declaration)
	}

	fn typescript_enum_declaration(
		&self,
		node: tree_sitter::Node<'_>,
		range_node: tree_sitter::Node<'_>,
	) -> Option<Declaration> {
		let name = self
			.field_text(node, "name")
			.or_else(|| self.first_identifier_text(node))?;
		let mut declaration =
			self.declaration_from_node(range_node, KIND_ENUM, name.clone(), self.signature_header(range_node));
		self.attach_typescript_metadata(&mut declaration, range_node, &name);
		if let Some(body) = self.typescript_declaration_body(node) {
			declaration.children = self.typescript_declarations_in_container(body, TypeScriptOwner::Enum);
		}
		Some(declaration)
	}

	fn typescript_named_declaration(
		&self,
		node: tree_sitter::Node<'_>,
		range_node: tree_sitter::Node<'_>,
		kind: &str,
	) -> Option<Declaration> {
		let name = self
			.field_text(node, "name")
			.or_else(|| self.first_identifier_text(node))?;
		let mut declaration = self.declaration_from_node(range_node, kind, name.clone(), self.signature_header(range_node));
		self.attach_typescript_metadata(&mut declaration, range_node, &name);
		Some(declaration)
	}

	fn typescript_function_declaration(
		&self,
		node: tree_sitter::Node<'_>,
		range_node: tree_sitter::Node<'_>,
		owner: TypeScriptOwner,
	) -> Option<Declaration> {
		let name = self
			.field_text(node, "name")
			.or_else(|| self.first_identifier_text(node))?;
		let kind = if matches!(owner, TypeScriptOwner::Class | TypeScriptOwner::Interface) {
			KIND_METHOD
		} else {
			KIND_FUNCTION
		};
		let mut declaration = self.declaration_from_node(range_node, kind, name.clone(), self.signature_header(range_node));
		self.attach_typescript_metadata(&mut declaration, range_node, &name);
		Some(declaration)
	}

	fn typescript_method_declaration(&self, node: tree_sitter::Node<'_>, owner: TypeScriptOwner) -> Option<Declaration> {
		let name_node = node.child_by_field_name("name").or_else(|| {
			self
				.named_children(node)
				.into_iter()
				.find(|child| child.kind().ends_with("identifier"))
		})?;
		let name = clean_identifier(self.text_of(name_node));
		if name.is_empty() {
			return None;
		}
		let kind = if matches!(owner, TypeScriptOwner::Class) && name == "constructor" {
			KIND_CTOR
		} else {
			KIND_METHOD
		};
		let mut declaration = self.declaration_from_node(node, kind, name.clone(), self.signature_header(node));
		self.attach_typescript_metadata(&mut declaration, node, &name);
		Some(declaration)
	}

	fn typescript_field_declaration(&self, node: tree_sitter::Node<'_>) -> Option<Declaration> {
		let name_node = node.child_by_field_name("name").or_else(|| {
			self.named_children(node).into_iter().find(|child| {
				matches!(
					child.kind(),
					"property_identifier" | "private_property_identifier" | "identifier"
				)
			})
		})?;
		let name = clean_identifier(self.text_of(name_node));
		if name.is_empty() {
			return None;
		}
		let mut declaration = self.declaration_from_node(node, KIND_FIELD, name.clone(), self.signature_header(node));
		self.attach_typescript_metadata(&mut declaration, node, &name);
		Some(declaration)
	}

	fn typescript_enum_member_declaration(&self, node: tree_sitter::Node<'_>) -> Option<Declaration> {
		let name = if node.kind() == "enum_assignment" {
			node
				.child_by_field_name("name")
				.map(|child| clean_identifier(self.text_of(child)))
				.or_else(|| self.first_identifier_text(node))?
		} else {
			clean_identifier(self.text_of(node))
		};
		if name.is_empty() || matches!(name.as_str(), "=" | ",") {
			return None;
		}
		Some(self.declaration_from_node(node, KIND_ENUM_MEMBER, name, self.signature_header(node)))
	}

	fn typescript_variable_declarations(&self, node: tree_sitter::Node<'_>, owner: TypeScriptOwner) -> Vec<Declaration> {
		let mut declarations = Vec::new();
		self.collect_typescript_variable_declarations(node, node, owner, &mut declarations);
		declarations
	}

	fn collect_typescript_variable_declarations(
		&self,
		node: tree_sitter::Node<'_>,
		range_node: tree_sitter::Node<'_>,
		owner: TypeScriptOwner,
		declarations: &mut Vec<Declaration>,
	) {
		if node.kind() == "variable_declarator" {
			if let Some(declaration) = self.typescript_variable_declarator(node, range_node, owner) {
				declarations.push(declaration);
			}
			return;
		}
		for child in self.named_children(node) {
			self.collect_typescript_variable_declarations(child, range_node, owner, declarations);
		}
	}

	fn typescript_variable_declarator(
		&self,
		node: tree_sitter::Node<'_>,
		range_node: tree_sitter::Node<'_>,
		owner: TypeScriptOwner,
	) -> Option<Declaration> {
		let name_node = node
			.child_by_field_name("name")
			.or_else(|| self.named_children(node).into_iter().next())?;
		let name = clean_identifier(self.text_of(name_node));
		if name.is_empty() {
			return None;
		}
		let value = node
			.child_by_field_name("value")
			.or_else(|| self.named_children(node).into_iter().next_back());
		if let Some(value) = value
			&& self.is_typescript_function_value(value)
		{
			let kind = if matches!(owner, TypeScriptOwner::Class | TypeScriptOwner::Interface) {
				KIND_METHOD
			} else {
				KIND_FUNCTION
			};
			let mut declaration =
				self.declaration_from_node(range_node, kind, name.clone(), self.signature_header(range_node));
			self.attach_typescript_metadata(&mut declaration, range_node, &name);
			return Some(declaration);
		}
		if let Some(value) = value
			&& let Some(mut block) = self.typescript_structural_block(value, range_node)
		{
			if block.name.is_empty() {
				block.name = name;
			}
			return Some(block);
		}
		let mut declaration =
			self.declaration_from_node(range_node, KIND_FIELD, name.clone(), self.signature_header(range_node));
		self.attach_typescript_metadata(&mut declaration, range_node, &name);
		Some(declaration)
	}

	fn is_typescript_function_value(&self, node: tree_sitter::Node<'_>) -> bool {
		matches!(
			node.kind(),
			"arrow_function" | "function" | "function_expression" | "generator_function"
		)
	}

	fn typescript_structural_block(
		&self,
		node: tree_sitter::Node<'_>,
		range_node: tree_sitter::Node<'_>,
	) -> Option<Declaration> {
		let call = if node.kind() == "call_expression" {
			node
		} else {
			self
				.named_children(node)
				.into_iter()
				.find(|child| child.kind() == "call_expression")?
		};
		let callback = self.typescript_callback_body(call)?;
		let name = self.typescript_structural_block_name(call);
		let mut declaration = self.declaration_from_node(range_node, KIND_BLOCK, name, self.signature_header(range_node));
		if let Some(body) = callback {
			declaration.children = self.typescript_declarations_in_container(body, TypeScriptOwner::Module);
		}
		Some(declaration)
	}

	fn typescript_callback_body<'tree>(
		&self,
		node: tree_sitter::Node<'tree>,
	) -> Option<Option<tree_sitter::Node<'tree>>> {
		for child in self.named_children(node) {
			if matches!(child.kind(), "arrow_function" | "function" | "function_expression") {
				return Some(self.typescript_declaration_body(child));
			}
			if let Some(found) = self.typescript_callback_body(child) {
				return Some(found);
			}
		}
		None
	}

	fn typescript_structural_block_name(&self, node: tree_sitter::Node<'_>) -> String {
		let call_text = self.text_of(node);
		let callee = call_text
			.split_once('(')
			.map(|(before, _)| before.trim())
			.unwrap_or(call_text.trim());
		if let Some(label) = self.first_typescript_string_literal(node) {
			format!("{callee} {label}")
		} else {
			callee.to_string()
		}
	}

	fn first_typescript_string_literal(&self, node: tree_sitter::Node<'_>) -> Option<String> {
		for child in self.named_children(node) {
			if matches!(child.kind(), "string" | "template_string") {
				return Some(clean_identifier(self.text_of(child)));
			}
			if let Some(found) = self.first_typescript_string_literal(child) {
				return Some(found);
			}
		}
		None
	}

	fn typescript_declaration_body<'tree>(&self, node: tree_sitter::Node<'tree>) -> Option<tree_sitter::Node<'tree>> {
		node.child_by_field_name("body").or_else(|| {
			self.named_children(node).into_iter().find(|child| {
				matches!(
					child.kind(),
					"class_body" | "interface_body" | "enum_body" | "statement_block"
				)
			})
		})
	}

	fn attach_typescript_metadata(&self, declaration: &mut Declaration, node: tree_sitter::Node<'_>, name: &str) {
		let signature = self.signature_header(node);
		declaration.visibility = if name.starts_with('#') || signature.contains("private ") {
			"private"
		} else if signature.contains("protected ") {
			"protected"
		} else if signature.contains("public ") {
			"public"
		} else {
			visibility_for_name(name)
		}
		.to_string();
		declaration.attrs.extend(
			self
				.named_children(node)
				.into_iter()
				.filter(|child| child.kind() == "decorator")
				.map(|child| self.text_of(child).trim().to_string()),
		);
		self.attach_typescript_leading_comments(declaration, node);
	}

	fn attach_typescript_leading_comments(&self, declaration: &mut Declaration, node: tree_sitter::Node<'_>) {
		let before = self.text.get(..node.start_byte()).unwrap_or_default();
		let mut docs = Vec::new();
		let mut doc_start_byte = node.start_byte();
		let mut offset = before.len();
		for line in before.lines().rev() {
			offset = offset.saturating_sub(line.len());
			let trimmed = line.trim();
			if trimmed.is_empty() {
				break;
			}
			if trimmed.starts_with('@') {
				offset = offset.saturating_sub(1);
				continue;
			}
			if trimmed.starts_with("//") || trimmed.starts_with("/*") || trimmed.starts_with('*') {
				docs.push(trimmed.to_string());
				doc_start_byte = offset;
				offset = offset.saturating_sub(1);
				continue;
			}
			break;
		}
		docs.reverse();
		declaration.docs.extend(docs);
		if !declaration.docs.is_empty() {
			declaration.doc_start_byte = doc_start_byte;
		}
	}

	fn typescript_bases(&self, node: tree_sitter::Node<'_>) -> Vec<String> {
		let mut bases = Vec::new();
		let header = self.signature_header(node);
		self.collect_typescript_bases_from_clause(&header, "extends", &mut bases);
		self.collect_typescript_bases_from_clause(&header, "implements", &mut bases);
		bases
	}

	fn collect_typescript_bases_from_clause(&self, header: &str, keyword: &str, bases: &mut Vec<String>) {
		let Some((_, rest)) = header.split_once(keyword) else {
			return;
		};
		let rest = rest
			.split(" implements ")
			.next()
			.unwrap_or(rest)
			.split('{')
			.next()
			.unwrap_or(rest);
		for base in rest.split(',') {
			let cleaned = base
				.split_whitespace()
				.next()
				.unwrap_or_default()
				.trim_matches(&['{', '}'][..])
				.to_string();
			if !cleaned.is_empty() && cleaned != keyword && !bases.contains(&cleaned) {
				bases.push(cleaned);
			}
		}
	}

	fn collect_python_imports(
		&self,
		node: tree_sitter::Node<'_>,
		imports: &mut Vec<String>,
		import_regions: &mut Vec<ImportRegion>,
	) {
		if matches!(node.kind(), "import_statement" | "import_from_statement") {
			imports.push(self.text_of(node).trim().to_string());
			import_regions.push((node.start_byte(), node.end_byte()));
		}
		for child in self.named_children(node) {
			self.collect_python_imports(child, imports, import_regions);
		}
	}

	fn collect_python_noise(&self, root: tree_sitter::Node<'_>) -> Vec<NoiseRegion> {
		let mut regions = Vec::new();
		self.collect_python_noise_into(root, &mut regions);
		regions
	}

	fn collect_python_noise_into(&self, node: tree_sitter::Node<'_>, regions: &mut Vec<NoiseRegion>) {
		if matches!(node.kind(), "comment" | "string") {
			regions.push((node.start_byte(), node.end_byte(), node.kind().to_string()));
		}
		for child in self.named_children(node) {
			self.collect_python_noise_into(child, regions);
		}
	}

	fn python_declarations_in_container(&self, container: tree_sitter::Node<'_>, owner: PythonOwner) -> Vec<Declaration> {
		let mut declarations = Vec::new();
		for child in self.named_children(container) {
			if let Some(declaration) = self.python_declaration_from_node(child, owner) {
				declarations.push(declaration);
			} else if matches!(owner, PythonOwner::Class)
				&& let Some(field) = self.python_field_declaration(child)
			{
				declarations.push(field);
			}
		}
		declarations
	}

	fn python_declaration_from_node(&self, node: tree_sitter::Node<'_>, owner: PythonOwner) -> Option<Declaration> {
		let (target, range_node, attrs) = if node.kind() == "decorated_definition" {
			let attrs = self
				.named_children(node)
				.into_iter()
				.filter(|child| child.kind() == "decorator")
				.map(|child| self.text_of(child).trim().to_string())
				.collect::<Vec<_>>();
			let target = self.named_children(node).into_iter().find(|child| {
				matches!(
					child.kind(),
					"class_definition" | "function_definition" | "async_function_definition"
				)
			})?;
			(target, node, attrs)
		} else {
			(node, node, Vec::new())
		};

		match target.kind() {
			"class_definition" => self.python_class_declaration(target, range_node, attrs),
			"function_definition" | "async_function_definition" => {
				self.python_function_declaration(target, range_node, owner, attrs)
			}
			_ => None,
		}
	}

	fn python_class_declaration(
		&self,
		node: tree_sitter::Node<'_>,
		range_node: tree_sitter::Node<'_>,
		attrs: Vec<String>,
	) -> Option<Declaration> {
		let name = self
			.field_text(node, "name")
			.or_else(|| self.first_identifier_text(node))?;
		let mut declaration = self.declaration_from_node(range_node, KIND_CLASS, name.clone(), self.signature_header(node));
		declaration.attrs = attrs;
		declaration.visibility = visibility_for_name(&name).to_string();
		declaration.bases = self.python_bases(node);
		self.attach_python_docstring(&mut declaration, node);
		if let Some(body) = node.child_by_field_name("body") {
			declaration.children = self.python_declarations_in_container(body, PythonOwner::Class);
		}
		Some(declaration)
	}

	fn python_function_declaration(
		&self,
		node: tree_sitter::Node<'_>,
		range_node: tree_sitter::Node<'_>,
		owner: PythonOwner,
		attrs: Vec<String>,
	) -> Option<Declaration> {
		let name = self
			.field_text(node, "name")
			.or_else(|| self.first_identifier_text(node))?;
		let kind = match (owner, name.as_str()) {
			(PythonOwner::Class, "__init__") => KIND_CTOR,
			(PythonOwner::Class, _) => KIND_METHOD,
			(PythonOwner::Module, _) => KIND_FUNCTION,
		};
		let mut declaration = self.declaration_from_node(range_node, kind, name.clone(), self.signature_header(node));
		declaration.attrs = attrs;
		declaration.visibility = visibility_for_name(&name).to_string();
		self.attach_python_docstring(&mut declaration, node);
		Some(declaration)
	}

	fn python_field_declaration(&self, node: tree_sitter::Node<'_>) -> Option<Declaration> {
		let assignment = self.python_assignment_node(node)?;
		let left = assignment
			.child_by_field_name("left")
			.or_else(|| self.named_children(assignment).into_iter().next())?;
		let name = clean_identifier(self.text_of(left).split('.').next_back().unwrap_or_default());
		if name.is_empty() {
			return None;
		}
		let mut declaration =
			self.declaration_from_node(assignment, KIND_FIELD, name.clone(), self.signature_header(assignment));
		declaration.visibility = visibility_for_name(&name).to_string();
		Some(declaration)
	}

	fn python_assignment_node<'tree>(&self, node: tree_sitter::Node<'tree>) -> Option<tree_sitter::Node<'tree>> {
		if matches!(node.kind(), "assignment" | "annotated_assignment") {
			return Some(node);
		}
		self
			.named_children(node)
			.into_iter()
			.find(|child| matches!(child.kind(), "assignment" | "annotated_assignment"))
	}

	fn python_bases(&self, node: tree_sitter::Node<'_>) -> Vec<String> {
		node
			.child_by_field_name("superclasses")
			.or_else(|| {
				self
					.named_children(node)
					.into_iter()
					.find(|child| child.kind() == "argument_list")
			})
			.map(|child| {
				self
					.text_of(child)
					.trim_matches(&['(', ')'][..])
					.split(',')
					.map(|base| base.trim().to_string())
					.filter(|base| !base.is_empty())
					.collect()
			})
			.unwrap_or_default()
	}

	fn attach_python_docstring(&self, declaration: &mut Declaration, node: tree_sitter::Node<'_>) {
		let Some(body) = node.child_by_field_name("body") else {
			return;
		};
		for child in self.named_children(body) {
			if child.kind() == "comment" {
				continue;
			}
			if let Some(doc) = self.python_docstring_literal(child) {
				declaration.docs_inside = true;
				declaration.docs.push(format!("<docstring: {doc}>"));
			}
			break;
		}
	}

	fn python_docstring_literal(&self, node: tree_sitter::Node<'_>) -> Option<String> {
		if node.kind() != "expression_statement" {
			return None;
		}
		self
			.named_children(node)
			.into_iter()
			.next()
			.filter(|child| child.kind() == "string")
			.map(|child| clean_python_string(self.text_of(child)))
	}
}

fn has_useful_declarations(declarations: &[Declaration]) -> bool {
	declarations
		.iter()
		.any(|declaration| !declaration.name.is_empty() || has_useful_declarations(&declaration.children))
}

fn clean_identifier(text: &str) -> String {
	text
		.trim()
		.trim_start_matches("r#")
		.trim_matches(&['`', '\'', '"'][..])
		.to_string()
}

fn clean_python_string(text: &str) -> String {
	text
		.trim()
		.trim_start_matches(&['r', 'R', 'u', 'U', 'b', 'B', 'f', 'F'][..])
		.trim_matches(&['"', '\''][..])
		.trim()
		.to_string()
}

fn visibility_for_name(name: &str) -> &'static str {
	if name.starts_with('_') && !(name.starts_with("__") && name.ends_with("__")) {
		"private"
	} else {
		""
	}
}

fn attach_python_doc(d: &mut Declaration, lines: &[&str], body_start: usize) {
	if let Some(line) = lines.get(body_start) {
		let t = line.trim();
		if t.starts_with("\"\"\"") || t.starts_with("'''") {
			d.docs_inside = true;
			d.docs.push(format!(
				"<docstring: {}>",
				t.trim_matches('\"').trim_matches('\'').trim(),
			));
		}
	}
}

fn python_block_end(lines: &[&str], start_idx: usize, indent: usize) -> usize {
	let mut end = start_idx + 1;
	for (i, line) in lines.iter().enumerate().skip(start_idx + 1) {
		if line.trim().is_empty() {
			continue;
		}
		let cur = line.chars().take_while(|c| c.is_whitespace()).count();
		if cur <= indent {
			break;
		}
		end = i + 1;
	}
	end
}

fn markdown_heading_end(lines: &[&str], start_idx: usize, depth: usize) -> usize {
	let re = Regex::new(r"^(#{1,6})\s+").unwrap();
	for (i, line) in lines.iter().enumerate().skip(start_idx + 1) {
		if re.captures(line).is_some_and(|c| c[1].len() <= depth) {
			return i;
		}
	}
	lines.len()
}

fn nest_by_indent(mut flat: Vec<IndentedDeclaration>) -> Vec<Declaration> {
	fn attach(parent: &mut Declaration, indent: usize, rest: &mut Vec<IndentedDeclaration>) {
		let mut i = 0;
		while i < rest.len() {
			if rest[i].0 > indent {
				let (child_indent, mut child) = rest.remove(i);
				attach(&mut child, child_indent, rest);
				parent.children.push(child);
			} else {
				i += 1;
			}
		}
	}

	let mut roots = Vec::new();
	while !flat.is_empty() {
		let (indent, mut d) = flat.remove(0);
		attach(&mut d, indent, &mut flat);
		roots.push(d);
	}
	roots
}

fn kind_for_keyword(kw: &str, sig: &str) -> &'static str {
	let norm = kw.split_whitespace().last().unwrap_or(kw);
	match norm {
		"class" | "object" | "extension" => KIND_CLASS,
		"struct" => KIND_STRUCT,
		"interface" | "protocol" | "trait" => KIND_INTERFACE,
		"record" => KIND_RECORD,
		"enum" => KIND_ENUM,
		"namespace" | "package" | "impl" => KIND_NAMESPACE,
		"let" | "var" | "const" if !sig.contains("=>") => KIND_FIELD,
		_ => KIND_FUNCTION,
	}
}

fn line_offsets(src: &[u8]) -> Vec<usize> {
	let mut out = vec![0];
	for (i, b) in src.iter().enumerate() {
		if *b == b'\n' {
			out.push(i + 1);
		}
	}
	out
}

fn byte_to_line(offsets: &[usize], pos: usize) -> usize {
	match offsets.binary_search(&pos) {
		Ok(i) => i + 1,
		Err(i) => i,
	}
}

fn find_matching_brace(text: &str, open: usize) -> Option<usize> {
	let bytes = text.as_bytes();
	if bytes.get(open) != Some(&b'{') {
		return None;
	}
	let mut depth = 0usize;
	for (i, b) in bytes.iter().enumerate().skip(open) {
		if *b == b'{' {
			depth += 1;
		}
		if *b == b'}' {
			depth = depth.saturating_sub(1);
			if depth == 0 {
				return Some(i + 1);
			}
		}
	}
	Some(text.len())
}

fn selector_name(sig: &str) -> String {
	selector_tokens(sig)
		.into_iter()
		.next()
		.unwrap_or_else(|| sig.trim().to_string())
}

fn selector_tokens(sig: &str) -> Vec<String> {
	let re = Regex::new(r"[#.][A-Za-z_][\w-]*|[A-Za-z][\w-]*|\[[^\]]+\]").unwrap();
	re.find_iter(sig).map(|m| m.as_str().to_string()).collect()
}

fn html_selector(tag: &str, attrs: &str) -> String {
	let id_re = Regex::new(r#"id\s*=\s*['\"]([^'\"]+)['\"]"#).unwrap();
	let class_re = Regex::new(r#"class\s*=\s*['\"]([^'\"]+)['\"]"#).unwrap();
	let mut out = tag.to_string();
	if let Some(c) = id_re.captures(attrs) {
		out.push('#');
		out.push_str(&c[1]);
	}
	if let Some(c) = class_re.captures(attrs) {
		for class in c[1].split_whitespace().take(3) {
			out.push('.');
			out.push_str(class);
		}
	}
	out
}
