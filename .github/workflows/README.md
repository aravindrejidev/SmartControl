`ci.yml` runs on every push:

1. `rust`: fmt and clippy (advisory for now), unit + fixture tests.
2. `android-libs`: cargo-ndk for arm64-v8a, armeabi-v7a, x86_64, then UniFFI Kotlin bindings.
3. `apk`: builds `:tv-agent` and `:mobile-app` debug APKs.

Download the APKs from the run's **Artifacts** section: `smart-control-tv-agent-debug` and `smart-control-mobile-app-debug`.
Gradle is installed by the workflow (8.10.2); there is no Gradle wrapper in the repo.
