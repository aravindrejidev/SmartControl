plugins {
    alias(libs.plugins.android.library)
}

android {
    namespace = "app.smartcontrol.bindings"
    compileSdk = 37
    buildToolsVersion = "37.0.0"

    defaultConfig {
        minSdk = 26
    }
}

dependencies {
    // UniFFI-generated Kotlin talks to the native library through JNA.
    api("net.java.dev.jna:jna:5.14.0@aar")
}
