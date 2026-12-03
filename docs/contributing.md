# Contributing

## Checks

A change passes the checks `.gitea/workflows/ci.yml` runs, in this order of cost. [Testing](testing.md) lists every test command and CI step.

| Check | Command |
|---|---|
| line endings | the repository is LF (`.gitattributes`); no file is stored with CRLF |
| dependencies | `cargo deny check` |
| format | `cargo fmt --check` |
| lint | `cargo clippy --locked --all-targets -- -D warnings` |
| tests | `cargo nextest run --locked` |
| extractor tests | `node --test tools/extract-releases.test.mjs` (Node 22 or later and a Chromium-family browser) |

Dependency advisories are fixed by upgrading the crate, not by an ignore entry in `deny.toml`.

## Rules for changes

- A command's syntax, keywords, help text and output follow what real switches printed, then Cisco's documentation; a capture overrides the documentation. Parser changes must not accept input a real switch rejects or reject input it accepts.
- Grammar and override data in `data/` come from captures and documentation ([Grammars](grammars.md)); change them with `vswitch compile` and `vswitch compile-releases`, not by hand.
- A change to a command, option, key or screen updates the page that documents it, and `docs/*.md` is checked by a test against the list's keys.
- A change to the screens redraws the README's screenshots with `cargo test --test terminal_audit screens -- --ignored`.
- Commit messages follow Conventional Commits: `type(scope): description`, imperative, lowercase, no trailing period.
- Configurations and logs are swept of passwords and secrets before they enter the repository (`vswitch sweep`), and `data/corpus.json.gz` holds no address, MAC address or serial number.
