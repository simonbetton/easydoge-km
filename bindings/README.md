# Bindings

These packages are façades over the Rust `easydoge-km` core crate.

- `uniffi/easydoge_km.udl` is a reference sketch, not a binding-generation input. The authoritative contract is the UniFFI proc-macro API in `crates/easydoge-km-ffi/src/lib.rs`.
- `swift/` is the Swift Package surface for iOS 16+ and macOS 13+.
- `kotlin/` is the Android/Kotlin package surface.
- `expo/` is the Expo Modules API package surface.

Swift, Kotlin, and Expo expose the operations listed in the [API guide](../docs/API.md), including message signing, P2PKH transaction signing, signing envelopes, multisig descriptors, and transaction composition. The Expo bridge is handwritten; platform storage is implemented in Swift/Kotlin, not Rust.

Standalone Android apps receive JNA's Android AAR through their Gradle project dependency. JVM tests use the desktop JNA JAR. Run `./scripts/verify-android-consumer.sh` after building the Android Rust libraries. The fixture assembles a standalone arm64 APK and checks it contains both `libeasydoge_km_ffi.so` and `libjnidispatch.so`.

Regenerate UniFFI sources with:

```sh
./scripts/generate-bindings.sh
```

Scratch output is written to `bindings/generated/`. The package surfaces under `swift/` and `kotlin/` include the generated source files that are needed by consumers.

`./scripts/verify.sh` runs the generator with `--check`, which fails when a regenerated file is untracked or differs from the git index. After changing the FFI surface or the UniFFI version, regenerate, review the diff, and stage the files listed by `./scripts/generate-bindings.sh --print-committed-paths`. The generator uses the UniFFI version recorded in `Cargo.lock`.

## Integration status

Native macOS hosts using `KeychainWalletSecretStore` need to run in a user login context with a signed host and the entitlements for its data-protection Keychain access group. Existing file-based handles use the explicit recovery flow described in the security model. [Apple’s macOS Keychain guide](https://developer.apple.com/documentation/technotes/tn3137-on-mac-keychains)

- The Swift package links `easydoge_km_ffi` using the workspace's `target/debug` path. Build the host library before local tests. An iOS app needs a library built for its device/simulator target and appropriate linking; the XCFramework helper does not automatically install a SwiftPM binary target.
- The Kotlin library targets Android API 24+ and compiles against SDK 36.1. `scripts/build-android-native-libs.sh` writes ARMv7, ARM64, x86, and x86_64 libraries into its `src/main/jniLibs` directory. JVM tests use the host Rust library. It depends on `androidx.biometric:biometric:1.4.0` for `BiometricPromptWalletAuthenticator`, so consuming builds must have AndroidX enabled and host the prompt in a `FragmentActivity`.
- Expo requires a custom native build (a development build or EAS build); Expo Go is unsupported. `scripts/pack-expo-package.sh` produces a self-contained npm tarball: at pack time the compiled JavaScript, the Swift and Kotlin wrappers, the generated UniFFI sources, the XCFramework, and `jniLibs` for four Android ABIs are vendored into git-ignored directories under `bindings/expo` (`build/`, `ios/vendor/`, `android/vendor/`). iOS autolinks three pods from the package, `EasyDogeKMFFI` (Swift module `easydoge_km_ffi`), `EasyDogeKM`, and `EasyDogeKMExpo`, and needs an iOS 16.4 deployment target. Android builds one Gradle project that compiles the vendored Kotlin sources and links JNA and `androidx.biometric`. Hosts need Expo SDK 53 or newer. `scripts/verify-expo-native.sh` builds the packed module inside a minimal Expo SDK 58 host app ([fixture manifest](../tools/expo-fixture/package.json)) for iOS and Android; older SDKs in the supported range are not built by this repository's checks.
- The workspace suite checks Swift/Kotlin wrappers and numeric wire codecs, plus Expo TypeScript. It does not compile the Expo native modules; `scripts/verify-expo-native.sh` and the `Expo Native` CI workflow compile and link them in a host app. Nothing runs an Expo app or tests Keychain/Keystore flows on devices.

A native iOS app that offers Face ID wallet export must set `NSFaceIDUsageDescription` in its target's `Info.plist`. Give users a purpose string that explains why the app needs Face ID to unlock the wallet. [Apple Keychain authentication guide](https://developer.apple.com/documentation/localauthentication/accessing-keychain-items-with-face-id-or-touch-id)

See the [storage boundaries](../docs/SECURITY_MODEL.md#storage-boundaries) before relying on stored-wallet handles. Kotlin apps use the persistent Android repository; `inMemory()` does not survive process death.
