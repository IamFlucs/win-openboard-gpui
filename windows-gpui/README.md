# OpenBoard for Windows — GPUI port

A Windows port of [OpenBoard](https://github.com/igorsyrbu/openboard) (Igor Syrbu, MIT): a small, local
project manager for one person, with no account and no cloud.

**[Download the latest Windows build](https://github.com/IamFlucs/win-openboard-gpui/releases/latest)**:
unzip anywhere and run `OpenBoard.exe` (Windows 10/11, x64). Your data lives in
`%APPDATA%\OpenBoard\OpenBoard.sqlite`.

- `core/` is the original Rust core, almost unchanged: models, rules, SQLite, JSON export and import,
  search, the agent command and its MCP server. Three changes for Windows: the default data file is
  `%APPDATA%\OpenBoard\OpenBoard.sqlite`; the agent command is `openboard-cli.exe` (Windows ignores
  case, so `openboard.exe` would collide with the window's `OpenBoard.exe`); and two tests close the
  database before deleting their folder.
- `src/` replaces the Mac's SwiftUI interface with a native [GPUI](https://www.gpui.rs/) window (Zed's
  GPU-rendered UI framework) and [gpui-kit](https://crates.io/crates/gpui-kit) components. Colors,
  status icons and chips live in `src/theme.rs`.

This is an independent port, separate from the upstream C#/WinUI port in [`../windows`](../windows).

## Side by side

Left: the Mac app's own screenshots (`site/shared/shots`). Right: this port on the same demo data
(`OPENBOARD_SEED=demo`), window 1600×928, Windows 11. Dates differ because the shots were taken on
different days. The Windows shots are from the first release (0.1.0); the app has changed since (see
[Features](#features)).

| | macOS (upstream, SwiftUI) | Windows (this port, GPUI) |
|---|---|---|
| **Home** | <img src="../site/shared/shots/home-light.jpg" width="440"> | <img src="shots/home-light.jpg" width="440"> |
| **Home, dark** | <img src="../site/shared/shots/home-dark.jpg" width="440"> | <img src="shots/home-dark.jpg" width="440"> |
| **Overview** | <img src="../site/shared/shots/overview-light.jpg" width="440"> | <img src="shots/overview-light.jpg" width="440"> |
| **Overview, dark** | <img src="../site/shared/shots/overview-dark.jpg" width="440"> | <img src="shots/overview-dark.jpg" width="440"> |
| **Board (Kanban)** | <img src="../site/shared/shots/kanban-light.jpg" width="440"> | <img src="shots/kanban-light.jpg" width="440"> |
| **Board, dark** | <img src="../site/shared/shots/kanban-dark.jpg" width="440"> | <img src="shots/kanban-dark.jpg" width="440"> |
| **Work item panel** | <img src="../site/shared/shots/kanban-inspector-light.jpg" width="440"> | <img src="shots/kanban-inspector-light.jpg" width="440"> |
| **Work item panel, dark** | <img src="../site/shared/shots/kanban-inspector-dark.jpg" width="440"> | <img src="shots/kanban-inspector-dark.jpg" width="440"> |
| **List** | <img src="../site/shared/shots/list-light.jpg" width="440"> | <img src="shots/list-light.jpg" width="440"> |
| **List, dark** | <img src="../site/shared/shots/list-dark.jpg" width="440"> | <img src="shots/list-dark.jpg" width="440"> |
| **Modules** | <img src="../site/shared/shots/modules-light.jpg" width="440"> | <img src="shots/modules-light.jpg" width="440"> |
| **Modules, dark** | <img src="../site/shared/shots/modules-dark.jpg" width="440"> | <img src="shots/modules-dark.jpg" width="440"> |
| **Labels** | <img src="../site/shared/shots/labels-light.jpg" width="440"> | <img src="shots/labels-light.jpg" width="440"> |
| **Labels, dark** | <img src="../site/shared/shots/labels-dark.jpg" width="440"> | <img src="shots/labels-dark.jpg" width="440"> |
| **Ctrl+K command bar ¹** | <img src="../site/shared/shots/command-bar-light.jpg" width="440"> | <img src="shots/command-bar-light.jpg" width="440"> |
| **Ctrl+K search** | <img src="../site/shared/shots/search-results-dark.jpg" width="440"> | <img src="shots/search-results-dark.jpg" width="440"> |
| **New project ²** | <img src="../site/shared/shots/new-project-light.jpg" width="440"> | <img src="shots/new-project-light.jpg" width="440"> |
| **New project, dark** | <img src="../site/shared/shots/new-project-dark.jpg" width="440"> | <img src="shots/new-project-dark.jpg" width="440"> |
| **Settings › Appearance** | <img src="../site/shared/shots/settings-appearance-light.jpg" width="440"> | <img src="shots/settings-appearance-light.jpg" width="440"> |
| **Settings › Appearance, dark** | <img src="../site/shared/shots/settings-appearance-dark.jpg" width="440"> | <img src="shots/settings-appearance-dark.jpg" width="440"> |
| **Theme editor** | <img src="../site/shared/shots/theme-editor-light.jpg" width="440"> | <img src="shots/theme-editor-light.jpg" width="440"> |
| **Theme editor, dark** | <img src="../site/shared/shots/theme-editor-dark.jpg" width="440"> | <img src="shots/theme-editor-dark.jpg" width="440"> |

¹ The Mac command bar offers actions on the selected item (“Move WEB-5 to In Progress”); here it lists
app commands, work items and modules, so the shot searches “new”.
² The shot shows the first release's dialog. New project is now a form in the sidebar, as on the Mac.

Not shown: the Mac's Liquid Glass cards and the two-finger swipe between projects, which this port
only approaches (see [Not ported yet](#not-ported-yet)).

## Features

- **Home**: overdue, due this week, in progress, and each project's progress.
- **Projects as spaces**: the sidebar shows one project at a time (Overview, Board, Modules, Labels,
  archived items, pins), project icons along the bottom, and a color theme per project (up to three
  colors, intensity) behind the window.
- **Kanban or List**: Backlog first, then your lanes; drag and drop cards (the others slide aside, and
  the lane scrolls near its edges); add, rename (double-click), retype, move and delete lanes.
- **Swimlanes**: group the board by module, priority or label (Display menu); dropping a card in a
  cell sets its lane and its module, priority or label.
- **Filters**: four buttons (Type, Priority, Labels, Module), each with its own Clear; type, priority
  and labels take several values. Modules and labels reorder by drag and drop in the sidebar.
- **Work items**: ids like `WEB-12`, 4 types, 5 priorities, colored labels, due dates, modules and
  Markdown notes shown formatted as you type (Ctrl+click opens a link); a details panel with the
  **History** of every change, showing only the words that changed and who made it (an agent's name,
  `cli`, or nothing for you).
- **Git**: link a project to a local repository (Project settings), then a commit to each work item.
  Git completes the hash and gives its date; Copy, View (`git show`) and GitHub links. The repository
  path stays on your computer: exports leave it out.
- **Ctrl+K**: search across all projects and a command palette.
- **Back and forward** between pages with Alt+← / Alt+→ or the mouse's thumb buttons.
- **Data**: one SQLite file, export everything or one project as JSON, import (merge or replace), a
  daily JSON backup in `Backups\` (14 kept).
- **Agents**: `openboard-cli help`, or as an MCP server, `openboard-cli mcp`. The window shows their
  changes within a second (see [AGENTS.md](AGENTS.md)).
- **Settings** in their own window, with search: light, dark or system theme, each with a Soft or
  Bright / Deep style; page frame width, corners and grain; card density; the app icon; backups.
- Light, dark or system theme. Window settings (theme, lanes, sidebar and panel widths, last project)
  are in `settings.json`, next to the data file.

All keyboard shortcuts, with their Mac equivalents: [SHORTCUTS.md](SHORTCUTS.md).

## Build and run

Rust 1.100 or newer (GPUI uses `str::trim_prefix`). `rust-toolchain.toml` pins 1.100.1; rustup installs
it on the first `cargo build`.

```powershell
cd windows-gpui
cargo build --release --workspace
.\target\release\OpenBoard.exe
```

`target\release\` holds `OpenBoard.exe` (the window) and `openboard-cli.exe` (the agent command).
For Claude Code: `claude mcp add openboard -- "<folder>\openboard-cli.exe" mcp`.

Core tests: `cargo test -p openboard-core`.

The UI font is the system's (Segoe UI). If you have Apple's SF Pro Text files, put them in `fonts/`
(`SF-Pro-Text-Regular.otf`, `-Medium`, `-Semibold`, `-Bold`) and the build embeds them; Apple's license
keeps them out of the repository and out of the published builds.

### Trying it without touching your data

- `OPENBOARD_STORE=<file>`: use another data file (the window and `openboard-cli` both read it).
- `OPENBOARD_SEED=1`: fill an empty file with the sample data (`samples/sample-data.json`);
  `OPENBOARD_SEED=demo`: with the three projects of the Mac screenshots.
- `OPENBOARD_TEST_VIEW=items,dark,p1`: open a view at start (`home`, `items`, `list`, `task`,
  `overview`, `modules`, `labels`, `search`, `newtask`, `newproject`, `settings`, `appearance`,
  `theme`, `project`, `light`, `dark`, `pN`, `tN` for its work item N).
- `OPENBOARD_ACTOR=<name>`: the name `openboard-cli` writes in the History (default `cli`).

## Not ported yet

- No two-finger swipe between projects (Shift+wheel over the sidebar instead), no SF Symbols icon
  editor (Mac icons are mapped to close Lucide icons).
- No real Liquid Glass: GPUI on Windows draws with DirectX 11 and has no backdrop blur. Menus and
  buttons use a translucent "glass" fill instead.
- A dragged card does not tilt: GPUI can only rotate SVG images.
- The command bar has no actions on the selected work item.
