# JNA (usado por los bindings de UniFFI) accede por reflexión.
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
-dontwarn java.awt.**
# Bindings generados por UniFFI.
-keep class uniffi.egtrans_core.** { *; }
# MapLibre
-keep class org.maplibre.** { *; }
-dontwarn org.maplibre.**
