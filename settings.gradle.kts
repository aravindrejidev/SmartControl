pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "smart-control"

include(":core-bindings")
project(":core-bindings").projectDir = file("android/core-bindings")
include(":tv-agent")
include(":mobile-app")
