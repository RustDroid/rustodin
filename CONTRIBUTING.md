# Contributing

Thank you for helping. You do not need to know Rust.

## Without writing code

| What | How |
| :--- | :--- |
| Test a device | [Read-only steps](docs/compatibility/README.md). This is what the project needs most |
| Report a problem | [Bug report](https://github.com/RustDroid/rustodin/issues/new?template=bug_report.yml), with the support report that Rustodin creates |
| Suggest something | [Feature request](https://github.com/RustDroid/rustodin/issues/new?template=feature_request.yml) |
| Translate | Copy `locales/en-US` and `guides/en-US` to a folder with your language, translate, and open a pull request. Registering the language in the code can be left to a maintainer |
| Correct the protocol notes | [PROTOCOL.md](PROTOCOL.md) says what is uncertain. Bring a source |

## With code

1. Open an issue first if the change is large.
2. Fork the repository, and create a branch from `main`.
3. Make the change, with a test that fails without it.
4. Run the checks:

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python3 scripts/check_locales.py
python3 scripts/generate_docs.py --check
python3 scripts/check_docs.py
```

5. Open a pull request and fill in the template.

[ARCHITECTURE.md](ARCHITECTURE.md) explains where things are. [testing.md](docs/development/testing.md) explains the simulator and the tests of the interface.

## Rules

**Safety comes first**

- Never send a command to a device whose effect is not documented by a source you can cite.
- Never add an automatic retry of a write.
- Never report as verified something that was not.
- No test may write to a physical device.
- No bypass of FRP, Knox, KG, RMM, Secure Boot, signatures or administrator locks.

**Code**

- Rules live below the interface. If the command line could skip it, it is in the wrong place.
- No `unwrap` or `expect` outside tests. No `unsafe`.
- Parsers check a length before they use it, and get a fuzz target.
- Comments say why, not what.

**Text**

- Every text shown to the user is in `locales/`, in both languages, without jargon that is not explained.
- An error needs a code, a cause and something the user can do.

## License of contributions

Rustodin is under the [MIT License](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE), at the choice of whoever uses it. Unless you explicitly state otherwise, any contribution you intentionally submit for inclusion in the project, as defined in the Apache License 2.0, is licensed under both, without any additional terms or conditions.
