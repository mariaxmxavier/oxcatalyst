# codex

Codex home-directory image: config, hooks, agents.

* [agents/](agents/index.md) - Codex custom-agent TOML rendered from shared/agents.
* [hooks/](hooks/index.md) - Codex adapter that runs the shared hook checks.
* [schemas/](schemas/index.md) - Vendored Codex hook input and output JSON schemas.
* [config.schema.json](config.schema.json.md) - Vendored Codex config.toml JSON schema used to validate harnesses/codex/config.toml.
* [config.schema.source.json](config.schema.source.json.md) - Records the openai/codex release the vendored config schema came from.
* [config.toml](config.toml.md) - Codex user configuration, installed as a regenerated copy at $CODEX_HOME/config.toml.
* [harness.toml](harness.toml.md) - Image of the Codex home directory that `oxcatalyst apply codex` and `clean` enforce.
* [hooks.json](hooks.json.md) - Codex hook registrations rendered from shared/hooks/inventory.yaml; do not edit.
* [README.md](README.md) - The Codex user home is `$CODEX_HOME`, or `~/.codex` when that variable is unset.
