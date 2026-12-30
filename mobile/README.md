# Spreat mobile (Android and iPhone)

One Flutter app, `flutter_app`, uses the native `spreat-mobile` Rust bridge on both platforms. It supports the existing game board radii 3–7 and 2–6 local players. Any player can be human or use one of the shared Rust computer-player difficulty levels. The computer can be paused/resumed, and no accounts or network connection are needed for play.

## Architecture

The Flutter app sends stateless JSON requests over two C ABI functions (`spreat_request`, `spreat_free`), each request serialized independently and run on an isolate. Rules, turn changes, computer move choice, move legality and victory live only in Rust. `choose` uses `spreat_engine`; `play` uses `Position::play_with_trace`. The bridge converts ordered FIFO explosions into visual cell deltas and verifies the replay matches the authoritative final position; Flutter simply applies those returned deltas one at a time.

Native Android and iOS builds use the vendored, MIT-licensed Cargokit integration (see `flutter_app/rust_builder/cargokit/LICENSE`), adapted from the existing Xieqi integration. No precompiled game library is checked in. Android compiles the Rust cdylib; iOS compiles the Rust staticlib and force-loads it through CocoaPods.

## Development and testing

Prerequisites: Flutter/Dart >= the constraints in `flutter_app/pubspec.yaml`, Rust, and the platform toolchains. Android needs a compatible SDK and NDK plus Rust Android targets (aarch64-linux-android, armv7-linux-androideabi, i686-linux-android, x86_64-linux-android). iOS needs macOS, Xcode, CocoaPods and the appropriate iOS Rust targets (`aarch64-apple-ios`, `aarch64-apple-ios-sim`; Intel simulator builds use `x86_64-apple-ios`).

From the repository root:

```sh
cargo test -p spreat-mobile
cargo build -p spreat-mobile
cd mobile/flutter_app
flutter pub get
flutter analyze
flutter test
# For additional real native FFI integration coverage on a Linux host:
SPREAT_NATIVE_LIBRARY="$(realpath ../../target/debug/libspreat_mobile.so)" flutter test
flutter build apk --debug --target-platform android-arm64
```

On a macOS development machine, additionally run:

```sh
cd mobile/flutter_app
flutter pub get
flutter build ios --simulator
```

The Flutter-generated Android debug build is for testing only, not a Play release. iOS simulator builds do not need device signing. Store registration, production signing, release publication, localizations and device accessibility/performance validation are subsequent steps; no signing credentials are provided or modified. Icons are derived from `public/spreat.svg` by `flutter_app/tool/generate_icons.py` (requires Inkscape and Pillow).

## Proposed CI before publishing

Use a Linux job for Rust bridge tests, host FFI tests (`SPREAT_NATIVE_LIBRARY` points to the built `.so`), Flutter analysis/widget tests and an Android APK build. Check the APK contains the matching Rust and Flutter libraries for each supported ABI. Use a separate macOS job (as in Xieqi's workflow) to install the pinned Flutter and Rust toolchains and CocoaPods, test the Flutter app, and build an unsigned iPhone simulator app with the Rust bridge linked. A simulator integration smoke test should open the game, tap a legal field, allow a computer move, and observe a cascade. Device/archive signing and store submission should be separate approved release work, not part of ordinary CI. The iOS simulator task cannot run on Linux.

The board layout widget test covers all 169 cells at radius 7 with six player chips in portrait and landscape, using a position captured from the Rust engine. To optionally render a readable test screenshot, set `SPREAT_WIDGET_SCREENSHOT` (output PNG), `SPREAT_WIDGET_FONT` (Roboto regular TTF) and `SPREAT_WIDGET_ICON_FONT` (Material Icons OTF) when running `flutter test test/board_layout_test.dart`. This is a Flutter test-renderer preview, not a simulator capture.
