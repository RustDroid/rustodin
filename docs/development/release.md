# Making a release

1. Update `version` in `Cargo.toml` and `_version` in `packaging/arch/PKGBUILD`, and move the entries of `CHANGELOG.md` to the new version.
2. Wait for CI to pass on `main`.
3. Create and push the tag:

```bash
git tag -a v0.1.0-alpha.1 -m "Rustodin 0.1.0-alpha.1"
git push origin v0.1.0-alpha.1
```

4. The [Packages](../../.github/workflows/packages.yml) workflow builds every package, writes `SHA256SUMS.txt`, records where each file was built, and prepares a **draft** release.
5. Download the packages from the draft and open them on a clean machine of each system.
6. Publish the draft.

Anyone can check where a file came from:

```bash
gh attestation verify Rustodin-setup-x64.exe --repo RustDroid/rustodin
```

## Signing on macOS

The app has an ad-hoc signature, enough for Apple Silicon to run it, but Gatekeeper still warns. Removing the warning needs a paid Apple Developer account:

```bash
export SIGNING_IDENTITY="Developer ID Application: Name (TEAMID)"
packaging/macos/bundle.sh target/release 0.1.0 Rustodin.dmg
codesign --sign "$SIGNING_IDENTITY" --timestamp Rustodin.dmg
xcrun notarytool submit Rustodin.dmg --keychain-profile rustodin --wait
xcrun stapler staple Rustodin.dmg
```

`notarytool store-credentials rustodin` creates the profile once. In CI, the certificate and the credentials belong in encrypted secrets, never in the repository.

Rustodin needs no entitlements. The hardened runtime does not restrict USB access outside the sandbox.

## Signing on Windows

SmartScreen warns about programs without a signature or a reputation. With a code signing certificate:

```powershell
signtool sign /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 dist\rustodin.exe dist\rustodin-cli.exe
```

Sign the programs before building the installer, and then the installer.
