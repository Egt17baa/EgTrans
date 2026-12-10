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
        // Espejo de Maven Central (por si Central limita peticiones).
        maven("https://maven-central.storage-download.googleapis.com/maven2/")
    }
}
rootProject.name = "EgTrans"
include(":app")
