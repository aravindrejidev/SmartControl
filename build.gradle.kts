// AGP 9 has built-in Kotlin support, so there is no separate Kotlin Android plugin.
// The Compose compiler plugin is still declared (it also puts the Kotlin Gradle plugin on the classpath).
plugins {
    alias(libs.plugins.android.application) apply false
    alias(libs.plugins.android.library) apply false
    alias(libs.plugins.kotlin.compose) apply false
}
