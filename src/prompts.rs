pub const AGENT_PROMPT: &str = r#"## Code exploration — prefer `ast-outline` over full reads

For `.cs`, `.cpp`, `.cc`, `.cxx`, `.h`, `.hpp`, `.hh`, `.py`, `.pyi`,
`.ts`, `.tsx`, `.js`, `.jsx`, `.java`, `.kt`, `.kts`, `.scala`, `.sc`,
`.go`, `.rs`, `.php`, `.phtml`, `.rb`, `.rake`, `.gemspec`, `.lua`,
`.swift`, `.css`, `.scss`, `.sql`, `.html`, `.htm`, `.md`, and
`.yaml`/`.yml` files, read structure with `ast-outline` before opening
full contents.

Pick the smallest of these that answers your question — they're a
broad-to-narrow menu, not a sequence; skip straight to `show` when
you already know the symbol:

1. **Unfamiliar directory** — `ast-outline digest <paths…>`: one-page map
   of every file's types and public methods. Each file is tagged with a
   size label — `[tiny]` / `[medium]` / `[large]` / `[huge]` — plus
   `[broken]` when parse errors may have left the outline partial.
   `[huge]` files (≥100k tokens) collapse to header-only in the digest;
   call `ast-outline outline <path>` on them when you need full structure.
   Tune density with `--format=names|compact|default|wide` (alias
   `--oneline`=`names`) — `wide` adds private members and fields.

2. **File-level shape** — `ast-outline <paths…>`: signatures with line
   ranges, no bodies (2–10× smaller than a full read on non-trivial
   files). A `# WARNING: N parse errors` line in the header means the
   outline is partial — read the source for the affected region.

3. **One method, type, markdown heading, or yaml key** —
   `ast-outline show <file> <Symbol>`. Suffix matching: `TakeDamage`
   for one method; `User` for an entire type — class, struct, interface,
   trait, enum (whole body, useful when a file holds several types);
   `Player.TakeDamage` when ambiguous. Multiple at once:
   `ast-outline show Player.cs TakeDamage Heal Die`.
   Add `--signature` to `show` to return header only (docs + attrs +
   signature, no body).

4. **Where a symbol appears** —
   `ast-outline grep <pattern> <paths…>`: matches grouped by enclosing
   class/function. Definitions are tagged `[def]`, imports `[import]`;
   calls and refs carry no tag. Use `--kind def|call|ref|import`,
   repeatable `-e`, and POSIX `-w`, `-l`, `-c`, `-m N` as needed.

`outline` and `digest` accept multiple paths in one call (files and
directories, mixed languages OK). Type headers in both renderers carry
inheritance as `: Base, Trait`, so class hierarchy shape is visible.

Narrow the walk with repeatable `--exclude <glob>` (`.gitignore` syntax,
anchored at the project root). `!pattern` negates; `.gitignore` is still
honored by default — `--exclude` adds to it.

When you need to know what a file pulls in, add `--imports` to `outline`
or `digest`. The file header gets an `imports:` line listing native
`import` / `use` / `using` statements. A trailing `[+ N conditional
includes]` means more dependencies live inside conditional bodies.

Fall back to a full read only when you need context beyond the body
`show` returned. `ast-outline help` for flags.
"#;

pub const SETUP_PROMPT: &str = r#"## Integrating ast-outline into this project

You are wiring ast-outline into the current repo's agent context at the
user's request. The setup is safe to re-run: every inserted block should
be wrapped in `<!-- ast-outline:start -->` / `<!-- ast-outline:end -->`
markers so re-runs replace in place rather than duplicating.

### Step 1 — Make sure ast-outline is available

Run `ast-outline --version`. If it is missing, recommend `uv tool install
ast-outline`, `pipx install ast-outline`, or `pip install ast-outline`
depending on the user's environment. Do not install or upgrade without
explicit user approval.

### Step 2 — Persistent-context file

Run `ast-outline prompt` and write the fresh canonical snippet to the
chosen project context file (usually `./AGENTS.md`) inside markers:

<!-- ast-outline:start -->
{fresh canonical from ast-outline prompt}
<!-- ast-outline:end -->

If markers already exist and content differs, show a diff summary and ask
whether to replace, keep, or inspect the full diff. Never replace a
customized block silently.

### Step 3 — Patch existing exploration subagents

Look for `.claude/agents/*.md`, `.codex/agents/*.md`, and
`.gemini/agents/*.md` (project-local and global). For each exploration
subagent, ask before inserting a marker-wrapped ast-outline tooling note.
Do not patch built-in subagents.

### Step 4 — Confirm

Report the installed version, files written or updated, subagents patched,
and anything skipped with the reason. In headless mode, run only the
read-only version check and project-local AGENTS.md update; skip optional
install, upgrade, scope, import, and subagent decisions.
"#;

pub struct HelpText;

impl HelpText {
  pub fn general() -> String {
    format!(
      "ast-outline — structural outline for source files\n\nCOMMANDS\n    ast-outline outline <paths...>\n    ast-outline show <file|dir|glob> <symbols...>\n    ast-outline digest <paths...>\n    ast-outline grep <pattern> <paths...>\n    ast-outline prompt\n    ast-outline setup-prompt\n    ast-outline --version\n    ast-outline help [topic]\n\nSUPPORTED LANGUAGES\n{}\n",
      Self::languages_table()
    )
  }

  pub fn topic(topic: Option<&str>) -> String {
    match topic.unwrap_or("") {
            "outline" => "ast-outline outline — structural overview of source files\n\nUSAGE\n    ast-outline outline <paths...> [--no-private --no-fields --no-docs --no-attrs --no-lines --imports --glob PATTERN --exclude GLOB --no-ignore --json]\n".to_string(),
            "show" => "ast-outline show — extract source of one or more symbols\n\nUSAGE\n    ast-outline show <file|dir|glob> <symbols...> [--no-doc] [--signature | --full] [--json]\n".to_string(),
            "digest" => "ast-outline digest — compact public-API map of a directory\n\nUSAGE\n    ast-outline digest <paths...> [--format names|compact|default|wide --oneline --include-private --include-fields --max-members N --imports --json]\n".to_string(),
            "grep" => "ast-outline grep — find pattern with scope and kind annotations\n\nUSAGE\n    ast-outline grep <pattern> <paths...> [-e PAT] [--regex -i -w --kind KIND -l -c -m N --include-noise --json]\n".to_string(),
            "prompt" => {
                "ast-outline prompt — print the canonical agent prompt snippet\n".to_string()
            }
            "setup-prompt" => {
                "ast-outline setup-prompt — print the install-time setup-prompt\n".to_string()
            }
            _ => Self::general(),
        }
  }

  fn languages_table() -> String {
    crate::adapters::AdapterRegistry::supported_languages()
      .into_iter()
      .map(|(name, exts)| format!("    {:<22} {}", name, exts.join(", ")))
      .collect::<Vec<_>>()
      .join("\n")
  }
}
