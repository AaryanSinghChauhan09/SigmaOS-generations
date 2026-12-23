# SigmaOS-generations

Immutable system generations for SigmaOS — NixOS-inspired generation
management. Every system state change produces a new `Generation`
recording a label, state hash, and timestamp; activation is an atomic
pointer swap and rollback re-activates an older generation.

- **Category:** System
- **Language:** Rust

## Model

`GenerationDb` is a single JSON document (`generations` map +
`active` pointer + `next_number` + `max_keep`, default 10) written
atomically via tmp+rename (`save`/`load`, default path
`~/.local/share/sigmaos/generations.json`).

- Generation numbers are monotonic and never reused.
- The first generation auto-activates (NixOS first-boot behaviour).
- `remove` refuses to delete the active generation.
- `gc` keeps the active generation plus the `max_keep` newest
  non-active ones and returns the removed numbers.
- `activate`/`rollback` only move the pointer — callers perform the
  actual state switch; this crate tracks intent.

## CLI (`sigma-gen`)

```
sigma-gen list                              # newest first
sigma-gen create <label> <hash> [--note <n>]
sigma-gen activate <number>                 # atomic pointer swap
sigma-gen rollback <number>                 # NixOS-style alias for activate
sigma-gen show <number>                     # full details
sigma-gen remove <number>                   # non-active only
sigma-gen gc                                # prune old non-active gens
sigma-gen status                            # show active generation
sigma-gen set-max-keep <n>                  # gc retention
sigma-gen --db <path> <command>             # override db path
```

## Build & Test

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

Part of the SigmaOS multi-repository component ecosystem.

## What's next

- Declared next milestone: Integration with system profile
- Regression-watch: keep parity audits green, respond to fleet issues, and document behavior changes in `wiki/`.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

## See Also

- [SigmaOS-atomic-root](https://github.com/AaryanSinghChauhan09/SigmaOS-atomic-root) — atomic root updates
- [SigmaOS-rollback](https://github.com/AaryanSinghChauhan09/SigmaOS-rollback) — transactional rollback manager
- [SigmaOS-timeshift](https://github.com/AaryanSinghChauhan09/SigmaOS-timeshift) — system snapshot engine
- [SigmaOS-ISO](https://github.com/AaryanSinghChauhan09/SigmaOS-ISO) — bootable images + installers
