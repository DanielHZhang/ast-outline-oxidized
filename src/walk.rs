use crate::adapters::AdapterRegistry;
use globset::{Glob, GlobSet, GlobSetBuilder};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use walkdir::{DirEntry, WalkDir};

#[derive(Clone, Debug, Default)]
pub struct CollectResult {
  pub files: Vec<PathBuf>,
  pub ignored_dirs: usize,
  pub ignored_dir_names: Vec<String>,
}

pub struct FileCollector {
  glob: Option<String>,
  no_ignore: bool,
  excludes: IgnoreRules,
}

impl FileCollector {
  pub fn new(glob: Option<String>, no_ignore: bool, exclude: Vec<String>) -> Self {
    Self {
      glob,
      no_ignore,
      excludes: IgnoreRules::new(exclude),
    }
  }

  pub fn collect(&self, paths: &[PathBuf]) -> CollectResult {
    let mut result = CollectResult::default();
    let mut ignored_names = BTreeSet::new();
    for input in paths {
      if input.is_file() {
        if self.supported(input) {
          result.files.push(input.clone());
        }
        continue;
      }
      if !input.is_dir() {
        continue;
      }
      let root = project_root(input);
      let automatic = if self.no_ignore {
        IgnoreRules::empty()
      } else {
        IgnoreRules::from_root(&root)
      };
      let walker = WalkDir::new(input).into_iter().filter_entry(|entry| {
        if entry.depth() == 0 {
          return true;
        }
        let is_dir = entry.file_type().is_dir();
        if is_dir && (automatic.matches(entry.path(), &root, true) || self.excludes.matches(entry.path(), &root, true))
        {
          return false;
        }
        true
      });
      for entry in walker.filter_map(Result::ok) {
        if entry.depth() == 0 {
          continue;
        }
        let path = entry.path();
        if entry.file_type().is_dir() {
          if automatic.matches(path, &root, true) || self.excludes.matches(path, &root, true) {
            result.ignored_dirs += 1;
            ignored_names.insert(entry.file_name().to_string_lossy().to_string());
          }
          continue;
        }
        if !self.supported(path) {
          continue;
        }
        if automatic.matches(path, &root, false) || self.excludes.matches(path, &root, false) {
          continue;
        }
        result.files.push(path.to_path_buf());
      }
    }
    result.files.sort();
    result.files.dedup();
    result.ignored_dir_names = ignored_names.into_iter().collect();
    result
  }

  fn supported(&self, path: &Path) -> bool {
    if let Some(glob) = &self.glob {
      return path.to_string_lossy().contains(glob.trim_matches('*'))
        || path
          .file_name()
          .map(|n| n.to_string_lossy().contains(glob.trim_matches('*')))
          .unwrap_or(false);
    }
    AdapterRegistry::get(path).is_some()
  }
}

#[derive(Clone, Debug, Default)]
struct IgnoreRules {
  rules: Vec<(bool, GlobSet)>,
}

impl IgnoreRules {
  fn empty() -> Self {
    Self { rules: Vec::new() }
  }

  fn new(patterns: Vec<String>) -> Self {
    Self {
      rules: build_rules(patterns),
    }
  }

  fn from_root(root: &Path) -> Self {
    let mut patterns = vec![
      ".git/",
      ".svn/",
      ".hg/",
      "node_modules/",
      "__pycache__/",
      ".venv/",
      "venv/",
      ".tox/",
      ".mypy_cache/",
      ".pytest_cache/",
      ".ruff_cache/",
      ".eggs/",
      "*.egg-info/",
      ".gradle/",
      ".idea/",
      ".vs/",
      ".vscode/",
      ".cursor/",
      ".zed/",
      ".fleet/",
      "__snapshots__/",
      ".husky/",
      ".next/",
      ".nuxt/",
      ".svelte-kit/",
      ".turbo/",
      ".parcel-cache/",
      ".vite/",
      ".terraform/",
      "*.min.js",
      "*.min.mjs",
      "*.min.cjs",
      "*.min.css",
      "*.min.html",
      "*.map",
    ]
    .into_iter()
    .map(String::from)
    .collect::<Vec<_>>();
    for name in [".gitignore", ".ignore"] {
      let file = root.join(name);
      if let Ok(text) = std::fs::read_to_string(file) {
        patterns.extend(
          text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(String::from),
        );
      }
    }
    Self {
      rules: build_rules(patterns),
    }
  }

  fn matches(&self, path: &Path, root: &Path, is_dir: bool) -> bool {
    let rel = path
      .strip_prefix(root)
      .unwrap_or(path)
      .to_string_lossy()
      .replace(std::path::MAIN_SEPARATOR, "/");
    let candidate = if is_dir { format!("{rel}/") } else { rel };
    let mut ignored = false;
    for (negated, set) in &self.rules {
      if set.is_match(&candidate) || path.file_name().map(|n| set.is_match(Path::new(n))).unwrap_or(false) {
        ignored = !*negated;
      }
    }
    ignored
  }
}

fn build_rules(patterns: Vec<String>) -> Vec<(bool, GlobSet)> {
  let mut out = Vec::new();
  for raw in patterns {
    let raw = raw.trim();
    if raw.is_empty() || raw.starts_with('#') {
      continue;
    }
    let (negated, body) = raw.strip_prefix('!').map(|s| (true, s)).unwrap_or((false, raw));
    let variants = pattern_variants(body);
    let mut builder = GlobSetBuilder::new();
    for pat in variants {
      if let Ok(glob) = Glob::new(&pat) {
        builder.add(glob);
      }
    }
    if let Ok(set) = builder.build() {
      out.push((negated, set));
    }
  }
  out
}

fn pattern_variants(pattern: &str) -> Vec<String> {
  let p = pattern.trim_start_matches('/');
  if p.ends_with('/') {
    let d = p.trim_end_matches('/');
    vec![
      format!("{d}/"),
      format!("**/{d}/"),
      format!("{d}/**"),
      format!("**/{d}/**"),
    ]
  } else if p.contains('/') {
    vec![p.to_string(), format!("{p}/**")]
  } else {
    vec![p.to_string(), format!("**/{p}"), format!("**/{p}/**")]
  }
}

fn project_root(start: &Path) -> PathBuf {
  let mut cur = start.canonicalize().unwrap_or_else(|_| start.to_path_buf());
  loop {
    if cur.join(".git").exists() {
      return cur;
    }
    if !cur.pop() {
      return start.to_path_buf();
    }
  }
}

#[allow(dead_code)]
fn is_hidden_dir(entry: &DirEntry) -> bool {
  entry.file_type().is_dir() && entry.file_name().to_string_lossy().starts_with('.')
}
