# AGENTS.md

Parquet Viewer is a native macOS desktop app. GPUI owns the windows and table, Arrow holds typed data, and DataFusion runs filters, sorts, and aggregations. The [README](README.md) describes the user-facing workflows.

## Maintenance workflow

Parquet Viewer is in maintenance. Record every completed bug fix, feature addition, and documentation change in Git.

1. Before editing, check the current branch, its upstream, and the staged and unstaged changes. Preserve existing work. Use a focused task branch for changes that need independent testing or review. If existing edits overlap the task, use a separate worktree or stage only the relevant hunks.
2. Verify the affected workflow using the checks below. Review the staged diff and commit each independent change with a message that describes what it fixes or adds. Report the commit ID, checks run, and any remaining verification gaps.
3. When asked to push, confirm the destination and use a fast-forward push. If the remote has advanced, fetch, integrate the new commits, and recheck the result. Verify the remote commit after pushing. Use a new corrective commit or `git revert` to undo a published change.
4. Reserve tags for requested releases. Every tag pushed to this repository starts the macOS release workflow. Follow the [release instructions](README.md#publish-a-release) and push only the intended new annotated tag.

## Development commands

Run commands from the repository root on macOS with Xcode Command Line Tools and Rust 1.100 or later. Use the checked-in Cargo lockfile.

| Task | Command |
| --- | --- |
| Launch the viewer | `cargo run --locked` |
| Create a demo with nested cells, images, and audio | `cargo run --locked --example make_demo` |
| Open that demo in the viewer | `cargo run --locked -- target/demo/demo.parquet` |
| Check Rust formatting | `cargo fmt --all -- --check` |
| Run the test suite | `cargo test --locked` |
| Run only localization tests | `cargo test --locked --bin parquet-viewer i18n::` |
| Build the release app and disk image in `dist/` | `scripts/bundle-macos.sh --dmg` |

## Where to make changes

- **Window and table behavior.** Start in [app.rs](src/app.rs) for actions, shortcuts, and window state. Use [table_view.rs](src/table_view.rs) for rendering and [table_interactions.rs](src/table_interactions.rs) for row and column actions.
- **Data processing.** [source_loader.rs](src/source_loader.rs) reads Parquet and [csv_source.rs](src/csv_source.rs) reads delimited text. [engine.rs](src/engine.rs) coordinates queries over the typed snapshots in [columnar.rs](src/columnar.rs).
- **Look and feel.** Reuse the controls in [controls.rs](src/controls.rs) and the colors in [theme.rs](src/theme.rs). The [table list](src/table_list.rs) keeps fixed-height scrolling independent of the row count and delegates wrapped rows to GPUI.

## Data and language conventions

- Keep source files read-only. Use [source_guard.rs](src/source_guard.rs) for output destinations, including paths that can resolve to an input through a symlink or hard link.
- Keep original source row numbers attached through range loads, filters, and sorting. Preserve Arrow types and nullability in typed snapshots and Parquet exports. A canceled or superseded background operation must leave the current result usable.
- Write code comments, documentation, and developer-facing instructions in English. Supply both English and Simplified Chinese for application-owned UI text. Use [i18n.rs](src/i18n.rs) and the existing Chinese catalogs. Translate a label or template before inserting a field name, path, or cell value.

## Verify the affected workflow

For reader or export changes, use the [typed Parquet fixture regression](tests/fixtures/README.md) or the [CSV import checks](examples/check_csv_import.rs). Compare types, values, and source row numbers. For UI changes, exercise the action on the demo through its normal menu, shortcut, or table interaction. For localized controls, switch languages with the relevant panel open. For documentation changes, check the linked paths and compare menu labels and screenshots with the current app.
