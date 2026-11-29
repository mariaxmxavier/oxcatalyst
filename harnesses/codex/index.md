# codex

Codex home-directory image: config, hooks and agents.

* [agents/](agents/index.md) - Codex custom-agent TOML rendered from ai/shared/agents.
* [hooks/](hooks/index.md) - Codex adapter that runs the shared hook checks.
* [schemas/](schemas/index.md) - Vendored Codex hook input and output JSON schemas.
* [config.toml](config.toml.md) - Codex user configuration, installed as a regenerated copy at $CODEX_HOME/config.toml.
* [harness.toml](harness.toml.md) - Image of the Codex home directory that `dotfiles codex apply` and `clean` enforce.
* [hooks.json](hooks.json.md) - Codex hook registrations rendered from ai/shared/hooks/inventory.yaml; do not edit.

## Documents

* [README.md](README.md) - Repository Markdown (not an OKF concept).
