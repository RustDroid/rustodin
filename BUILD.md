# Building

The commands here are the ones that CI runs. See [`ci.yml`](.github/workflows/ci.yml) and [`packages.yml`](.github/workflows/packages.yml).

## Requirements

Rust 1.95 or newer, from [rustup.rs](https://rustup.rs). `rust-toolchain.toml` selects the right one.

| System | Also needed |
| :--- | :--- |
| Windows | Visual Studio Build Tools with "Desktop development with C++" |
| Debian, Ubuntu | `sudo apt install build-essential` |
| Fedora | `sudo dnf install gcc` |
| Arch | `sudo pacman -S base-devel` |
| macOS | `xcode-select --install` |

## Compile and run

```bash
git clone https://github.com/RustDroid/rustodin.git
cd rustodin
cargo run --release -p rustodin-ui
```

| Command | Result |
| :--- | :--- |
| `cargo build --release` | `target/release/rustodin` and `target/release/rustodin-cli` |
| `cargo run -p rustodin-cli -- --help` | Command line |
| `cargo test --workspace` | All tests. No device is needed, and none is touched |
| `cargo clippy --workspace --all-targets -- -D warnings` | Lints, as CI runs them |

A first compilation downloads and builds a few hundred crates. The next ones take seconds.

## Other architectures

| From | To | Command |
| :--- | :--- | :--- |
| Windows x64 | Windows ARM64 | `rustup target add aarch64-pc-windows-msvc`, then `cargo build --release --target aarch64-pc-windows-msvc` |
| macOS | The other processor | `rustup target add x86_64-apple-darwin` or `aarch64-apple-darwin`, then build with `--target` |
| Linux | The other processor | Build on a machine or container with that processor |

## Packages

### Windows

Needs [Inno Setup 6](https://jrsoftware.org/isinfo.php).

```powershell
cargo build --release
mkdir dist
copy target\release\rustodin.exe, target\release\rustodin-cli.exe, LICENSE-MIT, LICENSE-APACHE, README.md dist
& "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" /DVersion=0.1.0 /DArch=x64 /DSource=dist packaging\windows\rustodin.iss
```

The portable package is the same folder with an empty file named `rustodin-portable`.

### Linux

```bash
cargo install --locked cargo-deb cargo-generate-rpm
cargo build --release
cargo deb -p rustodin-ui --no-build --no-strip
packaging/linux/rpm.sh target/
packaging/linux/appimage.sh x86_64 Rustodin-x86_64.AppImage
```

On Arch, `makepkg` in `packaging/arch` builds the commit that is checked out.

The AppImage script downloads two tools of the AppImage project and checks their SHA-256.

### macOS

```bash
cargo build --release
packaging/macos/bundle.sh target/release 0.1.0 Rustodin.dmg
```

Signing and notarization: [release.md](docs/development/release.md).

## Generated files

| File | Command |
| :--- | :--- |
| `ERRORS.md`, `guides/README.md` | `python3 scripts/generate_docs.py` |
| Logo, banner, icons | `python3 scripts/branding.py` |
| Icons of the window | `python3 scripts/icons.py`, with the two files that it asks for |
