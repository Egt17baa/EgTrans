# Compilar y publicar EgTrans

## Requisitos

- Rust estable, con los targets de Android:
  `rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android`
- `cargo install cargo-ndk`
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

## Firma para Google Play

El build de release va firmado con la clave de depuración para poder probarlo.
Para Play:

1. Crea una clave de subida con `keytool` y **no la subas al repositorio**.
2. Configura `signingConfigs` en `app/build.gradle.kts` leyendo la contraseña
   de variables de entorno o de `local.properties` (ignorado por git).
3. Genera un AAB: `./gradlew :app:bundleRelease`.

## Lista de comprobación antes de publicar

- [ ] Búsqueda de la marca «EgTrans» (ver `docs/legal/INFORME_JURIDICO.md`).
- [ ] Contacto en `PRIVACY.md` y política publicada en una URL pública.
- [ ] Formulario de seguridad de datos de Play: no se recogen datos; la
      ubicación se usa solo en el dispositivo.
- [ ] Revisar las condiciones de las fuentes en `DATA_SOURCES.md`.
- [ ] `python3 scripts/third_party_licenses.py` para actualizar los avisos de
      licencias si cambian las dependencias.
