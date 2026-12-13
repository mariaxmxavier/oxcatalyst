---
okf_version: "0.3"
type: guide
title: Windows Zoetrope plugin
description: Herdr plugin that opens a Zoetrope execution graph for the focused Claude or Codex pane, built for Windows.
resource: harnesses/herdr/zoetrope-plugin/
---
# Windows Zoetrope plugin

Herdr plugin that opens a [Zoetrope](https://github.com/furkankly/zoetrope) execution graph for the focused Claude or Codex pane. It mirrors upstream's bash plugin (`herdr-plugin/herdr/{pane,open,resolve}.sh`) as one Rust binary, declared for Windows only.

## Build and link

`oxcatalyst install` runs the link step below for you. To link by hand:

```powershell
cargo build --release --manifest-path harnesses/herdr/zoetrope-plugin/Cargo.toml
herdr plugin link C:\repos\config\oxcatalyst\harnesses\herdr\zoetrope-plugin
```

The manifest's commands run `target/release/zoetrope-plugin.exe` relative to the plugin folder, so the release build must exist before Herdr runs an entry.

## Entries and actions

| Entry | Command | Behaviour |
| --- | --- | --- |
| pane `graph` | `zoetrope-plugin.exe pane` | Reads the focused pane id from `HERDR_PLUGIN_CONTEXT_JSON`, calls `pane get` through `HERDR_BIN_PATH`, requires an agent session of kind `id` for `claude` or `codex`, then runs `zoe --provider <agent> --follow <session id>`. |
| action `open` | `zoetrope-plugin.exe open` | Closes the plugin's own pane when the focused pane is one (label `zoetrope`, no agent). Otherwise opens the graph pane with `overlay` placement. |
| action `open-split` | `zoetrope-plugin.exe open split` | Same, with `split` placement. |
| action `open-tab` | `zoetrope-plugin.exe open tab` | Same, with `tab` placement. |

On failure the pane entry prints a message and waits for Enter before closing, so the message stays on screen.

Messages cover: no focused pane, no agent session, session not read yet, a pane running another agent, a non-`id` session kind, a Codex pane with `CODEX_HOME` unset, Herdr errors (the `error.message` from Herdr or a non-zero exit), a missing `zoe`, and a failing `zoe`.

## Environment

- `HERDR_BIN_PATH`: Herdr executable, default `herdr`.
- `ZOE_BIN`: Zoetrope executable, default `zoe` on PATH.
- `HERDR_PLUGIN_ID`: plugin id used by `open`, default `oxcatalyst.zoetrope`.
- The plugin does not set `CODEX_HOME` or `HOME`. Oxide owns them: `oxide install` sets `CODEX_HOME` to `%USERPROFILE%\.codex` when it is unset, and `oxide-shell doctor codex --fix` does the same. If `CODEX_HOME` is unset for a Codex pane, the pane shows `CODEX_HOME is not set for this Codex pane; run oxide-shell doctor codex --fix and restart the terminal` and `zoe` is not started.

## Tests

```powershell
cargo test --manifest-path harnesses/herdr/zoetrope-plugin/Cargo.toml
```

`tests/cli.rs` runs the built binary against stub `herdr.cmd` and `zoe.cmd` scripts in a temporary directory.
