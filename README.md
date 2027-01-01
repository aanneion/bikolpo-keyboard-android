<p align="center">
  <img src="docs/assets/logo.png" alt="Bikolpo" width="112">
</p>

<h1 align="center">Bikolpo</h1>

<p align="center"><strong>Voice-first multilingual keyboard for Android</strong></p>

Bikolpo (`বিকল্প`) is a lightweight Android keyboard designed around fast, offline voice typing and effortless multilingual text input across **Bangla**, **English**, **Arabic**, **Urdu**, and **Hindi**. Everything you speak, type, and copy stays strictly on your device—with zero cloud dictation, ads, or tracking.

## Key Highlights

- **Offline Voice Input:** Speak naturally in Bangla, English, Arabic, Urdu, or Hindi using downloadable offline voice packs that stay on your phone.
- **Natural Multilingual Typing:** Type Bangla, Hindi, and Urdu phonetically with English letters or switch instantly to native letter layouts (`ক খ গ`, `क ख ग`, `ا ب پ`), plus a full Arabic keyboard with one-tap vowel marks.
- **One-Tap Word Correction:** Tap or select any word while in voice mode to replace, delete, or jump straight to typing it.
- **Rich Clipboard:** Keep up to 100 recent and 5 pinned text, link, and image clips with automatic skipping of passwords and sensitive items.
- **Emoji Panel & Text Shortcuts:** Browse a built-in emoji picker with quick keyword suggestions and custom multi-phrase text shortcuts.
- **100% On-Device Privacy & Portable Backup:** Personal word choices, shortcuts, and preferences stay private in app storage and can be exported or restored anytime.

## Links

- **Homepage:** https://sajjad-amin.github.io/bikolpo-keyboard-android/
- **Privacy Policy:** https://sajjad-amin.github.io/bikolpo-keyboard-android/privacy.html
- **Google Play:** https://play.google.com/store/apps/details?id=com.sajjadamin.bikolpo

## Building From Source

### Prerequisites
- **JDK 17**
- **Android SDK** (`compileSdk = 36`, `minSdk = 24`, **Android NDK 28+**)
- **Rust toolchain** with Android targets (`aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android`) and `cargo-ndk`

### Steps
1. Copy the example configuration and set your Android SDK path (and optional release keystore details):
   ```bash
   cp local.properties.example local.properties
   ```
2. Build the native core across all three Android ABIs (`arm64-v8a`, `armeabi-v7a`, `x86_64`):
   ```bash
   ./build_native.sh
   ```
3. Build the Android app or run the unit tests:
   ```bash
   ./gradlew testDebugUnitTest assembleRelease
   ```

## Open Source

Open-source software and dataset licenses used by Bikolpo are listed inside the app under **Settings → About → Open Source Licenses**.
