# AT# IDE — code map

| Path                 | Role                                                                                     |
| -------------------- | ---------------------------------------------------------------------------------------- |
| `src/main.rs`        | Window setup, theme, forces ariadne colours on                                           |
| `src/app/mod.rs`     | `App` state, update loop, shortcuts, actions (open / save / close / run)                 |
| `src/app/chrome.rs`  | Menu bar, status bar                                                                     |
| `src/app/sidebar.rs` | Activity bar, explorer                                                                   |
| `src/app/editor.rs`  | Editor tabs, breadcrumbs, code view with gutter                                          |
| `src/app/panel.rs`   | Bottom panel: Sortie (interactive output), Problèmes, Terminal                           |
| `src/app/dialogs.rs` | Unsaved-changes dialogs (close a tab, quit the app)                                      |
| `src/app/helpers.rs` | Shared UI helpers for the above                                                          |
| `src/tab.rs`         | `Tab` and the rule for which tab stays active after a close                              |
| `src/project.rs`     | `folder_name`, `initial_folder` (CLI argument, else last folder, else cwd)               |
| `src/explorer.rs`    | Cached, expandable folder tree for the sidebar                                           |
| `src/settings.rs`    | Remembers the last opened folder in the user's config directory                          |
| `src/runner.rs`      | Runs a program on a worker thread; streams output, blocks on `LIRE` until the UI answers |
| `src/reports.rs`     | Builds ariadne reports as coloured strings (mirrors `atsharp::diagnostics`)              |
| `src/ansi.rs`        | ANSI colour codes -> egui text                                                           |
| `src/terminal.rs`    | PTY + vt100 emulator, keyboard mapping, rendering                                        |
| `src/highlighter.rs` | Tokeniser and egui layout for syntax colours                                             |
| `src/theme.rs`       | Palette, global style, fonts                                                             |
| `src/widgets.rs`     | Painted icons, list rows, panel tabs                                                     |

Child modules of `app` can use `App`'s private fields; the `draw_*` methods are
`pub(super)` so `update` can call them.

Run `cargo test` (41 tests, including real programs through the interpreter),
`cargo clippy --all-targets` and `cargo fmt` before committing.
