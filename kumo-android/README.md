# Kumo Android (`kumo-android/`)

Native **Kotlin + Jetpack Compose** Android frontend backed by a shared **Rust `kumo-core`** library (`libkumo_core.so` via JNI) with:

- **Original Kumo sky-blue & cloud-white frosted-glass UI** (`#97C9ED` / `#A3CAEB` / `#B5D7F2` / `#2C82C4` / `#15304A`) and crisp pixel-art cloud launcher icons generated from `waybar-front/assets/kumo-logo.png`.
- **Three selectable LLM engines** in Settings:
  1. **LiteRT-LM (`litertlm-android`, default)** — Google's native runtime for **Gemma 4 E2B / E4B (`.litertlm`, Q4 / PLE)** with GPU acceleration (`Backend.GPU()` + automatic CPU fallback) for peak mobile tok/s.
  2. **Embedded Rust GGUF (`llama-cpp-2` + Vulkan GPU)** — Compiled directly into `libkumo_core.so` (`--features gguf-vulkan`) for on-device `.gguf` (`Q4_K_M`) models with Vulkan GPU offloading and ARM64 CPU optimizations.
  3. **Remote OpenAI / Basalt** — Stream SSE + tool calls from a desktop/LAN/Tailscale Basalt server.
- **Full Kumo feature set**:
  - Live sync with your existing Go backend (`kumo-backend`, configurable URL in Settings).
  - Chat with streaming tokens, `+ PDF` attachment (extracted in Rust via `pdf-extract`), and Pending Queue (`ProposalCard` Add / Delete / Cancel).
  - Schedule screen with `Daily` (7d × 24h), `Weekly` (4w × 7d), and `Monthly` (12m × 4w) views showing both calendar events and task deadline lines.
  - Settings screen with Backend URL, Model Manager (one-tap Gemma 4 E2B/E4B download or Android file picker), Assistant Profile/Gmail context, and all 10 live backend gate/priority weights (`Save & Recalculate` / `Reset Defaults`).

## Build & Install

All toolchains (Android SDK 35, NDK 27, JDK 21, Gradle 8.14, Rustup, `cargo-ndk`, `shaderc`/`glslc`, Vulkan & SPIR-V headers) are pinned in `flake.nix`:

```sh
# From the repository root:
./kumo-android/build.sh debug     # Runs Rust tests, builds arm64-v8a libkumo_core.so (Vulkan GGUF), runs JUnit tests, builds APK
./kumo-android/build.sh release   # Builds release APK

# Install onto a connected Android device (Android 9+ / arm64-v8a):
nix develop ./kumo-android --command adb install -r kumo-android/app/build/outputs/apk/debug/app-debug.apk
```

*(Override Rust features if you want a smaller CPU-only GGUF `.so` or LiteRT-only `.so`: `KUMO_RUST_FEATURES=embedded-gguf ./kumo-android/build.sh debug` or `KUMO_RUST_FEATURES="" ./kumo-android/build.sh debug`.)*
