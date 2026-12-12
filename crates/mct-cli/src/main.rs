use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};
use mct_core::{LanguageRegistry, ParseError, SourceFile};
use mct_index::{ExcludeSet, Index};
use mct_languages::build_registry;

mod clean;
mod compare_index;
mod duplicates;
mod ignore_preset;
mod impact;
mod mcp_agents;
mod reviewed;
mod skills;
mod skills_register;
mod web;

/// Index a repository and inspect the index from the command line.
///
/// The MCP server (`mct-mcp-server`) does the same indexing automatically at
/// startup — this CLI is for manual/scripted use (CI, a pre-commit hook, or
/// just checking coverage before wiring up the plugin).
#[derive(Parser, Debug)]
#[command(
    name = "mct-cli",
    version,
    disable_version_flag = true,
    after_help = "\
Invoked here via `cargo run -p mct-cli --`; once installed on PATH (e.g.
`cargo install --path crates/mct-cli`) the binary is `mct-cli` too, so drop
the `cargo run -p mct-cli --` prefix from every example below.

Typical first run:
  cargo run -p mct-cli -- --root . init
  cargo run -p mct-cli -- --root . init-mctignore --import-gitignore
  cargo run -p mct-cli -- --root . git-exclusions-init
  cargo run -p mct-cli -- --root . status

Query without an MCP client, on one or several projects:
  cargo run -p mct-cli -- --root . call --tool get_indexing_status
  cargo run -p mct-cli -- --roots ../a,../b call --tool list_symbols --args '{\"path\":\"src\"}'

Run `cargo run -p mct-cli -- <command> --help` for a command's full
description and examples."
)]
struct Cli {
    /// Project root to operate on. Defaults to the current working directory.
    ///
    /// `init` and `call` accept several roots, as a repeated `--root` or a
    /// comma-separated `--roots a,b`; every other command takes exactly one.
    #[arg(
        long,
        visible_alias = "roots",
        global = true,
        value_delimiter = ',',
        action = clap::ArgAction::Append
    )]
    root: Vec<PathBuf>,

    /// Print version.
    #[arg(short = 'v', short_alias = 'V', long = "version", action = clap::ArgAction::Version)]
    version: (),

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Build the index for the first time.
    ///
    /// Equivalent to `reindex` — kept as a separate, discoverable first
    /// command for a fresh checkout. With several roots (`--root a --root b`
    /// or `--roots a,b`) each one is indexed independently and gets its own
    /// summary. A root whose index is already up to date is not re-parsed
    /// unless `--force` is given.
    #[command(
        after_help = "Examples:\n  cargo run -p mct-cli -- --root . init\n  cargo run -p mct-cli -- --roots ../a,../b init\n  cargo run -p mct-cli -- --root . init --force"
    )]
    Init {
        /// Re-parse every supported file, even if unchanged since last run.
        #[arg(long)]
        force: bool,
        /// Do not write the Obsidian vault in `.mct-index/obsidian/`.
        #[arg(long)]
        no_obsidian: bool,
    },
    /// Re-scan the project and update the index.
    ///
    /// Only re-parses files that changed since the last run, unless
    /// `--force` is given. Safe to run repeatedly (e.g. from a pre-commit
    /// hook or CI step) — a no-op reindex costs one blob-hash comparison
    /// per file.
    #[command(
        after_help = "Examples:\n  cargo run -p mct-cli -- --root . reindex\n  cargo run -p mct-cli -- --root . reindex --force"
    )]
    Reindex {
        /// Re-parse every supported file, even if unchanged since last run.
        #[arg(long)]
        force: bool,
        /// Do not write the Obsidian vault in `.mct-index/obsidian/`.
        #[arg(long)]
        no_obsidian: bool,
        /// Print changed files, their symbols, and graph-linked tests.
        #[arg(long)]
        summary: bool,
    },
    /// Compare two index databases of this project, read-only.
    ///
    /// Files are matched by path, symbols by path, kind, parent and name,
    /// relations by their source symbol, kind and target name — never by
    /// SQLite row ids. Prints what was added and removed and how many
    /// relations were decided differently (`ambiguous -> resolved`), with
    /// examples. Neither database is migrated, reindexed or written: an
    /// index on an older schema is refused.
    #[command(after_help = "Example:\n  mct-cli --root . compare-index --before /tmp/old.sqlite3")]
    CompareIndex {
        /// The index database to compare from.
        #[arg(long)]
        before: PathBuf,
        /// The index database to compare to; this project's
        /// `.mct-index/index.sqlite3` when omitted.
        #[arg(long)]
        after: Option<PathBuf>,
        /// Examples listed per section.
        #[arg(long, default_value_t = mct_index::COMPARE_EXAMPLES)]
        examples: usize,
    },
    /// Report the definitions a Git change touches, with callers and tests.
    ///
    /// The change runs from the merge base of `--base` and the head to the
    /// head, so `--base main` reports this branch's own changes. Without
    /// `--head` the head is the working tree, uncommitted changes included.
    /// The index is refreshed first; a head commit whose files differ from
    /// the working tree is reported partial.
    #[command(
        after_help = "Examples:\n  mct-cli --root . impact --base main\n  mct-cli --root . impact --base origin/main --head HEAD"
    )]
    Impact {
        /// Base commit, branch or tag.
        #[arg(long)]
        base: String,
        /// Head commit, branch or tag; the working tree when omitted.
        #[arg(long)]
        head: Option<String>,
    },
    /// Regenerate the Obsidian vault from the existing index.
    ///
    /// Writes `.mct-index/obsidian/`: a directory map, one source-file note
    /// per indexed file and an entry index. Source content is not copied.
    /// Open that folder in Obsidian
    /// with "Open folder as vault". `init` and `reindex` already do this
    /// (unless given `--no-obsidian`); use this command to rebuild it by
    /// hand. It does not reindex, so run `init` or `reindex` first.
    #[command(after_help = "Example:\n  cargo run -p mct-cli -- --root . obsidian")]
    Obsidian,
    /// Serve the local project dashboard (code, duplicates, dead code, reviews, dependencies, notes).
    ///
    /// Requires an existing index (`init` first). While it runs, it keeps
    /// that index up to date like the MCP server does: a reindex at startup,
    /// then saved files are reindexed automatically and the whole project is
    /// reconciled periodically. Regenerates the Obsidian vault unless
    /// disabled. Prints a stable `http://localhost:<port>/` URL with no key in
    /// it; keep this command running and press Ctrl-C to stop. It also stops
    /// by itself after `--idle-timeout` minutes without use (keys, clicks or
    /// scrolling in the dashboard, or any request other than its automatic
    /// checks); the dashboard's Settings page changes that time while it runs. A published
    /// change, from this process or any other, is picked up on the next
    /// request, no restart needed. No browser is opened automatically.
    ///
    /// The port is remembered per project in `.mct-index/web-port` and reused
    /// while it is free (first run: 8787). If it is busy, a free port is chosen
    /// and remembered instead. Always binds 127.0.0.1 only; requests with a
    /// foreign Host or Origin are refused.
    #[command(
        after_help = "Examples:\n  mct-cli web\n  mct-cli --root ../app web --no-obsidian\n  mct-cli web --port 9000   # explicit: fails if busy, never remembered"
    )]
    Web {
        /// Use exactly this port (0 = any free port). Fails if it is busy and
        /// is not remembered. Omit it to reuse the project's remembered port.
        #[arg(long)]
        port: Option<u16>,
        /// Do not regenerate the Obsidian vault; the dashboard still works.
        #[arg(long)]
        no_obsidian: bool,
        /// Stop after this many minutes without use (0 = never). Without it, the time saved from
        /// the dashboard's Settings (`.mct-index/web-settings.json`) applies, then 30.
        #[arg(long, value_name = "MINUTES")]
        idle_timeout: Option<u64>,
    },
    /// Call one MCP tool once and print its result.
    ///
    /// Runs the same tool code `mct-mcp-server` serves, in this process: no
    /// server to start, no JSON-RPC to write. Each root is brought up to date
    /// first (an incremental reindex, like the server's startup), then the
    /// tool is called with `--args`. With several roots the call runs on each
    /// and every result is labelled `== <root> ==`; a failure on one root is
    /// reported and the rest still run, then the exit status is non-zero.
    /// Tool names: `list_symbols`, `find_symbol`, `search_symbols_like`,
    /// `hybrid_search_like`, `semantic_search`, `search_symbols` (deprecated),
    /// `hybrid_search` (deprecated), `find_references`, `find_calls`,
    /// `find_callers`, `impact_analysis`, `diff_impact`, `build_context_pack`,
    /// `find_path`, `find_tests`, `type_hierarchy`, `reindex`,
    /// `get_indexing_status`, `get_file_skeleton`, `get_project_overview`,
    /// `find_dead_code`, `find_duplicate_code`, `get_dependency_graph`,
    /// `get_file_tree`, `find_files`, `discover_tool_categories`,
    /// `get_tool_schema`, `batch`, `select_tools` (only with
    /// `MCT_TOOL_ATTENTION=1`). Add `"format":"toon"` to `--args` where a tool
    /// supports it for the most compact output.
    #[command(
        after_help = "Examples:\n  cargo run -p mct-cli -- --root . call --tool get_indexing_status\n  cargo run -p mct-cli -- --root . call --tool list_symbols --args '{\"path\":\"src/main.rs\"}'\n  cargo run -p mct-cli -- --root . call --tool find_symbol --args-file query.json --json\n  echo '{\"symbol\":\"main\"}' | cargo run -p mct-cli -- --roots ../a,../b call --tool build_context_pack --args -"
    )]
    Call {
        /// Tool to call (see the list above).
        #[arg(long)]
        tool: String,
        /// The tool's arguments as one JSON object; `-` reads it from stdin.
        /// Defaults to `{}`.
        #[arg(long, conflicts_with = "args_file")]
        args: Option<String>,
        /// Read the arguments JSON object from this file; `-` is stdin.
        #[arg(long)]
        args_file: Option<PathBuf>,
        /// Print the raw MCP result as JSON instead of its text. With several
        /// roots, an array of `{root, result}` / `{root, error}` objects.
        #[arg(long)]
        json: bool,
        /// Give up on a root after this many seconds (indexing included).
        #[arg(long, value_name = "SECONDS")]
        timeout: Option<u64>,
    },
    /// Report index health.
    ///
    /// Prints coverage per language, the last indexed time, any unsupported
    /// languages seen while walking the tree, and files that failed to
    /// parse. Run this after `init`/`reindex` to sanity-check the result,
    /// or on its own to check whether the index looks stale.
    #[command(after_help = "Example:\n  cargo run -p mct-cli -- --root . status")]
    Status,
    /// Write (or update) the MCP server entry of each AI agent you use.
    ///
    /// Launches `mct-mcp-server` for this project from each detected client:
    /// `.mcp.json` at the project root (Claude Code, GitHub Copilot, and the
    /// legacy default when no agent is detected), `.cursor/mcp.json` (Cursor),
    /// `opencode.json` (OpenCode), and with `--global` the user-level
    /// `~/.codex/config.toml` (Codex). Every file is merged into, never
    /// overwritten, so other servers already configured there are left
    /// untouched.
    #[command(
        after_help = "Examples:\n  cargo run -p mct-cli -- --root . mcp-register\n  cargo run -p mct-cli -- --root . mcp-register --name my-project\n  cargo run -p mct-cli -- --root . mcp-register --reindex-delay 30s\n  cargo run -p mct-cli -- --root . mcp-register --reindex-delay off\n  cargo run -p mct-cli -- --root . mcp-register --agent claude,cursor --dry-run\n  cargo run -p mct-cli -- --root . mcp-register --agent codex --global"
    )]
    McpRegister {
        /// Server name (the key under `mcpServers`). Defaults to the root
        /// directory's own name.
        #[arg(long)]
        name: Option<String>,
        /// Quiet period without file changes before the server refreshes the
        /// index automatically: `15s`, `30s`, `45s`, `1m`, a custom positive
        /// `<N>s` / `<N>m` / `<N>ms`, or `off` to disable automatic updates.
        /// Written to the server entry's args as `--reindex-delay` and kept
        /// by later `mcp-register` runs that omit the flag.
        #[arg(long, value_name = "VALUE", value_parser = parse_reindex_delay)]
        reindex_delay: Option<String>,
        /// Register only these agents (claude, codex, cursor, copilot,
        /// opencode), comma-separated, instead of the ones detected.
        #[arg(long, value_delimiter = ',')]
        agent: Vec<String>,
        /// Also write the user-level configuration: Codex's
        /// `~/.codex/config.toml`.
        #[arg(long)]
        global: bool,
        /// Print what was detected and which files would change, and write
        /// nothing.
        #[arg(long)]
        dry_run: bool,
    },
    /// Install the bundled mct-* skills for detected coding agents.
    SkillsRegister {
        /// Agents to configure: claude, codex, cursor, copilot, opencode.
        #[arg(long, value_delimiter = ',')]
        agent: Vec<String>,
        /// Install in the user's home instead of the project.
        #[arg(long)]
        global: bool,
        /// Show changes without writing files.
        #[arg(long)]
        dry_run: bool,
        /// Replace modified skill templates.
        #[arg(long)]
        force: bool,
    },
    /// Write a starter `.mctignore` for custom indexing exclusions.
    ///
    /// Writes a starter `.mctignore` at the project root, if one doesn't
    /// already exist. Lets a project exclude extra files/directories from
    /// indexing (e.g. `docs/`, `*.md`) on top of the built-in exclusions,
    /// without touching git. An existing file is left untouched unless
    /// `--import-gitignore` or `--generated` is requested.
    #[command(
        name = "init-mctignore",
        visible_alias = "ignore-init",
        after_help = "Examples:\n  cargo run -p mct-cli -- --root . init-mctignore\n  cargo run -p mct-cli -- --root . init-mctignore --import-gitignore"
    )]
    IgnoreInit {
        /// Activate `@import-gitignore`, so everything the project's
        /// `.gitignore` excludes is excluded from indexing too. On a fresh
        /// file this is baked into the generated content; on an existing
        /// one, the directive is appended if it isn't already there —
        /// existing patterns are preserved. `--generated` can also update
        /// this file with an optional preset.
        #[arg(long)]
        import_gitignore: bool,
        /// Add editable exclusions for venv, caches, bin, obj, build and dist.
        /// Applies at any depth; bin may contain real source, so review the rules.
        #[arg(long)]
        generated: bool,
    },
    /// Keep the generated index out of git.
    ///
    /// Adds `.mct-index/` to the project's `.gitignore` (creating it if
    /// needed), so the generated symbol database — fully derived from
    /// source, regenerated by `reindex` — never ends up committed. Leaves
    /// everything else already in the file untouched; a no-op if it's
    /// already covered.
    #[command(
        name = "git-exclusions-init",
        visible_alias = "gitignore-init",
        after_help = "Example:\n  cargo run -p mct-cli -- --root . git-exclusions-init"
    )]
    GitignoreInit,
    /// Write a CSV report of dead-code candidates (heuristic: symbols with
    /// zero indexed references) — one row per candidate with its file,
    /// function name, kind, language, and start/end line.
    DeadCode {
        /// File, directory, or crate prefix to scan — same matching
        /// semantics as `list_symbols`. Omit for the whole project.
        #[arg(long)]
        path: Option<String>,
        /// Exact language id to keep (e.g. `rust`, `python`, `go`).
        #[arg(long)]
        language: Option<String>,
        /// Where to write the CSV report. Defaults to
        /// `<root>/.mct-index/dead-code-report.csv`.
        #[arg(long)]
        output: Option<PathBuf>,
        /// Apply review decisions from the web dashboard and add a
        /// `review_state` column. Omit for the unreviewed report.
        #[arg(long, value_enum)]
        reviewed: Option<reviewed::Reviewed>,
    },
    /// List indexed files by path, name, category or format, as TOON
    ///
    /// The same page the MCP `find_files` tool returns. Reads the existing
    /// index, so run `init` or `reindex` first. Paths and metadata only,
    /// never file contents.
    #[command(
        after_help = "Examples:\n  mct-cli files --category audio --path demo/\n  mct-cli files --format svg --query logo\n  mct-cli files --category document --format pdf --limit 20"
    )]
    Files {
        /// Words that must all occur in the path, case-insensitive.
        #[arg(long)]
        query: Option<String>,
        /// A file or directory: the path itself and everything under it.
        #[arg(long)]
        path: Option<String>,
        /// image, vector, video, audio, subtitle, document, spreadsheet,
        /// presentation, ebook, font, design, model3d, data, database,
        /// geospatial, archive, binary, email, source or other.
        #[arg(long)]
        category: Option<String>,
        /// Format id or extension alias (`pdf`, `jpg`, `tgz`), or a
        /// language id for source files.
        #[arg(long)]
        format: Option<String>,
        /// Page size, 1..=200 (default 50).
        #[arg(long)]
        limit: Option<usize>,
        /// Rows to skip: the previous page's `next_offset`.
        #[arg(long)]
        offset: Option<usize>,
        /// `toon` (default) or `text`.
        #[arg(long)]
        output_format: Option<String>,
    },
    /// Report candidate duplicate functions and methods, as TOON.
    ///
    /// Groups functions and methods of the same language whose token
    /// sequences are identical once identifiers and literals are normalized
    /// (Type-2 clones). Every group is a CANDIDATE for human review: matching
    /// structure does not prove the code is redundant or behaves the same.
    /// Runs on demand against the existing index and the current files; it
    /// never reindexes or migrates the index, so run `init` or `reindex` first.
    /// Reuses an exact-input report cache in `.mct-index`; use `--no-cache` to
    /// bypass it or `--output FILE` to save the TOON report.
    /// Candidates that cannot be analyzed are listed as skipped and mark the
    /// report partial. Only languages with a token source are analyzed; the
    /// report names the rest.
    #[command(
        after_help = "Examples:\n  cargo run -p mct-cli -- --root . duplicates\n  cargo run -p mct-cli -- --root . duplicates --min-lines 10 --min-tokens 80\n  cargo run -p mct-cli -- --root . duplicates --output duplicates.toon"
    )]
    Duplicates {
        #[command(flatten)]
        options: duplicates::Args,
    },
    /// Parse files without indexing them and report, per file, either its
    /// symbol/relation counts or the first syntax error with its line.
    ///
    /// For narrowing down which construct a grammar rejects: no index is
    /// opened or written, and the files need not be under `--root`. Exits
    /// non-zero if any file fails to parse.
    #[command(after_help = "Example:\n  cargo run -p mct-cli -- probe snippet.cpp other.cpp")]
    Probe {
        /// Files to parse; the extension picks the language.
        #[arg(required = true)]
        files: Vec<PathBuf>,
    },
    /// Report or reclaim the storage of `.mct-index/`, the index's own folder.
    ///
    /// Dry run by default: prints each entry with its size and what a
    /// cleanup would do, and changes nothing. With `--yes` it checkpoints and
    /// vacuums the SQLite database, which returns free pages to the system.
    /// `--obsidian` also deletes the Obsidian vault, and `--all` deletes the
    /// folder except lock files and review decisions; the index is rebuilt on
    /// next use, but web dashboard settings are deleted with it. Review
    /// decisions go only with `--include-reviews`, and they cannot be rebuilt.
    ///
    /// Refuses to run while an MCP server or `mct-cli web` keeps the index up
    /// to date, or while any process has the index open. Never touches
    /// anything outside `.mct-index/`, never removes lock files, and removes
    /// symbolic links as links.
    #[command(
        after_help = "Examples:\n  mct-cli --root . clean\n  mct-cli --root . clean --yes\n  mct-cli --root . clean --yes --obsidian\n  mct-cli --root . clean --yes --all\n  mct-cli --root . clean --yes --all --include-reviews"
    )]
    Clean {
        /// Perform the actions. Without it only the report is printed.
        #[arg(long)]
        yes: bool,
        /// Also delete the Obsidian vault in `.mct-index/obsidian/`. `init`
        /// and `reindex` write it again.
        #[arg(long)]
        obsidian: bool,
        /// Delete `.mct-index/` except lock files and review decisions. The
        /// index is rebuilt on next use.
        #[arg(long)]
        all: bool,
        /// With `--all`, also delete review decisions (`review-decisions.toon`)
        /// and finding numbers (`finding-numbers.tsv`). These cannot be rebuilt.
        #[arg(long, requires = "all")]
        include_reviews: bool,
    },
    /// Update mct-cli and mct-mcp-server to the latest GitHub release.
    ///
    /// Runs the official installer (`install.sh`, or `install.ps1` on
    /// Windows) with this binary's own folder as the install directory, so
    /// both programs are replaced where they already are. Needs network
    /// access, plus `curl` and `bash` on macOS/Linux. Release binaries are
    /// built without the `semantic` feature: a source install with
    /// `--features semantic` is replaced by one without it. Close the MCP
    /// client first on Windows, which cannot overwrite a running
    /// `mct-mcp-server.exe`.
    #[command(
        short_flag = 'u',
        long_flag = "update",
        after_help = "Examples:\n  mct-cli update\n  mct-cli -u\n  mct-cli --update"
    )]
    Update,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let roots = if cli.root.is_empty() {
        vec![std::env::current_dir()?]
    } else {
        cli.root
    };
    run(cli.command, roots)
}

impl Command {
    /// The subcommand's name, as the incident log records it.
    fn operation(&self) -> &'static str {
        match self {
            Command::Init { .. } => "init",
            Command::Reindex { .. } => "reindex",
            Command::Impact { .. } => "impact",
            Command::CompareIndex { .. } => "compare-index",
            Command::Clean { .. } => "clean",
            Command::Obsidian => "obsidian",
            Command::Web { .. } => "web",
            Command::Call { .. } => "call",
            Command::Status => "status",
            Command::McpRegister { .. } => "mcp-register",
            Command::SkillsRegister { .. } => "skills-register",
            Command::IgnoreInit { .. } => "init-mctignore",
            Command::GitignoreInit => "git-exclusions-init",
            Command::DeadCode { .. } => "dead-code",
            Command::Files { .. } => "files",
            Command::Duplicates { .. } => "duplicates",
            Command::Probe { .. } => "probe",
            Command::Update => "update",
        }
    }
}

fn run(command: Command, roots: Vec<PathBuf>) -> anyhow::Result<()> {
    // The only commands that take several roots; they open their own indexes.
    if let Command::Init { force, no_obsidian } = command {
        return init_roots(&roots, force, no_obsidian);
    }
    if let Command::Call {
        tool,
        args,
        args_file,
        json,
        timeout,
    } = command
    {
        let args = match read_call_args(args.as_deref(), args_file.as_deref()) {
            Ok(args) => args,
            Err(err) => {
                // Before any root is called: one record per project, if it has an index.
                for root in &roots {
                    log_cli_failure(root, "call", &err);
                }
                return Err(err);
            }
        };
        return call_roots(&roots, &tool, args, json, timeout);
    }
    let root = match roots.as_slice() {
        [root] => root.clone(),
        _ => anyhow::bail!(
            "this command takes exactly one --root; only `init` and `call` accept several"
        ),
    };

    let operation = command.operation();
    let result = run_single(root.clone(), command);
    if let Err(err) = &result {
        log_cli_failure(&root, operation, err);
    }
    result
}

/// Records a failed command in the project's incident log. Best effort: the
/// error is still returned and printed by the caller.
fn log_cli_failure(root: &Path, operation: &str, err: &anyhow::Error) {
    mct_mcp_server::incident::record_cli_error(root, operation, &format!("{err:#}"));
}

/// Every command that takes exactly one root.
fn run_single(root: PathBuf, command: Command) -> anyhow::Result<()> {
    // None of these touch the index at all, so they're handled before
    // Index::open — running them shouldn't have the side effect of creating
    // .mct-index/.
    if let Command::SkillsRegister {
        agent,
        global,
        dry_run,
        force,
    } = &command
    {
        return skills_register::run(&root, agent, *global, *dry_run, *force);
    }
    if let Command::McpRegister {
        name,
        reindex_delay,
        agent,
        global,
        dry_run,
    } = command
    {
        if agent.is_empty() && !global && !dry_run {
            mcp_register(&root, name.clone(), reindex_delay.clone())?;
        }
        return mcp_agents::run(&root, name, reindex_delay, &agent, global, dry_run);
    }
    if let Command::IgnoreInit {
        import_gitignore,
        generated,
    } = command
    {
        if generated {
            return ignore_preset::run(&root, import_gitignore);
        }
        return ignore_init(&root, import_gitignore);
    }
    if let Command::GitignoreInit = command {
        return gitignore_init(&root);
    }
    if let Command::Probe { files } = &command {
        return probe(&build_registry(), files);
    }
    if let Command::Update = command {
        return self_update();
    }
    if let Command::CompareIndex {
        before,
        after,
        examples,
    } = &command
    {
        return compare_index::run(&root, before, after.as_deref(), *examples);
    }
    // Does not create or mutate the index; it may save its report cache beside
    // the existing database, so it checks for the database before running.
    if let Command::Duplicates { options } = command {
        return duplicates::run(&root, options);
    }
    if let Command::Web {
        port,
        no_obsidian,
        idle_timeout,
    } = command
    {
        return web::run(&root, port, no_obsidian, idle_timeout);
    }
    // Before Index::open: opening takes shared access, which would make the
    // cleanup refuse to run against its own process.
    if let Command::Clean {
        yes,
        obsidian,
        all,
        include_reviews,
    } = command
    {
        let request = mct_index::clean::Request {
            vault: obsidian,
            everything: all,
            include_reviews,
        };
        return clean::run(&root, request, yes);
    }

    let db_path = root.join(".mct-index").join("index.sqlite3");
    let registry = build_registry();
    let exclude = ExcludeSet::for_project(&root);
    let mut index = Index::open(&root, &db_path, exclude)?;

    match command {
        Command::Reindex {
            force,
            no_obsidian,
            summary,
        } => {
            if !no_obsidian {
                mct_obsidian::register(&mut index);
            }
            let previous = if summary {
                Some(
                    index
                        .indexed_files()?
                        .into_iter()
                        .map(|file| (file.relative_path, file.content_hash))
                        .collect::<std::collections::HashMap<_, _>>(),
                )
            } else {
                None
            };
            let report = index.reindex(&registry, force)?;
            let changed = if let Some(previous) = previous {
                let current: std::collections::HashMap<_, _> = index
                    .indexed_files()?
                    .into_iter()
                    .map(|file| (file.relative_path, file.content_hash))
                    .collect();
                previous
                    .iter()
                    .filter(|(path, hash)| current.get(*path) != Some(*hash))
                    .map(|(path, _)| path.clone())
                    .chain(
                        current
                            .iter()
                            .filter(|(path, hash)| previous.get(*path) != Some(*hash))
                            .map(|(path, _)| path.clone()),
                    )
                    .collect()
            } else {
                Vec::new()
            };
            let vault_ok = !no_obsidian && report.warnings.is_empty();
            print_reindex(report);
            if summary {
                impact::print_summary(&index, changed)?;
            }
            if vault_ok {
                print_vault_location(index.root());
            }
        }
        Command::Impact { base, head } => {
            impact::run(&mut index, &registry, &base, head.as_deref())?
        }
        Command::Obsidian => obsidian_vault(&index)?,
        Command::Status => print_status(index.status()?),
        Command::Files {
            query,
            path,
            category,
            format,
            limit,
            offset,
            output_format,
        } => {
            let args = mct_mcp_server::file_query::FindFilesArgs {
                query,
                path,
                category,
                format,
                limit,
                offset,
                output_format,
            };
            let text = mct_mcp_server::file_query::run(&index, &args)
                .map_err(|err| anyhow::anyhow!(err.message.to_string()))?;
            print!("{text}");
        }
        Command::DeadCode {
            path,
            language,
            output,
            reviewed,
        } => dead_code_report(
            &index,
            path.as_deref(),
            language.as_deref(),
            output,
            reviewed,
        )?,
        Command::Init { .. }
        | Command::Call { .. }
        | Command::McpRegister { .. }
        | Command::SkillsRegister { .. }
        | Command::IgnoreInit { .. }
        | Command::GitignoreInit
        | Command::Probe { .. }
        | Command::Duplicates { .. }
        | Command::Web { .. }
        | Command::CompareIndex { .. }
        | Command::Clean { .. }
        | Command::Update => {
            unreachable!("returned above")
        }
    }

    Ok(())
}

const INSTALLER_BASE: &str =
    "https://raw.githubusercontent.com/Zubiarka8/mini-consumes-tokens/main";

/// Reinstalls both binaries from the latest GitHub release into the folder
/// this executable runs from, by running the same installer the README
/// documents. The installer prints the release it installed.
// ponytail: always reinstalls, even when already on the latest release —
// compare against the release tag first if the download time matters.
fn self_update() -> anyhow::Result<()> {
    let exe = std::env::current_exe()?;
    let dir = exe
        .parent()
        .ok_or_else(|| anyhow::anyhow!("cannot tell which folder {} is in", exe.display()))?;
    println!(
        "mct-cli {} installed in {}; fetching the latest release…",
        env!("CARGO_PKG_VERSION"),
        dir.display()
    );

    #[cfg(windows)]
    let status = {
        // Windows cannot overwrite a running .exe but can rename it, so this
        // binary steps aside for the installer and is put back if it fails.
        let old = exe.with_extension("old.exe");
        let _ = std::fs::remove_file(&old);
        std::fs::rename(&exe, &old)?;
        let status = std::process::Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command"])
            .arg(format!("irm {INSTALLER_BASE}/install.ps1 | iex"))
            .env("MCT_INSTALL_DIR", dir)
            .status();
        if !matches!(&status, Ok(s) if s.success()) && !exe.exists() {
            let _ = std::fs::rename(&old, &exe);
        }
        status?
    };
    #[cfg(not(windows))]
    let status = std::process::Command::new("bash")
        .arg("-c")
        .arg(format!("curl -fsSL {INSTALLER_BASE}/install.sh | bash"))
        .env("INSTALL_DIR", dir)
        .status()?;

    if !status.success() {
        anyhow::bail!("the installer failed ({status}); nothing was updated");
    }
    Ok(())
}

/// Inserts (or replaces) this project's `mct-mcp-server` entry under
/// `mcpServers` in `<root>/.mcp.json`, creating the file if it doesn't exist.
/// Any other server already configured there is left untouched — this only
/// ever writes the one key it owns.
/// Parses each file with the registry and prints one line per file (plus
/// the offending source line on a syntax error). Errs if any file failed.
fn probe(registry: &LanguageRegistry, files: &[PathBuf]) -> anyhow::Result<()> {
    let mut failed = 0;
    for path in files {
        let shown = display_path(path);
        let contents = match mct_index::read_repository_file(path).and_then(|bytes| {
            String::from_utf8(bytes)
                .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))
        }) {
            Ok(contents) => contents,
            Err(e) => {
                println!("FAIL {shown}: {e}");
                failed += 1;
                continue;
            }
        };
        let file = SourceFile {
            relative_path: shown.clone(),
            contents,
        };
        match registry.parse(&file) {
            Ok(parsed) => println!(
                "ok   {shown}: {} symbols, {} relations",
                parsed.symbols.len(),
                parsed.relations.len()
            ),
            Err(ParseError::Syntax { line, message, .. }) => {
                failed += 1;
                println!("FAIL {shown}:{line}: {message}");
                let text = file
                    .contents
                    .lines()
                    .nth((line as usize).saturating_sub(1))
                    .unwrap_or_default();
                println!("     {line:>5} | {}", text.trim_end());
            }
            Err(e) => {
                failed += 1;
                println!("FAIL {shown}: {e}");
            }
        }
    }
    if failed > 0 {
        anyhow::bail!("{failed} of {} file(s) failed to parse", files.len());
    }
    Ok(())
}

/// Validates and normalises a `--reindex-delay` value (same grammar as the
/// server): `off`, or a positive `<N>ms` / `<N>s` / `<N>m`. Returns the
/// trimmed, lowercase form.
fn parse_reindex_delay(raw: &str) -> Result<String, String> {
    let value = raw.trim().to_ascii_lowercase();
    if value == "off" {
        return Ok(value);
    }
    let invalid = || {
        format!(
            "invalid reindex delay `{raw}`: use `off` or a positive duration such as 15s, 30s, 45s, 1m, 500ms"
        )
    };
    let digits_end = value
        .find(|c: char| !c.is_ascii_digit())
        .ok_or_else(invalid)?;
    let (digits, unit) = value.split_at(digits_end);
    if !matches!(unit, "ms" | "s" | "m") {
        return Err(invalid());
    }
    match digits.parse::<u64>() {
        Ok(n) if n > 0 => Ok(value),
        _ => Err(invalid()),
    }
}

/// Finds a `--reindex-delay` value in an existing server entry's args.
fn existing_reindex_delay(entry: Option<&serde_json::Value>) -> Option<String> {
    let args = entry?.get("args")?.as_array()?;
    let strs: Vec<&str> = args.iter().filter_map(|a| a.as_str()).collect();
    strs.iter().enumerate().find_map(|(i, a)| {
        if *a == "--reindex-delay" {
            strs.get(i + 1).map(|v| v.to_string())
        } else {
            a.strip_prefix("--reindex-delay=").map(str::to_string)
        }
    })
}

fn mcp_register(
    root: &Path,
    name: Option<String>,
    reindex_delay: Option<String>,
) -> anyhow::Result<()> {
    let reindex_delay = reindex_delay
        .map(|v| parse_reindex_delay(&v).map_err(|e| anyhow::anyhow!(e)))
        .transpose()?;
    let root = root.canonicalize()?;
    let server_name = name.unwrap_or_else(|| {
        root.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("mct-mcp-server")
            .to_string()
    });
    let config_path = root.join(".mcp.json");

    let mut config: serde_json::Value = if skills_register::regular_or_missing(&config_path)? {
        serde_json::from_str(&std::fs::read_to_string(&config_path)?)?
    } else {
        serde_json::json!({})
    };

    let top = config.as_object_mut().ok_or_else(|| {
        anyhow::anyhow!("{}: top level must be a JSON object", config_path.display())
    })?;
    let servers = top
        .entry("mcpServers")
        .or_insert_with(|| serde_json::json!({}))
        .as_object_mut()
        .ok_or_else(|| {
            anyhow::anyhow!(
                "{}: \"mcpServers\" must be a JSON object",
                config_path.display()
            )
        })?;

    // An explicit flag wins; otherwise keep what the entry already has so the
    // choice survives re-registering.
    let delay = reindex_delay.or_else(|| existing_reindex_delay(servers.get(&server_name)));
    let mut args = vec!["--root".to_string(), display_path(&root)];
    if let Some(delay) = delay {
        args.push("--reindex-delay".to_string());
        args.push(delay);
    }

    let server = servers
        .entry(server_name.clone())
        .or_insert_with(|| serde_json::json!({}))
        .as_object_mut()
        .ok_or_else(|| anyhow::anyhow!("server configuration must be an object"))?;
    server.insert("type".into(), serde_json::json!("stdio"));
    server.insert("command".into(), serde_json::json!("mct-mcp-server"));
    server.insert("args".into(), serde_json::json!(args));
    server.entry("env").or_insert_with(|| serde_json::json!({}));

    skills_register::atomic_write(
        &config_path,
        &format!("{}\n", serde_json::to_string_pretty(&config)?),
    )?;
    println!(
        "Registered `{server_name}` in {}",
        display_path(&config_path)
    );
    Ok(())
}

/// Writes a starter `.mctignore` at `root` if one doesn't already exist.
/// Never overwrites an existing file's own patterns — same non-destructive
/// stance as `mcp_register`, just without a merge target here since there's
/// nothing to merge into a plain-text ignore file.
///
/// `import_gitignore` lets the user opt into `@import-gitignore` instead of
/// hand-editing the file: on a fresh file it's baked into the generated
/// content (uncommenting the template's own example line for it); on an
/// existing one, [`activate_gitignore_import`] appends it if it isn't
/// already there — the one case this function updates rather than leaves
/// alone, gated entirely behind the flag so a plain `init-mctignore` on an
/// existing file still never touches it.
fn ignore_init(root: &Path, import_gitignore: bool) -> anyhow::Result<()> {
    let path = root.join(mct_index::IGNORE_FILE_NAME);
    if path.exists() {
        if import_gitignore {
            return activate_gitignore_import(&path);
        }
        println!("{} already exists, leaving it as-is.", display_path(&path));
        return Ok(());
    }

    let contents = if import_gitignore {
        let commented = format!("# {}\n", mct_index::GITIGNORE_IMPORT_DIRECTIVE);
        let active = format!("{}\n", mct_index::GITIGNORE_IMPORT_DIRECTIVE);
        mct_index::IGNORE_FILE_TEMPLATE.replacen(&commented, &active, 1)
    } else {
        mct_index::IGNORE_FILE_TEMPLATE.to_string()
    };
    std::fs::write(&path, &contents)?;
    println!(
        "Wrote starter {}{}",
        display_path(&path),
        if import_gitignore {
            ", importing .gitignore"
        } else {
            ""
        }
    );
    Ok(())
}

/// Appends [`mct_index::GITIGNORE_IMPORT_DIRECTIVE`] to an existing
/// `.mctignore` at `path`, if it isn't already active on some line of its
/// own — idempotent, and never touches anything else already in the file.
fn activate_gitignore_import(path: &Path) -> anyhow::Result<()> {
    let contents = std::fs::read_to_string(path)?;
    if contents
        .lines()
        .any(|line| line.trim() == mct_index::GITIGNORE_IMPORT_DIRECTIVE)
    {
        println!("{} already imports .gitignore.", display_path(path));
        return Ok(());
    }

    let mut updated = contents;
    if !updated.is_empty() && !updated.ends_with('\n') {
        updated.push('\n');
    }
    updated.push_str(mct_index::GITIGNORE_IMPORT_DIRECTIVE);
    updated.push('\n');

    std::fs::write(path, &updated)?;
    println!(
        "Added `{}` to {}",
        mct_index::GITIGNORE_IMPORT_DIRECTIVE,
        display_path(path)
    );
    Ok(())
}

/// `.mct-index/`'s entry, appended to `.gitignore` by [`gitignore_init`].
const GITIGNORE_INDEX_ENTRY: &str = ".mct-index/";

/// Ensures `<root>/.gitignore` excludes `.mct-index/` — the generated
/// SQLite database is fully derived from source (`reindex` regenerates it
/// from nothing) and changes on every run, so committing it just bloats
/// history with a binary file nobody needs to review or merge.
///
/// Additive and idempotent, same non-destructive stance as `mcp_register`/
/// `ignore_init`: creates `.gitignore` if it doesn't exist, appends the
/// entry if no existing line already covers it, and never touches anything
/// else already there. The existing-coverage check is a plain trimmed-line
/// match, not full gitignore pattern matching — good enough to avoid
/// duplicating the exact line this function itself writes on a second run,
/// without reimplementing gitignore semantics for a single well-known path.
fn gitignore_init(root: &Path) -> anyhow::Result<()> {
    let path = root.join(".gitignore");
    // Only a missing file starts empty: any other failure (not UTF-8, no
    // permission) must stop here, or the write below would replace the rules.
    let existing = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => {
            return Err(anyhow::Error::new(error).context(format!("reading {}", path.display())))
        }
    };

    if existing
        .lines()
        .any(|line| line.trim() == GITIGNORE_INDEX_ENTRY || line.trim() == ".mct-index")
    {
        println!("{} already excludes `.mct-index/`.", display_path(&path));
        return Ok(());
    }

    let mut updated = existing;
    if !updated.is_empty() && !updated.ends_with('\n') {
        updated.push('\n');
    }
    if !updated.is_empty() {
        updated.push('\n');
    }
    updated.push_str(
        "# mini-consumes-tokens: local symbol index, regenerated by `mct-cli reindex` — never worth committing.\n",
    );
    updated.push_str(GITIGNORE_INDEX_ENTRY);
    updated.push('\n');

    std::fs::write(&path, &updated)?;
    println!("Added `.mct-index/` to {}", display_path(&path));
    Ok(())
}
/// Writes `mct_index::find_dead_code_candidates`'s result to a CSV file: one
/// row per candidate with the project root, its file, name, kind, language,
/// and start/end line — the same fields stored in `SymbolListEntry`, the
/// table this heuristic scan filters down. With `reviewed`, review decisions
/// filter the rows and a `review_state` column is added.
fn dead_code_report(
    index: &Index,
    path: Option<&str>,
    language: Option<&str>,
    output: Option<PathBuf>,
    reviewed: Option<reviewed::Reviewed>,
) -> anyhow::Result<()> {
    let scan = mct_index::scan_dead_code(index, path, language)?;
    // (symbol index in `scan.symbols`, review state); the state is set only
    // with `reviewed`.
    let mut rows: Vec<(usize, Option<&str>)> = Vec::new();
    let mut hidden = None;
    if let Some(mode) = reviewed {
        let findings = mct_index::reviews::dead_code_findings(
            &scan.symbols,
            &scan.candidates,
            &index.file_hashes()?,
        );
        let resolutions = reviewed::load(index.root()).resolve(&findings);
        for (&id, resolution) in scan.candidates.iter().zip(&resolutions) {
            if mode.keeps(resolution) {
                rows.push((id, Some(resolution.effective_label())));
            }
        }
        if mode == reviewed::Reviewed::Hide {
            hidden = reviewed::hidden_summary(&resolutions);
        }
    } else {
        rows.extend(scan.candidates.iter().map(|&id| (id, None)));
    }
    let output =
        output.unwrap_or_else(|| index.root().join(".mct-index").join("dead-code-report.csv"));
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let root = display_path(index.root());
    let mut csv = String::from("project_root,file,function,kind,language,start_line,end_line");
    if reviewed.is_some() {
        csv.push_str(",review_state");
    }
    // Present only when a candidate has a possible entry point, so a project
    // without framework conventions gets the columns it always had.
    let with_possible = rows
        .iter()
        .any(|(id, _)| !scan.possible_entry_points(*id).is_empty());
    if with_possible {
        csv.push_str(",possible_entry_point");
    }
    csv.push('\n');
    for (id, state) in &rows {
        let candidate = &scan.symbols[*id];
        csv.push_str(&csv_field(&root));
        csv.push(',');
        csv.push_str(&csv_field(&candidate.relative_path));
        csv.push(',');
        csv.push_str(&csv_field(&candidate.name));
        csv.push(',');
        csv.push_str(&csv_field(&candidate.kind));
        csv.push(',');
        csv.push_str(&csv_field(&candidate.language));
        csv.push(',');
        csv.push_str(&candidate.line.to_string());
        csv.push(',');
        if let Some(end_line) = candidate.end_line {
            csv.push_str(&end_line.to_string());
        }
        if let Some(state) = state {
            csv.push(',');
            csv.push_str(state);
        }
        if with_possible {
            let notes: Vec<String> = scan
                .possible_entry_points(*id)
                .iter()
                .map(mct_index::EntryPointNote::describe)
                .collect();
            csv.push(',');
            csv.push_str(&csv_field(&notes.join(" | ")));
        }
        csv.push('\n');
    }

    std::fs::write(&output, csv)?;
    let hidden = hidden.map_or(String::new(), |summary| {
        format!("; {summary}, `--reviewed only` lists them")
    });
    println!(
        "Wrote {} dead-code candidate(s) to {}{hidden}",
        rows.len(),
        display_path(&output)
    );
    Ok(())
}

/// Quotes a CSV field only when it contains a comma, quote, or newline —
/// doubling any embedded quote, per RFC 4180. Every field this module writes
/// is either a project-relative path or an identifier, so this is defensive
/// rather than expected to trigger in practice.
fn csv_field(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

/// `Path::canonicalize` returns Windows' `\\?\`-prefixed "verbatim" form —
/// a valid Win32 path, but not what should land in a human-edited config
/// file or get passed as a plain CLI argument to a subprocess that may not
/// expect it. Strips it for display/config purposes; a no-op on any other
/// platform. `\\?\UNC\server\share` (the verbatim form of a network path)
/// needs the `UNC` segment folded back into a leading `\\`, not just the
/// `\\?\` marker dropped, or the result wouldn't be a valid UNC path.
fn display_path(path: &Path) -> String {
    let s = path.to_string_lossy().into_owned();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        s
    }
}

/// Fails fast, before any index is touched, on a root that isn't a directory.
fn check_roots(roots: &[PathBuf]) -> anyhow::Result<()> {
    for root in roots {
        anyhow::ensure!(
            root.is_dir(),
            "root `{}` does not exist or is not a directory",
            display_path(root)
        );
    }
    Ok(())
}

/// `init` over one or more roots. A single root prints exactly what it always
/// did; several print a labelled summary each (this run's work, then the
/// index's totals), and keep going past a root that fails.
fn init_roots(roots: &[PathBuf], force: bool, no_obsidian: bool) -> anyhow::Result<()> {
    check_roots(roots)?;
    let registry = build_registry();
    let mut failed = 0;
    for root in roots {
        let result = (|| -> anyhow::Result<()> {
            let db_path = root.join(".mct-index").join("index.sqlite3");
            let exclude = ExcludeSet::for_project(root);
            let mut index = Index::open(root, &db_path, exclude)?;
            if !no_obsidian {
                mct_obsidian::register(&mut index);
            }
            if roots.len() > 1 {
                println!("== {} ==", display_path(root));
            }
            let report = index.reindex(&registry, force)?;
            let vault_ok = !no_obsidian && report.warnings.is_empty();
            print_reindex(report);
            if vault_ok {
                print_vault_location(index.root());
            }
            if roots.len() > 1 {
                let status = index.status()?;
                println!(
                    "Index: {} files, {} symbols.",
                    status.total_files, status.total_symbols
                );
            }
            Ok(())
        })();
        if let Err(err) = result {
            failed += 1;
            eprintln!("error: {}: {err:#}", display_path(root));
            log_cli_failure(root, "init", &err);
        }
    }
    match (failed, roots.len()) {
        (0, _) => Ok(()),
        (_, 1) => anyhow::bail!("init failed"),
        (failed, total) => anyhow::bail!("init failed on {failed} of {total} roots"),
    }
}

/// Reads `call`'s JSON argument object from `--args`, `--args-file` or stdin
/// (`-`); no argument at all means `{}`.
fn read_call_args(
    args: Option<&str>,
    args_file: Option<&Path>,
) -> anyhow::Result<serde_json::Map<String, serde_json::Value>> {
    use std::io::Read;
    let read_stdin = || -> anyhow::Result<String> {
        let mut text = String::new();
        std::io::stdin().read_to_string(&mut text)?;
        Ok(text)
    };
    let text = match (args, args_file) {
        (Some("-"), _) => read_stdin()?,
        (Some(text), _) => text.to_string(),
        (None, Some(file)) if file == Path::new("-") => read_stdin()?,
        (None, Some(file)) => std::fs::read_to_string(file).map_err(|err| {
            anyhow::anyhow!("cannot read --args-file `{}`: {err}", display_path(file))
        })?,
        (None, None) => return Ok(serde_json::Map::new()),
    };
    match serde_json::from_str::<serde_json::Value>(&text) {
        Ok(serde_json::Value::Object(map)) => Ok(map),
        Ok(_) => anyhow::bail!("tool arguments must be a JSON object, e.g. '{{\"path\":\"src\"}}'"),
        Err(err) => anyhow::bail!("tool arguments are not valid JSON: {err}"),
    }
}

/// Brings one root's index up to date, then calls `tool` on it in this
/// process, returning the serialized MCP result.
async fn call_one(
    root: &Path,
    tool: &str,
    args: serde_json::Map<String, serde_json::Value>,
) -> anyhow::Result<serde_json::Value> {
    let registry = build_registry();
    let db_path = root.join(".mct-index").join("index.sqlite3");
    let mut index = Index::open(root, &db_path, ExcludeSet::for_project(root))?;
    index.reindex(&registry, false)?;
    let server = mct_mcp_server::server::MctServer::new(index, registry);
    let result = server
        .call_tool_by_name(tool, Some(args))
        .await
        .map_err(|err| anyhow::anyhow!("{}", err.message))?;
    let value = serde_json::to_value(&result)?;
    if value.get("isError").and_then(serde_json::Value::as_bool) == Some(true) {
        anyhow::bail!("{}", result_text(&value));
    }
    Ok(value)
}

/// The text blocks of a serialized MCP result, joined.
fn result_text(result: &serde_json::Value) -> String {
    result
        .get("content")
        .and_then(serde_json::Value::as_array)
        .map(|blocks| {
            blocks
                .iter()
                .filter_map(|block| block.get("text").and_then(serde_json::Value::as_str))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default()
}

/// `call` over one or more roots; see [`Command::Call`].
fn call_roots(
    roots: &[PathBuf],
    tool: &str,
    args: serde_json::Map<String, serde_json::Value>,
    json: bool,
    timeout: Option<u64>,
) -> anyhow::Result<()> {
    check_roots(roots)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()?;
    let mut outcomes = Vec::new();
    for root in roots {
        let call = call_one(root, tool, args.clone());
        let outcome = runtime.block_on(async {
            match timeout {
                Some(secs) => tokio::time::timeout(std::time::Duration::from_secs(secs), call)
                    .await
                    .unwrap_or_else(|_| Err(anyhow::anyhow!("timed out after {secs}s"))),
                None => call.await,
            }
        });
        if let Err(err) = &outcome {
            log_cli_failure(root, "call", &anyhow::anyhow!("{tool}: {err:#}"));
        }
        outcomes.push((root, outcome));
    }

    let failed = outcomes
        .iter()
        .filter(|(_, outcome)| outcome.is_err())
        .count();
    let labelled = roots.len() > 1;
    if json && labelled {
        let entries: Vec<_> = outcomes
            .iter()
            .map(|(root, outcome)| match outcome {
                Ok(result) => serde_json::json!({ "root": display_path(root), "result": result }),
                Err(err) => {
                    serde_json::json!({ "root": display_path(root), "error": format!("{err:#}") })
                }
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&entries)?);
    } else {
        for (root, outcome) in &outcomes {
            if labelled {
                println!("== {} ==", display_path(root));
            }
            match outcome {
                Ok(result) if json => println!("{}", serde_json::to_string_pretty(result)?),
                Ok(result) => println!("{}", result_text(result)),
                Err(err) if labelled => eprintln!("error: {}: {err:#}", display_path(root)),
                Err(err) => eprintln!("error: {err:#}"),
            }
        }
    }
    match (failed, roots.len()) {
        (0, _) => Ok(()),
        (_, 1) => anyhow::bail!("call `{tool}` failed"),
        (failed, total) => anyhow::bail!("call `{tool}` failed on {failed} of {total} roots"),
    }
}

/// `obsidian`: rebuilds the vault from the index as it is.
fn obsidian_vault(index: &Index) -> anyhow::Result<()> {
    let out = mct_obsidian::vault_dir(index.root());
    let report = mct_obsidian::write_vault(index, &out)?;
    println!(
        "Obsidian vault at {}: {} written, {} unchanged, {} removed.",
        display_path(&out),
        report.notes_written,
        report.notes_unchanged,
        report.notes_removed
    );
    Ok(())
}

fn print_vault_location(root: &Path) {
    println!(
        "Obsidian vault: {}",
        display_path(&mct_obsidian::vault_dir(root))
    );
}

fn print_reindex(report: mct_index::ReindexReport) {
    println!(
        "Reindex complete: {} parsed, {} unchanged, {} removed, {} symbols written.",
        report.files_parsed, report.files_unchanged, report.files_removed, report.symbols_written
    );
    for warning in &report.warnings {
        eprintln!("warning: {warning}");
    }
    if !report.issues.is_empty() {
        println!("{} issue(s):", report.issues.len());
        for issue in &report.issues {
            println!(
                "  {} [{:?}]: {}",
                issue.relative_path, issue.kind, issue.detail
            );
        }
    }
}

fn print_status(status: mct_index::IndexStatus) {
    println!(
        "{} files indexed, {} symbols total.",
        status.total_files, status.total_symbols
    );
    match status.last_indexed_at {
        Some(ts) => println!("Last indexed at unix timestamp {ts}."),
        None => println!("Never indexed yet."),
    }
    if let Some(ts) = status
        .last_verified_at
        .filter(|ts| Some(*ts) > status.last_indexed_at)
    {
        println!("Last verified unchanged at unix timestamp {ts}.");
    }
    if !status.languages.is_empty() {
        println!("Coverage by language:");
        for lang in &status.languages {
            println!(
                "  {}: {} files, {} symbols",
                lang.language, lang.file_count, lang.symbol_count
            );
        }
    }
    if let Some(catalog) = mct_mcp_server::format::catalog_summary(&status) {
        print!("{catalog}");
    }
    if !status.unsupported_languages.is_empty() {
        println!(
            "Languages seen but not yet supported: {}",
            status.unsupported_languages.join(", ")
        );
    }
    if !status.file_roles.is_empty() {
        let roles: Vec<String> = status
            .file_roles
            .iter()
            .map(|(role, count)| format!("{role} {count}"))
            .collect();
        println!("Files by role: {}", roles.join(", "));
    }
    let (unexpected, expected) = status.parse_failures();
    if !unexpected.is_empty() {
        println!("{} file(s) failed to parse:", unexpected.len());
        for err in &unexpected {
            println!("  {}: {}", err.relative_path, err.detail);
        }
    }
    if !expected.is_empty() {
        println!(
            "{} fixture file(s) failed to parse, likely on purpose:",
            expected.len()
        );
        for err in &expected {
            println!("  {}: {}", err.relative_path, err.detail);
        }
    }
    if !status.read_failures.is_empty() {
        println!(
            "{} path(s) could not be read; last-good index data may be stale:",
            status.read_failures.len()
        );
        for error in &status.read_failures {
            println!("  {}: {}", error.relative_path, error.detail);
        }
    }
    if !status.case_mismatches.is_empty() {
        println!(
            "{} file reference(s) match a file only with other letter case (unresolved; breaks on Linux):",
            status.case_mismatches.len()
        );
        for m in &status.case_mismatches {
            println!(
                "  {}:{}: `{}` is `{}`",
                m.from_path, m.line, m.written, m.actual
            );
        }
    }
    if !status.alias_sources.is_empty() {
        println!("Module alias sources:");
        for source in &status.alias_sources {
            match &source.error {
                Some(error) => println!("  {}: not read ({error})", source.manifest_path),
                None => println!(
                    "  {}: {} alias target(s)",
                    source.manifest_path, source.aliases
                ),
            }
        }
    }
    if !status.dependencies.is_empty() {
        println!("Dependencies detected:");
        for manifest in &status.dependencies {
            println!(
                "  {} ({}, {} dep(s)):",
                manifest.manifest_path,
                manifest.language,
                manifest.dependencies.len()
            );
            for dep in &manifest.dependencies {
                match &dep.version {
                    Some(version) => println!("    {} {}", dep.name, version),
                    None => println!("    {}", dep.name),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    // Test code: an unwrap()/expect() here means a broken test precondition,
    // and panicking is the correct behavior — this module only touches
    // temp-dir fixtures this test creates itself, never repo-input content.
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;
    use std::fs;

    fn temp_project_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mct-cli-test-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    #[test]
    fn a_polyglot_project_indexes_end_to_end_through_the_cli_registry() {
        let dir = temp_project_dir("polyglot-index");
        fs::write(dir.join("lib.rs"), "pub fn add(a: i32) -> i32 { a }\n").unwrap();
        fs::write(dir.join("app.py"), "def run():\n    return add(1)\n").unwrap();
        fs::write(
            dir.join("main.go"),
            "package main\n\nfunc Run() int {\n\treturn 1\n}\n",
        )
        .unwrap();
        fs::write(dir.join("notes.md"), "# Title\n\nbody\n").unwrap();

        let db_path = dir.join(".mct-index").join("index.sqlite3");
        let registry = build_registry();
        let mut index = Index::open(&dir, &db_path, ExcludeSet::default()).unwrap();

        let report = index.reindex(&registry, false).unwrap();
        assert_eq!(report.files_parsed, 4, "{:?}", report.issues);
        assert!(report.issues.is_empty(), "{:?}", report.issues);

        let status = index.status().unwrap();
        let mut languages: Vec<&str> = status
            .languages
            .iter()
            .map(|l| l.language.as_str())
            .collect();
        languages.sort_unstable();
        assert_eq!(languages, vec!["go", "markdown", "python", "rust"]);
        assert_eq!(index.find_symbol("add").unwrap().len(), 1);

        // A second run over an untouched tree re-parses nothing, and the
        // on-disk database survives being reopened.
        drop(index);
        let mut index = Index::open(&dir, &db_path, ExcludeSet::default()).unwrap();
        let second = index.reindex(&registry, false).unwrap();
        assert_eq!(second.files_parsed, 0);
        assert_eq!(second.files_unchanged, 4);
        assert_eq!(index.status().unwrap().total_symbols, status.total_symbols);

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_lua_file_is_probed_indexed_and_queryable_through_the_cli_registry() {
        let dir = temp_project_dir("lua-index");
        let file = dir.join("hello.lua");
        fs::write(&file, "function greet()\n  print(\"hello\")\nend\n").unwrap();
        let registry = build_registry();

        assert!(probe(&registry, std::slice::from_ref(&file)).is_ok());

        let db_path = dir.join(".mct-index").join("index.sqlite3");
        let mut index = Index::open(&dir, &db_path, ExcludeSet::default()).unwrap();
        let report = index.reindex(&registry, false).unwrap();
        assert_eq!(report.files_parsed, 1, "{:?}", report.issues);
        assert!(report.issues.is_empty(), "{:?}", report.issues);

        let status = index.status().unwrap();
        let lua = status
            .languages
            .iter()
            .find(|l| l.language == "lua")
            .unwrap_or_else(|| panic!("no lua row: {:?}", status.languages));
        assert_eq!(lua.file_count, 1);
        assert!(status.unsupported_languages.is_empty());

        let hits = index.find_symbol("greet").unwrap();
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert_eq!(hits[0].language, "lua");
        assert_eq!(hits[0].relative_path, "hello.lua");
        assert_eq!((hits[0].line, hits[0].end_line), (1, Some(3)));

        let calls = index.find_calls("greet").unwrap();
        assert!(calls.iter().any(|c| c.to_name == "print"), "{calls:?}");

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn update_and_version_accept_their_short_and_long_spellings() {
        for args in [
            ["mct-cli", "update"],
            ["mct-cli", "-u"],
            ["mct-cli", "--update"],
        ] {
            let cli = Cli::try_parse_from(args).map_err(|e| e.to_string());
            assert!(
                matches!(
                    cli,
                    Ok(Cli {
                        command: Command::Update,
                        ..
                    })
                ),
                "{args:?} → {cli:?}"
            );
        }
        for flag in ["-v", "-V", "--version"] {
            let kind = Cli::try_parse_from(["mct-cli", flag])
                .map(|_| ())
                .map_err(|e| e.kind());
            assert_eq!(kind, Err(clap::error::ErrorKind::DisplayVersion), "{flag}");
        }
    }

    #[test]
    fn mcp_register_creates_new_config() {
        let dir = temp_project_dir("new");

        mcp_register(&dir, Some("my-server".to_string()), None).expect("register should succeed");

        let contents = fs::read_to_string(dir.join(".mcp.json")).expect("config should exist");
        let json: serde_json::Value = serde_json::from_str(&contents).expect("valid json");
        assert_eq!(json["mcpServers"]["my-server"]["command"], "mct-mcp-server");
        assert_eq!(json["mcpServers"]["my-server"]["type"], "stdio");

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn mcp_register_preserves_other_servers_and_is_idempotent() {
        let dir = temp_project_dir("merge");
        fs::write(
            dir.join(".mcp.json"),
            r#"{"mcpServers":{"other-tool":{"type":"stdio","command":"other-tool"}}}"#,
        )
        .expect("seed existing config");

        mcp_register(&dir, Some("mine".to_string()), None).expect("first register should succeed");
        mcp_register(&dir, Some("mine".to_string()), None).expect("second register should succeed");

        let contents = fs::read_to_string(dir.join(".mcp.json")).expect("config should exist");
        let json: serde_json::Value = serde_json::from_str(&contents).expect("valid json");
        assert_eq!(json["mcpServers"]["other-tool"]["command"], "other-tool");
        assert_eq!(json["mcpServers"]["mine"]["command"], "mct-mcp-server");
        assert_eq!(json["mcpServers"].as_object().unwrap().len(), 2);

        fs::remove_dir_all(&dir).ok();
    }

    fn registered_args(dir: &Path, name: &str) -> Vec<String> {
        let contents = fs::read_to_string(dir.join(".mcp.json")).expect("config should exist");
        let json: serde_json::Value = serde_json::from_str(&contents).expect("valid json");
        json["mcpServers"][name]["args"]
            .as_array()
            .expect("args array")
            .iter()
            .map(|v| v.as_str().expect("string arg").to_string())
            .collect()
    }

    #[test]
    fn parse_reindex_delay_accepts_and_normalises() {
        for (raw, want) in [
            ("15s", "15s"),
            (" 1M ", "1m"),
            ("45S", "45s"),
            ("250ms", "250ms"),
            ("90s", "90s"),
            ("OFF", "off"),
        ] {
            assert_eq!(parse_reindex_delay(raw).as_deref(), Ok(want), "{raw}");
        }
    }

    #[test]
    fn parse_reindex_delay_rejects_invalid() {
        for raw in [
            "",
            "0",
            "0s",
            "-5s",
            "10",
            "s",
            "1h",
            "abc",
            "1.5s",
            "99999999999999999999s",
        ] {
            assert!(parse_reindex_delay(raw).is_err(), "{raw}");
        }
    }

    #[test]
    fn mcp_register_writes_reindex_delay() {
        let dir = temp_project_dir("delay-write");
        mcp_register(&dir, Some("s".to_string()), Some("30S".to_string())).expect("register");
        let args = registered_args(&dir, "s");
        assert_eq!(&args[2..], ["--reindex-delay", "30s"]);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn mcp_register_preserves_and_replaces_reindex_delay() {
        let dir = temp_project_dir("delay-persist");
        let reg = |d: Option<&str>| {
            mcp_register(&dir, Some("s".to_string()), d.map(str::to_string)).expect("register")
        };
        reg(Some("1m"));
        reg(None);
        assert_eq!(&registered_args(&dir, "s")[2..], ["--reindex-delay", "1m"]);
        reg(Some("off"));
        reg(None);
        assert_eq!(&registered_args(&dir, "s")[2..], ["--reindex-delay", "off"]);
        reg(Some("15s"));
        let args = registered_args(&dir, "s");
        assert_eq!(args.iter().filter(|a| *a == "--reindex-delay").count(), 1);
        assert_eq!(&args[2..], ["--reindex-delay", "15s"]);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn mcp_register_invalid_delay_writes_nothing() {
        let dir = temp_project_dir("delay-invalid");
        let err = mcp_register(&dir, None, Some("0s".to_string()));
        assert!(err.is_err());
        assert!(!dir.join(".mcp.json").exists());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn mcp_register_without_flag_has_no_delay_args() {
        let dir = temp_project_dir("delay-none");
        mcp_register(&dir, Some("s".to_string()), None).expect("register");
        assert_eq!(registered_args(&dir, "s").len(), 2);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn mcp_register_strips_windows_verbatim_path_prefix() {
        let dir = temp_project_dir("verbatim-path");

        mcp_register(&dir, Some("my-server".to_string()), None).expect("register should succeed");

        let contents = fs::read_to_string(dir.join(".mcp.json")).expect("config should exist");
        assert!(
            !contents.contains(r"\\?\"),
            "config should not contain the Windows verbatim-path prefix, got: {contents}"
        );

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn exclusion_command_names_and_legacy_aliases_parse() {
        for name in ["init-mctignore", "ignore-init"] {
            assert!(matches!(
                Cli::try_parse_from(["mct-cli", name]).unwrap().command,
                Command::IgnoreInit { .. }
            ));
        }
        for name in ["git-exclusions-init", "gitignore-init"] {
            assert!(matches!(
                Cli::try_parse_from(["mct-cli", name]).unwrap().command,
                Command::GitignoreInit
            ));
        }
    }

    #[test]
    fn ignore_init_creates_starter_file() {
        let dir = temp_project_dir("init-mctignore-new");

        ignore_init(&dir, false).expect("ignore_init should succeed");

        let contents =
            fs::read_to_string(dir.join(mct_index::IGNORE_FILE_NAME)).expect("file should exist");
        assert_eq!(contents, mct_index::IGNORE_FILE_TEMPLATE);

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn ignore_init_does_not_overwrite_an_existing_file() {
        assert_existing_ignore("init-mctignore-existing", false, "*.md\n");
    }

    #[test]
    fn ignore_init_with_import_gitignore_activates_the_directive() {
        let dir = temp_project_dir("init-mctignore-import-gitignore");

        ignore_init(&dir, true).expect("ignore_init should succeed");

        let contents =
            fs::read_to_string(dir.join(mct_index::IGNORE_FILE_NAME)).expect("file should exist");
        assert!(
            contents
                .lines()
                .any(|line| line == mct_index::GITIGNORE_IMPORT_DIRECTIVE),
            "expected an active (uncommented) directive line, got: {contents}"
        );
        assert_eq!(
            mct_index::read_ignore_file(&dir),
            Vec::<String>::new(),
            "the directive alone (no other patterns, no .gitignore yet) should add nothing"
        );

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn ignore_init_without_the_flag_never_touches_an_existing_file() {
        assert_existing_ignore("init-mctignore-no-flag-existing", false, "*.md\n");
    }

    #[test]
    fn ignore_init_import_gitignore_flag_activates_the_directive_on_an_existing_file() {
        assert_existing_ignore(
            "init-mctignore-import-gitignore-existing",
            true,
            "*.md\n@import-gitignore\n",
        );
    }

    fn assert_existing_ignore(tag: &str, import_gitignore: bool, expected: &str) {
        let dir = temp_project_dir(tag);
        fs::write(dir.join(mct_index::IGNORE_FILE_NAME), "*.md\n")
            .expect("seed existing ignore file");

        ignore_init(&dir, import_gitignore).expect("ignore_init should succeed");

        let contents =
            fs::read_to_string(dir.join(mct_index::IGNORE_FILE_NAME)).expect("file should exist");
        assert_eq!(contents, expected);

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn ignore_init_import_gitignore_flag_is_idempotent_on_an_existing_file() {
        let dir = temp_project_dir("init-mctignore-import-gitignore-idempotent");
        fs::write(dir.join(mct_index::IGNORE_FILE_NAME), "*.md\n")
            .expect("seed existing ignore file");

        ignore_init(&dir, true).expect("first ignore_init should succeed");
        let first =
            fs::read_to_string(dir.join(mct_index::IGNORE_FILE_NAME)).expect("file should exist");
        ignore_init(&dir, true).expect("second ignore_init should succeed");
        let second =
            fs::read_to_string(dir.join(mct_index::IGNORE_FILE_NAME)).expect("file should exist");

        assert_eq!(
            first, second,
            "a second run should not duplicate the directive"
        );

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn gitignore_init_leaves_an_unreadable_gitignore_untouched() {
        let dir = temp_project_dir("git-exclusions-init-non-utf8");
        // A Latin-1 comment: not valid UTF-8, but a perfectly good .gitignore.
        let original = b"# caf\xe9\nnode_modules/\n";
        fs::write(dir.join(".gitignore"), original).expect("seed existing gitignore");

        assert!(gitignore_init(&dir).is_err(), "must refuse, not overwrite");

        let after = fs::read(dir.join(".gitignore")).expect("file should exist");
        assert_eq!(after, original, "the user's rules must survive");

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn gitignore_init_creates_a_new_gitignore_excluding_the_index() {
        let dir = temp_project_dir("git-exclusions-init-new");

        gitignore_init(&dir).expect("gitignore_init should succeed");

        let contents = fs::read_to_string(dir.join(".gitignore")).expect("file should exist");
        assert!(
            contents.lines().any(|line| line.trim() == ".mct-index/"),
            "expected `.mct-index/` in: {contents}"
        );

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn gitignore_init_appends_to_an_existing_gitignore_without_disturbing_it() {
        let dir = temp_project_dir("git-exclusions-init-append");
        fs::write(dir.join(".gitignore"), "node_modules/\n").expect("seed existing gitignore");

        gitignore_init(&dir).expect("gitignore_init should succeed");

        let contents = fs::read_to_string(dir.join(".gitignore")).expect("file should exist");
        assert!(
            contents.contains("node_modules/"),
            "existing entry should survive: {contents}"
        );
        assert!(
            contents.lines().any(|line| line.trim() == ".mct-index/"),
            "expected `.mct-index/` appended, got: {contents}"
        );

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn gitignore_init_is_idempotent() {
        let dir = temp_project_dir("git-exclusions-init-idempotent");

        gitignore_init(&dir).expect("first gitignore_init should succeed");
        let first = fs::read_to_string(dir.join(".gitignore")).expect("file should exist");
        gitignore_init(&dir).expect("second gitignore_init should succeed");
        let second = fs::read_to_string(dir.join(".gitignore")).expect("file should exist");

        assert_eq!(first, second, "a second run should not duplicate the entry");

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn gitignore_init_recognizes_an_already_present_entry() {
        let dir = temp_project_dir("git-exclusions-init-already-present");
        fs::write(dir.join(".gitignore"), "target/\n.mct-index/\n")
            .expect("seed existing gitignore");

        gitignore_init(&dir).expect("gitignore_init should succeed");

        let contents = fs::read_to_string(dir.join(".gitignore")).expect("file should exist");
        assert_eq!(
            contents, "target/\n.mct-index/\n",
            "should not add a duplicate entry"
        );

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_mctignore_pattern_keeps_matching_files_out_of_the_index() {
        let dir = temp_project_dir("mctignore-excludes");
        fs::write(dir.join("lib.rs"), "pub fn add(a: i32) -> i32 { a }\n").unwrap();
        fs::write(dir.join("NOTES.md"), "# notes\n").unwrap();
        fs::write(dir.join(mct_index::IGNORE_FILE_NAME), "*.md\n").unwrap();

        let db_path = dir.join(".mct-index").join("index.sqlite3");
        let registry = build_registry();
        let exclude = ExcludeSet::new(&mct_index::read_ignore_file(&dir));
        let mut index = Index::open(&dir, &db_path, exclude).unwrap();

        let report = index.reindex(&registry, false).unwrap();
        assert_eq!(report.files_parsed, 1, "{:?}", report.issues);

        let status = index.status().unwrap();
        let languages: Vec<&str> = status
            .languages
            .iter()
            .map(|l| l.language.as_str())
            .collect();
        assert_eq!(languages, vec!["rust"]);

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn dead_code_report_applies_review_decisions_only_when_asked() {
        use mct_index::reviews::{Change, Reviews, State};
        use reviewed::Reviewed;

        let dir = temp_project_dir("dead-code-reviewed");
        fs::write(
            dir.join("lib.rs"),
            "pub fn first() {}\npub fn second() {}\npub fn third() {}\n",
        )
        .unwrap();
        let db_path = dir.join(".mct-index").join("index.sqlite3");
        let mut index = Index::open(&dir, &db_path, ExcludeSet::default()).unwrap();
        index.reindex(&build_registry(), false).unwrap();
        let report = |mode: Option<Reviewed>| {
            let output = dir.join("report.csv");
            dead_code_report(&index, None, None, Some(output.clone()), mode).unwrap();
            fs::read_to_string(output).unwrap()
        };
        let before = report(None);

        // Dismiss `second` the way the web does.
        let scan = mct_index::scan_dead_code(&index, None, None).unwrap();
        let findings = mct_index::reviews::dead_code_findings(
            &scan.symbols,
            &scan.candidates,
            &index.file_hashes().unwrap(),
        );
        let target = scan
            .candidates
            .iter()
            .position(|id| scan.symbols[*id].name == "second")
            .unwrap();
        let change = Change {
            state: State::Dismissed,
            note: "kept for the plugin API".into(),
            expected_revision: "none".into(),
        };
        Reviews::load(&dir)
            .save(&findings, target, &change, 1_800_000_000_000)
            .unwrap();

        assert_eq!(report(None), before, "no flag, no change");
        let shown = report(Some(Reviewed::Show));
        assert!(shown.starts_with(
            "project_root,file,function,kind,language,start_line,end_line,review_state\n"
        ));
        assert!(
            shown.contains(",second,function,rust,2,2,dismissed\n"),
            "{shown}"
        );
        assert!(
            shown.contains(",first,function,rust,1,1,unreviewed\n"),
            "{shown}"
        );
        let hidden = report(Some(Reviewed::Hide));
        assert!(!hidden.contains(",second,"), "{hidden}");
        assert_eq!(hidden.lines().count(), 3);
        let only = report(Some(Reviewed::Only));
        assert_eq!(only.lines().count(), 2, "{only}");

        // An unreadable review file hides nothing.
        fs::write(dir.join(".mct-index/reviews.toon"), "version: 2\nbroken").unwrap();
        assert_eq!(report(Some(Reviewed::Hide)).lines().count(), 4);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn dead_code_report_writes_a_csv_row_for_an_unreferenced_function() {
        let dir = temp_project_dir("dead-code-report");
        fs::write(
            dir.join("lib.rs"),
            "pub fn used(a: i32) -> i32 { a }\npub fn unused(a: i32) -> i32 { used(a) }\n",
        )
        .unwrap();

        let db_path = dir.join(".mct-index").join("index.sqlite3");
        let registry = build_registry();
        let mut index = Index::open(&dir, &db_path, ExcludeSet::default()).unwrap();
        index.reindex(&registry, false).unwrap();

        let output = dir.join("report.csv");
        dead_code_report(&index, None, None, Some(output.clone()), None)
            .expect("report should succeed");

        let contents = fs::read_to_string(&output).expect("report should exist");
        let mut lines = contents.lines();
        assert_eq!(
            lines.next().unwrap(),
            "project_root,file,function,kind,language,start_line,end_line"
        );
        let rows: Vec<&str> = lines.collect();
        assert_eq!(
            rows.len(),
            1,
            "expected exactly one candidate, got: {contents}"
        );
        assert!(
            rows[0].contains(",lib.rs,unused,function,rust,"),
            "{}",
            rows[0]
        );
        assert!(
            !contents.contains(",used,"),
            "`used` should not be flagged: {contents}"
        );

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn dead_code_report_adds_the_possible_entry_point_column_only_when_a_candidate_has_one() {
        let listener = "<?php\nnamespace App\\Listeners;\nuse App\\Events\\OrderPlaced;\n\
class NotifyWarehouse\n{\n    public function handle(OrderPlaced $event): void {}\n}\n";
        let report = |name: &str, composer: &str| {
            let dir = temp_project_dir(name);
            fs::write(dir.join("composer.json"), composer).unwrap();
            fs::create_dir_all(dir.join("app/Listeners")).unwrap();
            fs::write(dir.join("app/Listeners/NotifyWarehouse.php"), listener).unwrap();
            let db_path = dir.join(".mct-index").join("index.sqlite3");
            let mut index = Index::open(&dir, &db_path, ExcludeSet::default()).unwrap();
            index.reindex(&build_registry(), false).unwrap();
            let output = dir.join("report.csv");
            dead_code_report(&index, None, None, Some(output.clone()), None).unwrap();
            let contents = fs::read_to_string(&output).unwrap();
            fs::remove_dir_all(&dir).ok();
            contents
        };

        let laravel = report(
            "dead-code-laravel",
            r#"{ "require": { "laravel/framework": "^12.0" } }"#,
        );
        let mut lines = laravel.lines();
        assert_eq!(
            lines.next().unwrap(),
            "project_root,file,function,kind,language,start_line,end_line,possible_entry_point"
        );
        let row = lines.find(|l| l.contains(",NotifyWarehouse,")).unwrap();
        assert!(
            row.contains("possible entry point (laravel, event-listener-discovery)"),
            "{row}"
        );
        assert!(row.contains("Not proven"), "{row}");

        let plain = report(
            "dead-code-not-laravel",
            r#"{ "require": { "symfony/console": "^7.0" } }"#,
        );
        assert_eq!(
            plain.lines().next().unwrap(),
            "project_root,file,function,kind,language,start_line,end_line"
        );
        assert!(plain.contains(",NotifyWarehouse,"), "{plain}");
        assert!(!plain.contains("possible entry point"), "{plain}");
    }

    #[test]
    fn probe_accepts_valid_files_and_reports_syntax_errors() {
        let dir = temp_project_dir("probe");
        let good = dir.join("good.py");
        let bad = dir.join("bad.py");
        fs::write(&good, "def f():\n    return g()\n").expect("write good.py");
        fs::write(&bad, "def f(:\n    pass\n").expect("write bad.py");
        let registry = build_registry();

        assert!(probe(&registry, std::slice::from_ref(&good)).is_ok());
        let err = probe(&registry, &[good, bad]).expect_err("bad.py fails");
        assert!(err.to_string().contains("1 of 2"), "{err}");

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn init_writes_the_obsidian_vault_and_no_obsidian_skips_it() {
        let with = temp_project_dir("obsidian-init");
        fs::write(with.join("lib.rs"), "pub fn add() {}\n").unwrap();
        init_roots(std::slice::from_ref(&with), false, false).unwrap();
        let vault = with.join(".mct-index").join("obsidian");
        assert!(vault.join("index.md").is_file());
        assert!(fs::read_to_string(vault.join("index.md"))
            .unwrap()
            .contains("lib.rs"));
        assert!(mct_obsidian::Manifest::load(&vault)
            .unwrap()
            .notes
            .keys()
            .any(|p| p.starts_with("files/")));

        let without = temp_project_dir("obsidian-init-off");
        fs::write(without.join("lib.rs"), "pub fn add() {}\n").unwrap();
        init_roots(std::slice::from_ref(&without), false, true).unwrap();
        assert!(!without.join(".mct-index").join("obsidian").exists());
        assert!(without.join(".mct-index").exists());

        fs::remove_dir_all(&with).ok();
        fs::remove_dir_all(&without).ok();
    }

    #[test]
    fn a_reindex_updates_the_index_note_and_drops_deleted_files() {
        let dir = temp_project_dir("obsidian-reindex");
        fs::write(dir.join("a.rs"), "pub fn a() {}\n").unwrap();
        fs::write(dir.join("b.rs"), "pub fn b() {}\n").unwrap();
        let registry = build_registry();
        let mut index = Index::open_in_memory(&dir, ExcludeSet::default()).unwrap();
        mct_obsidian::register(&mut index);
        index.reindex(&registry, false).unwrap();
        let vault = mct_obsidian::vault_dir(&dir);
        let find_note = |source: &str| {
            mct_obsidian::Manifest::load(&vault)
                .unwrap()
                .notes
                .keys()
                .find(|p| {
                    p.starts_with("files/")
                        && fs::read_to_string(vault.join(p))
                            .unwrap()
                            .contains(&format!("path: \"{source}\""))
                })
                .map(|p| vault.join(p))
                .unwrap()
        };
        let note = find_note("b.rs");
        assert!(note.is_file());

        fs::write(dir.join("a.rs"), "pub fn a() {}\npub fn a2() {}\n").unwrap();
        fs::remove_file(dir.join("b.rs")).unwrap();
        index.reindex(&registry, false).unwrap();

        let text = fs::read_to_string(find_note("a.rs")).unwrap();
        assert!(text.contains("`a2`"), "{text}");
        assert!(!note.exists());

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_vault_write_failure_is_a_warning_not_a_failed_reindex() {
        let dir = temp_project_dir("obsidian-failure");
        fs::write(dir.join("a.rs"), "pub fn a() {}\n").unwrap();
        // A plain file where the vault directory belongs makes the write fail.
        fs::create_dir_all(dir.join(".mct-index")).unwrap();
        fs::write(dir.join(".mct-index").join("obsidian"), "in the way").unwrap();
        let mut index = Index::open_in_memory(&dir, ExcludeSet::default()).unwrap();
        mct_obsidian::register(&mut index);

        let report = index.reindex(&build_registry(), false).unwrap();
        assert_eq!(report.files_parsed, 1);
        assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
        assert!(
            report.warnings[0].contains("not a directory"),
            "{:?}",
            report.warnings
        );

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn mcp_register_defaults_name_to_root_directory_name() {
        let dir = temp_project_dir("default-name");

        mcp_register(&dir, None, None).expect("register should succeed");

        let contents = fs::read_to_string(dir.join(".mcp.json")).expect("config should exist");
        let json: serde_json::Value = serde_json::from_str(&contents).expect("valid json");
        let expected_name = dir
            .canonicalize()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_string();
        assert!(json["mcpServers"]
            .as_object()
            .unwrap()
            .contains_key(&expected_name));

        fs::remove_dir_all(&dir).ok();
    }
}
