# :core-bindings

Android library module shared by `:tv-agent` and `:mobile-app`.

Contents are produced by CI and **not committed**:

- `src/main/jniLibs/{arm64-v8a,armeabi-v7a,x86_64}/libsc_ffi.so` (cargo-ndk)
- `src/main/kotlin/uniffi/...` (uniffi-bindgen)

Committed here: `build.gradle.kts` and a thin `EngineClient`-style helper if needed (Step 1).
