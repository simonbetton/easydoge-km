# Contributing

Thank you for working on EasyDoge KM. This SDK handles wallet key material, so contributions need to keep API parity, test evidence, and security boundaries explicit.

## Development Setup

Install:

- Rust 1.91 or newer (workspace MSRV) with `rustfmt` and `clippy`
- Swift 6 or newer for the Swift package checks
- JDK 17 for Android/Kotlin checks
- Node.js 20 or newer and pnpm for Expo TypeScript and bitcoinjs cross-checks
- Bash and ripgrep for the verification scripts
- Android SDK platform 36.1, with `ANDROID_HOME` or `bindings/kotlin/local.properties` pointing to the SDK

Run the full suite on macOS with an Apple development toolchain: the Swift storage implementation imports Security and LocalAuthentication. The Android NDK and `cargo-ndk` are needed only for native Android artifact builds and for `./scripts/verify-expo-native.sh`, which also needs CocoaPods and network access.

Then run:

```sh
./scripts/verify.sh
```

This regenerates the committed UniFFI sources and fails if the result differs from what is staged or committed. After an intentional change to the FFI surface (`crates/easydoge-km-ffi/src/lib.rs`) or to the UniFFI version, run `./scripts/generate-bindings.sh`, review the diff, and stage the regenerated files with `git add -- $(./scripts/generate-bindings.sh --print-committed-paths)` before re-running the suite. In this suite Expo verification is TypeScript-only; `./scripts/verify-expo-native.sh` compiles the native Expo modules, and device storage/authentication flows require separate integration tests. Kotlin tests use the host Rust library, not an Android device. The suite syntax-checks every script under `scripts/`.

To compile the Expo native modules, run `./scripts/verify-expo-native.sh` (add `ios` or `android` to build one platform). It builds the Rust libraries for every Apple slice and Android ABI, packs `@easydoge/km-expo`, installs the tarball into a throwaway copy of the fixture app in `tools/expo-fixture` (Expo SDK 58, [fixture manifest](tools/expo-fixture/package.json)) under `dist/expo-fixture`, and builds that app for the iOS simulator, an unsigned iOS device target, and an Android debug APK. It needs macOS with Xcode, CocoaPods, JDK 17, the Android SDK and NDK, `cargo-ndk`, and network access, takes several minutes, and is not part of `./scripts/verify.sh`. The `Expo Native` CI workflow runs it for pull requests that touch `bindings/`, `crates/`, `scripts/`, or the fixture, and for every push to `main`.

## CI security checks

On pull requests and pushes to `main`, [CI](.github/workflows/ci.yml) runs two checks alongside the workspace suite.

- Semgrep scans the repository with the `p/default` and `p/rust` registry rules. Findings rated `ERROR`, `HIGH`, or `CRITICAL` fail the check.
- zizmor audits workflows and local actions offline. Invalid inputs and findings of medium severity or higher fail the check.

To reproduce these checks locally, run the corresponding workflow commands from the repository root with `pipx` and `jq` installed and `RUNNER_TEMP` set to a temporary directory.

## Development Rules

- Use TDD for behavior changes. Add or update a failing public-interface test first, then implement the smallest change that makes it pass.
- Keep Rust as the canonical implementation. Swift, Kotlin, Expo, CLI, and TUI behavior must call or mirror the same Rust-backed API surface.
- Keep the bitcoinjs cross-check harness independent of the Rust implementation. `test-vectors/cross-check.json` should describe inputs only; derived keys, addresses, and WIFs must be computed fresh by both engines.
- Do not add APIs that imply seed phrases can be recovered from xprivs. BIP39 seed phrase to xpriv is one-way.
- Keep secret material out of logs, test names, panic messages, screenshots, and issue comments.
- Prefer deterministic test vectors under `test-vectors/` for parity behavior.
- Update `docs/API.md`, `docs/SECURITY_MODEL.md`, and `CHANGELOG.md` when public behavior changes.
- Keep native build inputs pinned. Do not replace `bindings/kotlin/gradlew` with the stock Gradle wrapper, commit `gradle-wrapper.jar`, or use dynamic dependency versions (`+`, `latest.release`, snapshots) in Gradle build files. Change the Gradle version with the procedure in [docs/RELEASE.md](docs/RELEASE.md#pinned-build-inputs).

## Pull Request Checklist

- `./scripts/verify.sh` passes locally.
- Regenerated UniFFI sources are committed whenever the FFI surface or the UniFFI version changes.
- New public behavior has tests.
- The README or docs describe any new public API.
- No generated build outputs, local caches, or native binaries are included unless part of a documented release artifact.
- Security-relevant changes explain the threat model and user-visible impact.
