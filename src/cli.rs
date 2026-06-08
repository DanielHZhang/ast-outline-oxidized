use crate::COMPAT_VERSION;
use crate::adapters::AdapterRegistry;
use crate::core::*;
use crate::grep::{GrepEngine, GrepOptions};
use crate::json_output::JsonOutput;
use crate::prompts::{AGENT_PROMPT, HelpText, SETUP_PROMPT};
use crate::render::Renderer;
use crate::walk::FileCollector;
use glob::glob;
use std::collections::HashSet;
use std::path::PathBuf;

pub struct Cli;

impl Cli {
  pub fn run_from_env() -> i32 {
    Self::run(std::env::args().skip(1).collect())
  }

  pub fn run(mut args: Vec<String>) -> i32 {
    if args.is_empty() {
      println!("{}", HelpText::general());
      return 0;
    }
    if args[0] == "--version" || args[0] == "-V" || args[0] == "version" {
      println!("ast-outline {COMPAT_VERSION}");
      println!("author: Dmitrii Zaitsev <zayceffdev@gmail.com>");
      println!("homepage: https://github.com/ast-outline/ast-outline");
      println!("license: Apache-2.0");
      return 0;
    }
    let command = match args[0].as_str() {
      "outline" | "show" | "digest" | "grep" | "prompt" | "setup-prompt" | "help" => args.remove(0),
      _ => "outline".to_string(),
    };
    match command.as_str() {
      "prompt" => {
        print!("{AGENT_PROMPT}");
        0
      }
      "setup-prompt" => {
        print!("{SETUP_PROMPT}");
        0
      }
      "help" => {
        println!("{}", HelpText::topic(args.first().map(String::as_str)));
        0
      }
      "show" => Self::cmd_show(args),
      "digest" => Self::cmd_digest(args),
      "grep" => Self::cmd_grep(args),
      _ => Self::cmd_outline(args),
    }
  }

  fn cmd_outline(args: Vec<String>) -> i32 {
    let parsed = OutlineArgs::parse(args);
    if parsed.paths.is_empty() {
      return note_or_json(
        "outline",
        parsed.json,
        "no paths provided",
        Some("try `ast-outline help outline`"),
      );
    }
    let collector = FileCollector::new(parsed.glob.clone(), parsed.no_ignore, parsed.exclude.clone());
    let collected = collector.collect(&parsed.paths);
    let notes = ignore_notes(&collected);
    let results = parse_many(&collected.files);
    if parsed.json {
      println!("{}", JsonOutput::outline(&results, &parsed.opts, &notes));
    } else {
      for note in &notes {
        println!("# note: {note}");
      }
      if results.is_empty() {
        println!("# note: no supported files found");
        return 0;
      }
      for (idx, result) in results.iter().enumerate() {
        if idx > 0 {
          println!();
        }
        println!("{}", Renderer::render_outline(result, &parsed.opts));
      }
    }
    0
  }

  fn cmd_digest(args: Vec<String>) -> i32 {
    let parsed = DigestArgs::parse(args);
    if parsed.paths.is_empty() {
      return note_or_json(
        "digest",
        parsed.json,
        "no paths provided",
        Some("try `ast-outline help digest`"),
      );
    }
    let collector = FileCollector::new(None, parsed.no_ignore, parsed.exclude.clone());
    let collected = collector.collect(&parsed.paths);
    let notes = ignore_notes(&collected);
    let results = parse_many(&collected.files);
    if parsed.json {
      println!("{}", JsonOutput::digest(&results, &parsed.opts, &notes));
    } else {
      for note in &notes {
        println!("# note: {note}");
      }
      print!("{}", Renderer::render_digest(&results, &parsed.opts, None));
    }
    0
  }

  fn cmd_show(args: Vec<String>) -> i32 {
    let parsed = ShowArgs::parse(args);
    if parsed.target.is_none() || parsed.symbols.is_empty() {
      return note_or_json(
        "show",
        parsed.json,
        "usage: ast-outline show <file|dir|glob> <symbols...>",
        None,
      );
    }
    let target = parsed.target.unwrap();
    let files = if contains_glob(&target) {
      glob(&target)
        .ok()
        .into_iter()
        .flat_map(|g| g.filter_map(Result::ok))
        .filter(|p| p.is_file() && AdapterRegistry::get(p).is_some())
        .collect::<Vec<_>>()
    } else {
      let path = PathBuf::from(&target);
      if path.is_dir() {
        FileCollector::new(None, parsed.no_ignore, parsed.exclude.clone())
          .collect(&[path])
          .files
      } else {
        vec![path]
      }
    };
    if files.is_empty() {
      return note_or_json("show", parsed.json, "no supported files found", None);
    }
    let results = parse_many(&files);
    let is_multi = files.len() > 1 || contains_glob(&target) || PathBuf::from(&target).is_dir();
    if is_multi {
      let mut query_results = Vec::new();
      let mut notes = Vec::new();
      for symbol in &parsed.symbols {
        let mut matches = Vec::new();
        for r in &results {
          for m in Core::find_symbols(r, symbol) {
            matches.push((r.path.clone(), m));
          }
        }
        if matches.is_empty() {
          notes.push(format!("symbol not found: {symbol}"));
        } else if matches.len() == 1 {
          notes.push(format!(
            "found '{}' ({}) in {}",
            symbol,
            matches[0].1.kind,
            matches[0].0.display(),
          ));
        } else {
          notes.push(format!(
            "{} definitions of '{}' — re-run show with one candidate file",
            matches.len(),
            symbol,
          ));
        }
        query_results.push((symbol.clone(), matches));
      }
      if parsed.json {
        let directory = if PathBuf::from(&target).is_dir() {
          target.as_str()
        } else {
          ""
        };
        let glob_pat = if contains_glob(&target) { target.as_str() } else { "" };
        println!(
          "{}",
          JsonOutput::show_dir(directory, glob_pat, &query_results, &parsed.view, parsed.no_doc, &notes,),
        );
      } else {
        for note in &notes {
          println!("# note: {note}");
        }
        for (_query, matches) in query_results {
          if matches.len() == 1 {
            print!(
              "{}",
              Renderer::render_show(&matches[0].0, &[matches[0].1.clone()], &parsed.view, parsed.no_doc,),
            );
          } else if matches.len() > 1 {
            println!(
              "# candidates: {}",
              matches
                .iter()
                .map(|(p, m)| format!("{}:{} ({})", p.display(), m.start_line, m.kind,))
                .collect::<Vec<_>>()
                .join(", "),
            );
          }
        }
      }
    } else {
      let result = &results[0];
      let mut query_results = Vec::new();
      for symbol in &parsed.symbols {
        query_results.push((symbol.clone(), Core::find_symbols(result, symbol)));
      }
      if parsed.json {
        println!(
          "{}",
          JsonOutput::show(&target, &query_results, &parsed.view, parsed.no_doc, &[],),
        );
      } else {
        for (_query, matches) in query_results {
          if matches.is_empty() {
            println!("# note: symbol not found");
          } else {
            print!(
              "{}",
              Renderer::render_show(&result.path, &matches, &parsed.view, parsed.no_doc,),
            );
          }
        }
      }
    }
    0
  }

  fn cmd_grep(args: Vec<String>) -> i32 {
    let parsed = GrepArgs::parse(args);
    if parsed.patterns.is_empty() || parsed.paths.is_empty() {
      return note_or_json(
        "grep",
        parsed.json,
        "usage: ast-outline grep <pattern> <paths...>",
        None,
      );
    }
    let collector = FileCollector::new(None, parsed.no_ignore, parsed.exclude.clone());
    let collected = collector.collect(&parsed.paths);
    let notes = ignore_notes(&collected);
    let results = parse_many(&collected.files);
    let file_results: Vec<_> = results.iter().map(|r| GrepEngine::run(r, &parsed.opts)).collect();
    if parsed.json {
      println!("{}", JsonOutput::grep(&file_results, &notes));
    } else {
      for note in &notes {
        println!("# note: {note}");
      }
      print!("{}", GrepEngine::render(&file_results, &parsed.opts));
    }
    0
  }
}

fn parse_many(files: &[PathBuf]) -> Vec<ParseResult> {
  files
    .iter()
    .filter_map(|p| match AdapterRegistry::parse_file(p) {
      Ok(r) => Some(r),
      Err(e) => {
        eprintln!("# warning: {e}");
        None
      }
    })
    .collect()
}

fn ignore_notes(collected: &crate::walk::CollectResult) -> Vec<String> {
  if collected.ignored_dirs == 0 && collected.ignored_dir_names.is_empty() {
    return Vec::new();
  }
  let names = if collected.ignored_dir_names.is_empty() {
    String::new()
  } else {
    format!(" ({})", collected.ignored_dir_names.join(", "))
  };
  vec![format!(
    "ignored {} directories{}; use --no-ignore or --exclude to adjust",
    collected.ignored_dirs, names,
  )]
}

fn note_or_json(command: &str, json: bool, note: &str, hint: Option<&str>) -> i32 {
  if json {
    println!("{}", JsonOutput::error(command, &[note.to_string()], hint));
  } else {
    println!("# note: {note}");
    if let Some(h) = hint {
      println!("# hint: {h}");
    }
  }
  0
}

fn contains_glob(s: &str) -> bool {
  s.contains('*') || s.contains('?') || s.contains('[')
}

#[derive(Default)]
struct OutlineArgs {
  paths: Vec<PathBuf>,
  opts: OutlineOptions,
  glob: Option<String>,
  no_ignore: bool,
  exclude: Vec<String>,
  json: bool,
}

impl OutlineArgs {
  fn parse(args: Vec<String>) -> Self {
    let mut out = Self {
      opts: OutlineOptions::default(),
      ..Self::default()
    };
    let mut i = 0;
    while i < args.len() {
      match args[i].as_str() {
        "--no-private" => out.opts.include_private = false,
        "--no-fields" => out.opts.include_fields = false,
        "--no-docs" => out.opts.include_docs = false,
        "--no-attrs" => out.opts.include_attrs = false,
        "--no-lines" => out.opts.include_line_numbers = false,
        "--imports" => out.opts.show_imports = true,
        "--no-ignore" => out.no_ignore = true,
        "--json" => out.json = true,
        "--glob" => {
          i += 1;
          out.glob = args.get(i).cloned();
        }
        "--exclude" => {
          i += 1;
          if let Some(v) = args.get(i) {
            out.exclude.push(v.clone());
          }
        }
        flag if flag.starts_with("--glob=") => out.glob = Some(flag[7..].to_string()),
        flag if flag.starts_with("--exclude=") => out.exclude.push(flag[10..].to_string()),
        other if other.starts_with('-') => {}
        other => out.paths.push(PathBuf::from(other)),
      }
      i += 1;
    }
    out
  }
}

#[derive(Default)]
struct DigestArgs {
  paths: Vec<PathBuf>,
  opts: DigestOptions,
  no_ignore: bool,
  exclude: Vec<String>,
  json: bool,
}

impl DigestArgs {
  fn parse(args: Vec<String>) -> Self {
    let mut out = Self {
      opts: DigestOptions::default(),
      ..Self::default()
    };
    let mut i = 0;
    while i < args.len() {
      match args[i].as_str() {
        "--include-private" => out.opts.include_private = true,
        "--include-fields" => out.opts.include_fields = true,
        "--imports" => out.opts.show_imports = true,
        "--oneline" => out.opts.format = "names".to_string(),
        "--no-ignore" => out.no_ignore = true,
        "--json" => out.json = true,
        "--format" => {
          i += 1;
          if let Some(v) = args.get(i) {
            apply_format(&mut out.opts, v);
          }
        }
        "--max-members" => {
          i += 1;
          if let Some(v) = args.get(i).and_then(|s| s.parse().ok()) {
            out.opts.max_members_per_type = v;
          }
        }
        "--exclude" => {
          i += 1;
          if let Some(v) = args.get(i) {
            out.exclude.push(v.clone());
          }
        }
        flag if flag.starts_with("--format=") => apply_format(&mut out.opts, &flag[9..]),
        flag if flag.starts_with("--max-members=") => {
          if let Ok(v) = flag[14..].parse() {
            out.opts.max_members_per_type = v;
          }
        }
        flag if flag.starts_with("--exclude=") => out.exclude.push(flag[10..].to_string()),
        other if other.starts_with('-') => {}
        other => out.paths.push(PathBuf::from(other)),
      }
      i += 1;
    }
    out
  }
}

fn apply_format(opts: &mut DigestOptions, value: &str) {
  opts.format = value.to_string();
  if value == "wide" {
    opts.include_private = true;
    opts.include_fields = true;
    opts.max_members_per_type = 200;
  }
}

#[derive(Default)]
struct ShowArgs {
  target: Option<String>,
  symbols: Vec<String>,
  view: String,
  no_doc: bool,
  no_ignore: bool,
  exclude: Vec<String>,
  json: bool,
}

impl ShowArgs {
  fn parse(args: Vec<String>) -> Self {
    let mut out = Self {
      view: "full".to_string(),
      ..Self::default()
    };
    let mut i = 0;
    while i < args.len() {
      match args[i].as_str() {
        "--no-doc" => out.no_doc = true,
        "--signature" => out.view = "signature".to_string(),
        "--full" => out.view = "full".to_string(),
        "--no-ignore" => out.no_ignore = true,
        "--json" => out.json = true,
        "--view" => {
          i += 1;
          if let Some(v) = args.get(i) {
            out.view = v.clone();
          }
        }
        "--exclude" => {
          i += 1;
          if let Some(v) = args.get(i) {
            out.exclude.push(v.clone());
          }
        }
        flag if flag.starts_with("--view=") => out.view = flag[7..].to_string(),
        flag if flag.starts_with("--exclude=") => out.exclude.push(flag[10..].to_string()),
        other if other.starts_with('-') => {}
        other => {
          if out.target.is_none() {
            out.target = Some(other.to_string());
          } else {
            out.symbols.push(other.to_string());
          }
        }
      }
      i += 1;
    }
    out
  }
}

struct GrepArgs {
  paths: Vec<PathBuf>,
  patterns: Vec<String>,
  opts: GrepOptions,
  no_ignore: bool,
  exclude: Vec<String>,
  json: bool,
}

impl GrepArgs {
  fn parse(args: Vec<String>) -> Self {
    let mut paths = Vec::new();
    let mut patterns = Vec::new();
    let mut regex = false;
    let mut case_insensitive = false;
    let mut word = false;
    let mut include_noise = false;
    let mut max_count = None;
    let mut kind_filter: Option<HashSet<String>> = None;
    let mut files_with_matches = false;
    let mut count = false;
    let mut no_ignore = false;
    let mut exclude = Vec::new();
    let mut json = false;
    let mut i = 0;
    while i < args.len() {
      match args[i].as_str() {
        "-e" | "--expression" => {
          i += 1;
          if let Some(v) = args.get(i) {
            patterns.push(v.clone());
          }
        }
        "--regex" => regex = true,
        "-i" | "--case-insensitive" => case_insensitive = true,
        "-w" | "--word" => word = true,
        "--include-noise" => include_noise = true,
        "-l" | "--files-with-matches" => files_with_matches = true,
        "-c" | "--count" => count = true,
        "--no-ignore" => no_ignore = true,
        "--json" => json = true,
        "-m" | "--max-count" => {
          i += 1;
          max_count = args.get(i).and_then(|s| s.parse().ok());
        }
        "--kind" => {
          i += 1;
          add_kinds(&mut kind_filter, args.get(i).map(String::as_str).unwrap_or(""));
        }
        "--exclude" => {
          i += 1;
          if let Some(v) = args.get(i) {
            exclude.push(v.clone());
          }
        }
        flag if flag.starts_with("--kind=") => add_kinds(&mut kind_filter, &flag[7..]),
        flag if flag.starts_with("--exclude=") => exclude.push(flag[10..].to_string()),
        flag if flag.starts_with("-m") && flag.len() > 2 => {
          max_count = flag[2..].parse().ok();
        }
        other if other.starts_with('-') => {}
        other => {
          if patterns.is_empty() {
            patterns.push(other.to_string());
          } else {
            paths.push(PathBuf::from(other));
          }
        }
      }
      i += 1;
    }
    if kind_filter
      .as_ref()
      .map(|s| s.contains("comment") || s.contains("string"))
      .unwrap_or(false)
    {
      include_noise = true;
    }
    let opts = GrepOptions {
      patterns: patterns.clone(),
      regex,
      case_insensitive,
      word,
      include_noise,
      max_count,
      kind_filter,
      files_with_matches,
      count,
    };
    Self {
      paths,
      patterns,
      opts,
      no_ignore,
      exclude,
      json,
    }
  }
}

fn add_kinds(filter: &mut Option<HashSet<String>>, value: &str) {
  let set = filter.get_or_insert_with(HashSet::new);
  for k in value.split(',').map(str::trim).filter(|s| !s.is_empty()) {
    set.insert(k.to_string());
  }
}
