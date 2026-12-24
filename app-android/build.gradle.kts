// Versi plugin ditetapkan di ADR-0102 (AGENT-UI). Jangan ubah tanpa ADR baru.
// AGP 9.x memakai built-in Kotlin (tanpa plugin org.jetbrains.kotlin.android).
// KGP 2.5.0 dipin di classpath agar sejajar dengan plugin Compose 2.5.0.
buildscript {
    dependencies {
        classpath("org.jetbrains.kotlin:kotlin-gradle-plugin:2.5.0")
    }
}

plugins {
    id("com.android.application") version "9.5.0" apply false
    id("org.jetbrains.kotlin.plugin.compose") version "2.5.0" apply false
}
