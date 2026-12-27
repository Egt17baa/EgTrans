import org.gradle.internal.os.OperatingSystem

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
}

val coreDir = rootProject.layout.projectDirectory.dir("../core")
val jniLibsDir = layout.projectDirectory.dir("src/main/jniLibs")
val bindingsDir = layout.buildDirectory.dir("generated/uniffi/kotlin")
// ABIs a compilar: -PrustAbis=arm64-v8a para builds rápidos de desarrollo.
val rustAbis = (findProperty("rustAbis") as String? ?: "arm64-v8a,armeabi-v7a,x86_64").split(",")

// Firma propia solo si se dan las variables de entorno. Si no, la release
// sale SIN FIRMAR (nunca con la clave de depuración): en CI la firma un paso
// aparte del workflow «Release», el único que ve los secretos.
val keystorePath: String? = System.getenv("ANDROID_KEYSTORE_PATH")?.takeIf { it.isNotBlank() }

android {
    namespace = "es.egtrans.app"
    compileSdk = 37
    compileSdkMinor = 1
    ndkVersion = "27.2.12479018"

    defaultConfig {
        applicationId = "es.egtrans.app"
        minSdk = 34
        targetSdk = 36
        versionCode = 17
        versionName = "0.10.0"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        // Solo se empaquetan las ABIs para las que se compila el núcleo Rust:
        // si no, un móvil cargaría MapLibre de otra ABI sin libegtrans_core.
        ndk { abiFilters += rustAbis.map { it.trim() } }
    }

    signingConfigs {
        if (keystorePath != null) {
            create("release") {
                storeFile = file(keystorePath)
                storePassword = System.getenv("ANDROID_KEYSTORE_PASSWORD")
                keyAlias = System.getenv("ANDROID_KEY_ALIAS")
                keyPassword = System.getenv("ANDROID_KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = signingConfigs.findByName("release")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    sourceSets["main"].kotlin.directories.add(bindingsDir.get().asFile.path)

    packaging {
        jniLibs.useLegacyPackaging = false
    }
}

if (keystorePath == null) {
    logger.lifecycle("EgTrans: sin ANDROID_KEYSTORE_PATH; la APK de release se genera sin firmar.")
}

kotlin {
    compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) }
}

val cargo = if (OperatingSystem.current().isWindows) "cargo.exe" else "cargo"

// 1) Compila el núcleo Rust para Android con cargo-ndk.
val cargoNdk by tasks.registering(Exec::class) {
    group = "rust"
    description = "Compila egtrans-core para Android"
    workingDir = coreDir.asFile
    val args = mutableListOf(cargo, "ndk", "--platform", "26")
    rustAbis.forEach { args += listOf("-t", it.trim()) }
    args += listOf("-o", jniLibsDir.asFile.absolutePath, "build", "--release", "--lib")
    commandLine(args)
    inputs.dir(coreDir.dir("src"))
    inputs.file(coreDir.file("Cargo.toml"))
    inputs.property("abis", rustAbis)
    outputs.dir(jniLibsDir)
}

// 2) Genera los bindings Kotlin de UniFFI a partir de una compilación local
//    (con símbolos) de la librería.
val uniffiBindings by tasks.registering(Exec::class) {
    group = "rust"
    description = "Genera los bindings Kotlin con UniFFI"
    workingDir = coreDir.asFile
    val hostLib = coreDir.file(
        when {
            OperatingSystem.current().isMacOsX -> "target/debug/libegtrans_core.dylib"
            OperatingSystem.current().isWindows -> "target/debug/egtrans_core.dll"
            else -> "target/debug/libegtrans_core.so"
        },
    ).asFile.absolutePath
    val out = bindingsDir.get().asFile.absolutePath
    commandLine(
        "sh", "-c",
        "$cargo build --lib && $cargo run --features bindgen --bin uniffi-bindgen -- " +
            "generate --library '$hostLib' --language kotlin --out-dir '$out' --no-format",
    )
    inputs.dir(coreDir.dir("src"))
    inputs.file(coreDir.file("Cargo.toml"))
    inputs.file(coreDir.file("uniffi.toml"))
    outputs.dir(bindingsDir)
}

tasks.named("preBuild") { dependsOn(cargoNdk, uniffiBindings) }

dependencies {
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(libs.androidx.navigation.compose)
    implementation(libs.androidx.datastore.preferences)
    implementation(libs.androidx.work.runtime.ktx)
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.ui)
    implementation(libs.compose.ui.tooling.preview)
    implementation(libs.compose.material3)
    implementation(libs.compose.material.icons)
    implementation(libs.kotlinx.coroutines.android)
    implementation("${libs.jna.get()}@aar")
    implementation(libs.maplibre)
    implementation(libs.haze)
    implementation(libs.haze.blur)
    debugImplementation(libs.compose.ui.tooling)
    testImplementation(libs.junit)
    androidTestImplementation(libs.androidx.test.runner)
    androidTestImplementation(libs.androidx.test.ext.junit)
}
