# Compilar y publicar EgTrans

## Requisitos

- Rust estable, con los targets de Android:
  `rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android`
- `cargo install cargo-ndk --version 4.1.2 --locked`
- JDK 17 o superior y el SDK de Android con `platforms;android-37.1` y
  `ndk;27.2.12479018`, y `ANDROID_HOME` apuntando al SDK.

## Compilar

```bash
cd android
./gradlew :app:assembleDebug -PrustAbis=arm64-v8a   # rápido, solo para móviles ARM64
./gradlew :app:assembleRelease                      # todas las arquitecturas
```

Gradle compila el núcleo Rust con `cargo ndk` y genera los bindings Kotlin con
UniFFI antes de compilar la app.

## Firma

Sin la clave, `assembleRelease` genera una APK **sin firmar**
(`app-release-unsigned.apk`); nunca se firma con la clave de depuración.

### APK firmada desde GitHub (sin ordenador)

El workflow **Release** (`.github/workflows/release.yml`) compila la APK en un
job sin secretos y la firma en otro job que solo descarga la APK y usa
`zipalign` y `apksigner`. Se lanza de dos formas:

- Publicando una etiqueta `v*` (por ejemplo `v0.2.0`) desde *Releases → Draft
  a new release* en la web de GitHub.
- A mano: pestaña *Actions → Release → Run workflow* sobre la rama `main`.

La APK firmada y su SHA-256 quedan como artefacto `egtrans-apk-firmada`.

Secretos del environment `release` (*Settings → Environments → release*):
`ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS` y
`ANDROID_KEY_PASSWORD`. En *Deployment branches and tags* elige *Selected
branches and tags* y añade la rama `main` y el patrón de etiqueta `v*`, para
que ninguna otra rama pueda usar la clave.

### En local

Exporta `ANDROID_KEYSTORE_PATH`, `ANDROID_KEYSTORE_PASSWORD`,
`ANDROID_KEY_ALIAS` y `ANDROID_KEY_PASSWORD` y ejecuta
`./gradlew :app:assembleRelease` (o `:app:bundleRelease` para un AAB de
Google Play). No subas nunca la clave al repositorio.

## Dependencias de Gradle verificadas

`android/gradle/verification-metadata.xml` guarda el SHA-256 de cada
dependencia y Gradle rechaza cualquier fichero que no coincida. Al cambiar o
actualizar dependencias, regenera el fichero **con la caché vacía** (si no,
faltan metadatos que la CI sí descarga) y revisa el diff:

```bash
GRADLE_USER_HOME=$(mktemp -d) ./gradlew --write-verification-metadata sha256 \
  help :app:assembleDebug :app:assembleRelease :app:testDebugUnitTest \
  :app:lintDebug :app:lintRelease :app:assembleDebugAndroidTest
```

El wrapper fija también el SHA-256 de la distribución de Gradle
(`distributionSha256Sum`) y la CI valida `gradle-wrapper.jar`.

## Lista de comprobación antes de publicar

- [ ] Búsqueda de la marca «EgTrans» (ver `docs/legal/INFORME_JURIDICO.md`).
- [ ] Contacto en `PRIVACY.md` y política publicada en una URL pública.
- [ ] Formulario de seguridad de datos de Play: no se recogen datos; la
      ubicación se usa solo en el dispositivo.
- [ ] Revisar las condiciones de las fuentes en `DATA_SOURCES.md`.
- [ ] `python3 scripts/third_party_licenses.py` para actualizar los avisos de
      licencias si cambian las dependencias.
