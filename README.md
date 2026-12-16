# Arena of Ideas

[The First Battle](DESIGN.md) starts with two creatures and a single exchange.
The last playable 4×3 tabletop is tagged `pre-rebuild-84`.

## Development

Run Rust and Bevy builds and tests on **m4** (`ssh m4`). Keep production dark.

The root package contains the independent Portrait Forge, portrait sheet and
Codex export tools. Its catalogue describes the old prints. The new battle
doesn't use that catalogue. See [the art workflow](art/PORTRAIT_WORKFLOW.md)
for print work and [balance](balance/README.md) for the standalone trials.
