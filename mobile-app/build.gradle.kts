plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
}

android {
    namespace = "app.smartcontrol.mobile"
    compileSdk = 37
    buildToolsVersion = "37.0.0"

    defaultConfig {
        applicationId = "app.smartcontrol.mobile"
        minSdk = 26
        // Stays at 35 on purpose: targeting 37 adds a runtime "local network" permission
        // that this app does not request yet (see docs/ROADMAP.md, Step 7).
        targetSdk = 35
        versionCode = 3
        versionName = "0.2.1"
    }

    buildFeatures {
        compose = true
    }
}

dependencies {
    implementation(project(":core-bindings"))
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.activity.compose)
    implementation(libs.compose.foundation)
    implementation(libs.compose.ui)
    implementation(libs.compose.ui.graphics)
    implementation(libs.kotlinx.coroutines.android)

    // Liquid Glass
    implementation(libs.kyant.backdrop)
    implementation(libs.kyant.shapes)
}
