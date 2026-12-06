# semantic-diff cli [FORK]

This repo contains the cli app for semantic-diffing packed with new features useful when reviewing code.

List of features I plan to add to semantic-diff in no particular order

- [x] Add a nix flake for easy building/running
- [x] Hide/show side menu
- [x] Directly compare the branch to current default branch if no flag
- [x] View full file shortcut
- [x] Sidebar display with nested folders
- [x] Search through file in the diff panel
- [x] Codex support 
- [x] Make the AI grouping summary threshold configurable
- [x] Add support to preview mermaid diagrams in .md files (requires mmdc)
- [x] Add rex terminal support for mermaid diagrams in .md previews 
- [x] Do not load AI review on start
- [x] Add support for the local review.md
- [x] Add cli option for review file path
- [ ] Fix cached display (it shows up in unrelevant branch)
- [ ] Add a fullscreen diagram viewer with zoom, scrolling, and Mermaid source copying
- [ ] Add mouse support
- [ ] Add "all changes" menu item at the bottom of AI review
- [ ] Performance, architecture and compilation advancements
- [ ] Support larger diffs: configurable timeouts, richer hunk context, and better reporting of omitted content or incomplete grouping
- [x] Display spinner while AI is reviewing the code
- [ ] Introduce questions about AI review
- [x] Introduce Mermaid support for AI results
- [ ] Browse the local file in system editor
- [ ] Post comment using gh tool directly from the cli


[![Crates.io](https://img.shields.io/crates/v/semantic-diff)](https://crates.io/crates/semantic-diff)
[![Homebrew](https://img.shields.io/crates/v/semantic-diff?label=homebrew)](https://github.com/alankyshum/homebrew-tap)

A terminal diff viewer with AI-powered semantic grouping. Built with Rust and [ratatui](https://ratatui.rs).

Groups your git changes by *meaning* — not just by file path — giving real-time visibility into what's being changed and why.

## Why

AI coding agents like Claude Code, Codex, Cursor, and Copilot generate code faster than you can review it. The bottleneck has shifted from *writing* code to *understanding what changed*.

> *"Claude Code has absolutely zero features that help me review code or do anything else than vibe-coding and accept changes as they come in"*
> — [Hacker News](https://news.ycombinator.com/item?id=46207784)

> *"You can't review code being generated faster than you can read it"*
> — [Hacker News](https://news.ycombinator.com/item?id=45424824)

> *"The diff shows what changed, but not why"*
> — [Hacker News](https://news.ycombinator.com/item?id=47322623)

> *"CLI based tools (eg. git diff) are just generally inferior to visual integrated code review tools"*
> — [Hacker News](https://news.ycombinator.com/item?id=46600362)

Developers moving to terminal-first workflows (Ghostty + tmux + Claude Code) gain speed but lose the review capabilities IDEs provide. `semantic-diff` fills that gap — a terminal-native TUI that groups your changes by *intent*, not just by file.

### How semantic-diff is different

| Tool | Semantic grouping | Terminal TUI | AI-powered | Review-time |
|------|:-:|:-:|:-:|:-:|
| **semantic-diff** | Yes | Yes | Yes | Yes |
| [Difftastic](https://github.com/Wilfred/difftastic) | No | Yes | No | Yes |
| [Delta](https://github.com/dandavison/delta) | No | Yes | No | Yes |
| [Deff](https://github.com/flamestro/deff) | No | Yes | No | Yes |
| [Crit](https://github.com/kevindutra/crit) | No | Yes | No | Yes |
| [Gnosis](https://github.com/oddur/gnosis) | Yes | No (Electron) | Yes | Yes |
| [VibeGit](https://github.com/mwufi/vibegit) | Yes | No | Yes | No (commit-time) |
| [LightLayer](https://github.com/lightlayer-dev/lightlayer) | Yes | No (web) | Yes | Yes |
| [Plandex](https://github.com/plandex-ai/plandex) | No | Yes | Yes | Yes |

No other tool combines **semantic grouping by intent** + **terminal-native TUI** + **AI-powered analysis** at **review time**.

## Demo

https://github.com/user-attachments/assets/49f7f3cf-a72c-47f6-9313-fdf0e2000db8

## Features

- **Hunk-level semantic grouping** — AI clusters related hunks across files by intent (e.g. "Auth refactor", "Test coverage"), not just file-level grouping
- **Multi-backend AI** — Supports Claude CLI and GitHub Copilot CLI (`copilot --yolo`), with configurable preference and automatic fallback
- **Markdown preview** — Press `p` to toggle rendered preview for `.md` files (headings, tables, code blocks, lists, links, blockquotes)
- **Mermaid diagram rendering** — Renders mermaid code blocks as inline images in terminals that support it (iTerm2, Kitty, Ghostty); falls back to styled source in multiplexers
- **Configurable** — `~/.config/semantic-diff.json` with JSONC comment support, model selection, and intelligent cross-backend model mapping
- **Grouping cache** — Cached in `.git/semantic-diff-cache.json` keyed by diff hash; instant reload when nothing changed
- **Syntax-highlighted diffs** — Powered by syntect with word-level inline highlighting
- **Collapse/expand** — Toggle files, hunks, and semantic groups
- **File tree sidebar** — Changed files organized by semantic group with per-hunk stats
- **Group-aware diff filtering** — Select a file or group in the sidebar to filter the diff view to only those changes
- **Hook-triggered refresh** — Auto-updates when Claude Code edits files (via SIGUSR1)
- **Help overlay** — Press `?` to see all keybindings
- **Text wrapping** — Long diff lines flow with the terminal width
- **Progressive enhancement** — Shows ungrouped diff immediately, regroups when AI responds
- **Graceful degradation** — Works without any AI CLI (falls back to ungrouped view)

## Install

### Homebrew (macOS)

```bash
brew install alankyshum/tap/semantic-diff
```

### Cargo (crates.io)

```bash
cargo install semantic-diff
```

### Build from source

```bash
git clone https://github.com/alankyshum/semantic-diff
cd semantic-diff
cargo build --release
# Binary at target/release/semantic-diff
```

## Usage

```bash
# Run in any git repo with uncommitted changes
semantic-diff
```

### Keybindings

| Key | Action |
|-----|--------|
| `j/k`, `↑/↓` | Navigate up/down |
| `←/→` | Navigate and collapse/expand nodes in the sidebar |
| `Enter` | Sidebar: select file/group · Diff: toggle collapse |
| `Tab` | Switch focus between tree sidebar and diff view |
| `b` | Show/hide the sidebar |
| `a` | Refresh the current diff, then request AI grouping and reviews |
| `p` | Toggle markdown preview (.md files) |
| `f` | Toggle full-file context in the raw diff panel |
| `/` | Sidebar: filter filenames · Diff panel: search text |
| `n/N` | Raw diff panel: next/previous matching line in text search; matching file for filename search |
| `g/G` | Jump to top/bottom |
| `Ctrl+d/u` | Move half a page down/up in the diff, preview, or review panel |
| `R` | Force-refresh the selected group's review while the review panel is focused |
| `y` | Copy the selected group's review as Markdown while the review panel is focused |
| `,` | Open settings |
| `d` | Toggle dark/light theme while settings are open |
| `?` | Show shortcut help |
| `Escape` | Cancel search input, close settings, or clear active search/filter; otherwise quit |
| `q` | Quit |

AI grouping and reviews start when you press `a`; they do not run automatically
at startup. Press any key to close shortcut help.

### Search in the diff panel

Focus the diff panel with `Tab`, press `/`, type text, and press `Enter` to
jump to the first matching line at or after your selection. Matches highlight
as you type. Search is literal and case-sensitive, and covers added, removed,
and context lines in the current file/group selection. Without a selection,
it searches all files shown in the diff panel.

Use `n` and `N` to move between matching lines, wrapping at either end.
Collapsed files and hunks expand when you jump to a match. The bottom bar
shows the query and matching-line count, or `No matches`. Use `f` to load
full-file context when you need to search beyond the diff hunks.

`Esc` cancels a search draft; after confirming, it clears the text search
without clearing the selected file/group. An empty query followed by `Enter`
also clears text search. Starting text search from a Markdown preview or
group review switches to the raw diff. With the sidebar focused, `/` keeps
its existing filename-filter behavior.

### Configuration

On first run, a default config is created at `~/.config/semantic-diff.json`:

```jsonc
{
  // AI grouping summary threshold in bytes; must be greater than zero.
  // Defaults to 8000. Output may exceed this threshold.
  "max_summary_bytes": 8000,

  // Which AI CLI to prefer: "codex", "claude", or "copilot"
  // Falls back to another installed CLI; default order: codex > claude > copilot
  // "preferred-ai-cli": "claude",

  "codex": {
    // Exact model ID; omit to use your Codex default.
    // "model": "your-exact-model-id",
    "reasoning_effort": "high"
  },
  "claude": {
    // Model: "haiku" (fast, default), "sonnet" (balanced), "opus" (powerful)
    // Cross-backend models mapped automatically (gemini-flash → haiku)
    "model": "haiku"
  },

  "copilot": {
    // Model: "gemini-flash" (fast, default), "sonnet", "opus", "haiku", "gemini-pro"
    "model": "gemini-flash"
  }
}
```

`max_summary_bytes` sets the stopping threshold for full and incremental AI
grouping summaries. It defaults to 8000 when omitted or set to `null`. This is
not a strict byte cap: content is appended before some size checks, so summaries
can exceed the threshold. It does not limit the entire AI prompt. Zero is invalid;
the app logs a warning and falls back to the entire default configuration.

Codex model and reasoning effort are independent options. Omit either to use
its Codex default. Effort levels depend on your model and CLI version; the app
passes the configured value directly to Codex. See the [Codex configuration reference](https://learn.chatgpt.com/docs/config-file/config-reference).
Restart `semantic-diff` after changing configuration. Grouping and review caches
include the selected backend, model, effort, and summary threshold, so changing
these settings regenerates results. Older caches without the required settings
are regenerated once.

### Customizing AI reviews

By default, the app uses `review.md` from the directory where you start
`semantic-diff`. To select another file, pass `--review-file PATH` before any Git
arguments, for example `semantic-diff --review-file /path/to/rust-review.md HEAD`.
Relative paths are resolved from the working directory. An explicitly selected
file must be readable UTF-8 text and contain non-whitespace content; otherwise,
startup fails with an error identifying the file, without falling back to `review.md`.

The file supplies the complete instructions for WHY, WHAT, HOW, and VERDICT. No
parent, home, Claude, or Codex skill directories are searched, and no review
instructions are embedded in the binary. Instructions are read again when building
review prompts, so later file errors appear in the review panel. Without the flag,
a missing or invalid local `review.md` does not prevent normal diff viewing.

Keep the section selectors and response formats documented in `review.md`, including
HOW's exact `SKIP` response. Rust code attaches the section selector and group/diff
data; review policy and output instructions live in Markdown. After editing an
active instruction file, use `R` to regenerate a group's cached review. Restart the
app after adding a previously missing `review.md` or changing the working directory.

### Copying AI reviews

With the review panel focused, press `y` to copy the selected group's entire
review as Markdown, including text outside the visible viewport. Loading or
failed sections are marked in the copied text; press `y` again after they finish
to copy the completed review. The bottom bar confirms success or reports an error.

Copy uses `pbcopy` on macOS, or `wl-copy`, `xclip`, or `xsel` on Linux. Normal
terminal mouse selection remains available; application mouse capture is not enabled.

## Requirements

- Rust 1.90+
- Git
- [Mermaid CLI](https://github.com/mermaid-js/mermaid-cli) (optional, for rendering mermaid diagrams in preview — `npm install -g @mermaid-js/mermaid-cli`)
- [Claude CLI](https://claude.ai/download) or [GitHub Copilot CLI](https://github.com/github/copilot-cli) (optional, for semantic grouping)

## License

MIT
