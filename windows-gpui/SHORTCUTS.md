# Keyboard shortcuts — OpenBoard for Windows (GPUI)

They follow the Mac app (`Sources/OpenBoard/AppCommands.swift`). Key mapping:

- **⌘ (Command)** → **Ctrl**
- **⌥⌘** and **⌃⌘** → **Ctrl+Alt** (the two families never use the same letter, so they don't clash)
- **⌃1 … ⌃9** (go to a project) → **Alt+1 … Alt+9**

Shortcuts are defined in `src/app.rs` (`key_bindings`). Those that act on the selected work item, and
bare arrow keys, do nothing while you type in a field.

## File

| Windows | Mac | Action |
|---|---|---|
| Ctrl+N | ⌘N | New work item |
| Ctrl+Shift+N | ⇧⌘N | New project |
| Ctrl+Shift+I | ⇧⌘I | Import… |
| Ctrl+Shift+E | ⇧⌘E | Export everything… |
| Ctrl+, | ⌘, | App settings |
| Ctrl+Q | ⌘Q | Quit |

## Project

| Windows | Mac | Action |
|---|---|---|
| Ctrl+Alt+I | ⌃⌘I | Change icon (opens the project sheet) |
| Ctrl+Alt+R | ⌃⌘R | Rename (project sheet, Name field focused) |
| Ctrl+Shift+T | ⇧⌘T | Theme editor (popover next to the sidebar; Esc or a click outside saves) |
| Ctrl+Alt+, | ⌥⌘, | Project settings |
| Ctrl+Alt+M | ⌃⌘M | New module (Modules page, Name field focused) |
| Ctrl+Alt+E | ⌥⌘E | Export project… |
| Ctrl+Alt+P | ⌥⌘P | Manage projects (Settings: archived projects) |
| Ctrl+Alt+A | ⌃⌘A | Archive project |

## View

| Windows | Mac | Action |
|---|---|---|
| Ctrl+K | ⌘K | Search and command palette |
| Ctrl+0 | ⌘0 | Home |
| Ctrl+1 | ⌘1 | Overview tab |
| Ctrl+2 | ⌘2 | Board tab (clears the label or module filter) |
| Ctrl+3 | ⌘3 | Modules tab |
| Ctrl+4 | ⌘4 | Labels tab |
| Ctrl+Alt+→ / Ctrl+Alt+← | ⌥⌘→ / ⌥⌘← | Next / previous project |
| Ctrl+→ / Ctrl+← | — (two-finger swipe) | Next / previous project (same as Ctrl+Alt+→ / ←) |
| Alt+← / Alt+→ | — | Back / forward through visited pages (also the mouse's thumb buttons); Windows only |
| Ctrl+P | ⌘P | All projects (opens search, which lists projects) |
| Alt+1 … Alt+9 | ⌃1 … ⌃9 | Go to project 1 to 9 |
| Ctrl+Alt+F | ⌥⌘F | Show / hide the page frame |
| Ctrl+S | ⌘S | Show / hide the sidebar |
| Ctrl+L | — | Switch Kanban / List (Windows only) |

## Selected work item

| Windows | Mac | Action |
|---|---|---|
| Ctrl+Shift+R or F2 | ⇧⌘R | Rename |
| Ctrl+] | ⌘] | Next lane |
| Ctrl+[ | ⌘[ | Previous lane |
| Ctrl+Enter | ⌘↩ | Mark as done |
| Ctrl+Shift+A | — (menu only) | Archive (Windows only) |
| Delete | ⌫ / Delete | Delete (asks first) |
| Esc | Esc | Deselect |
| Ctrl+O | ⌘O | Open large: full-size editing window (also the panel's ⤢ button) |

## Notes (Markdown, in the work item panel)

| Windows | Mac | Action |
|---|---|---|
| Ctrl+B | ⌘B | Bold: wraps the selection in `**` |
| Ctrl+I | ⌘I | Italic: wraps the selection in `_` |

## In dialogs and fields

| Key | Action |
|---|---|
| Enter | Confirm: create the work item or project, save a title, add a label |
| Esc | Close search, a dialog, or an edit in progress |
| ↑ / ↓ | Move through search results |

Note: on keyboards with AltGr (French AZERTY, German…), Ctrl+Alt is the same as AltGr. Ctrl+Alt+E
(export project) is also AltGr+E, which types “€” on AZERTY. Not checked: typing “€” in a field might
start the export. The other letters used with Ctrl+Alt (I, R, M, P, A, F, comma) type nothing with
AltGr on AZERTY.
