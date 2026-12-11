pluginManagement {
    repositories {
        google {
            content {
                includeGroupByRegex("androidx\\..*")
                includeGroupByRegex("com\\.android(\\..*)?")
                includeGroupByRegex("com\\.google\\..*")
            }
        }
        // Espejo de Maven Central de Google, antes que Central porque este
        // limita las peticiones (429). Los checksums de verification-metadata
        // garantizan que el fichero es el mismo venga de donde venga.
        maven("https://maven-central.storage-download.googleapis.com/maven2/")
        mavenCentral()
        gradlePluginPortal()
    }
}
dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        // El repositorio de Google solo sirve sus propios grupos: así otro
        // grupo no puede colarse desde él (confusión de dependencias).
        google {
            content {
                includeGroupByRegex("androidx\\..*")
                includeGroupByRegex("com\\.android(\\..*)?")
                includeGroupByRegex("com\\.google\\..*")
            }
        }
        // Espejo de Maven Central de Google, antes que Central porque este
        // limita las peticiones (429). Los checksums de verification-metadata
        // garantizan que el fichero es el mismo venga de donde venga.
        maven("https://maven-central.storage-download.googleapis.com/maven2/")
        mavenCentral()
    }
}
rootProject.name = "EgTrans"
include(":app")
