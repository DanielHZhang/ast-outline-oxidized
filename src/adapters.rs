use crate::core::*;
use std::path::Path;

mod brace;
mod cpp;
mod csharp;
mod css;
mod go;
mod html;
mod java;
mod kotlin;
mod lua;
mod markdown;
mod php;
mod python;
mod ruby;
mod rust;
mod scala;
mod scss;
mod shared;
mod sql;
mod swift;
mod typescript;
mod yaml;

use shared::*;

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
    Ok(Self::parse_source(path, spec.language, source))
  }

  fn parse_source(path: &Path, language: &'static str, source: Vec<u8>) -> ParseResult {
    let text = String::from_utf8_lossy(&source).into_owned();
    let line_count = text.lines().count().max(if text.is_empty() { 0 } else { 1 });
    let (parts, error_count, conditional_imports_count) = match language {
      "csharp" => (csharp::parse(&text), 0, 0),
      "cpp" => (cpp::parse(&text), 0, 0),
      "python" => python::parse(&text),
      "rust" => rust::parse(&text),
      "typescript" => typescript::parse(path, &text),
      "markdown" => (markdown::parse(&text), 0, 0),
      "yaml" => (yaml::parse(&text), 0, 0),
      "css" => (css::parse(&text), 0, 0),
      "scss" => (scss::parse(&text), 0, 0),
      "html" => (html::parse(&text), 0, 0),
      "sql" => (sql::parse(&text), 0, 0),
      "ruby" => (ruby::parse(&text), 0, 0),
      "lua" => (lua::parse(&text), 0, 0),
      "java" => (java::parse(&text), 0, 0),
      "kotlin" => (kotlin::parse(&text), 0, 0),
      "scala" => (scala::parse(&text), 0, 0),
      "go" => (go::parse(&text), 0, 0),
      "php" => (php::parse(&text), 0, 0),
      "swift" => (swift::parse(&text), 0, 0),
      _ => (brace::parse(&text), 0, 0),
    };
    let (declarations, imports, noise_regions, import_regions) = parts;
    ParseResult {
      path: path.to_path_buf(),
      language: language.to_string(),
      source,
      line_count,
      declarations,
      error_count,
      imports,
      conditional_imports_count,
      noise_regions,
      import_regions,
    }
  }
}
