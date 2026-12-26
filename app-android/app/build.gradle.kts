plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

android {
    namespace = "io.biblionexa.android"
    // Compose 1.13 & Material3 1.5.0 mensyaratkan compile API 37.1 (checkReleaseAarMetadata).
    compileSdk {
        version = release(37) {
            minorApiLevel = 1
        }
    }

    defaultConfig {
        applicationId = "io.biblionexa.android"
        minSdk = 26
        targetSdk = 35
        versionCode = 1
        versionName = "1.0.0"

        // Hanya arm64-v8a (master HC-03). Tidak ada ABI lain.
        ndk {
            abiFilters += listOf("arm64-v8a")
        }
    }

    // Penandatanganan rilis: dibaca dari env (secret CI). Keystore TIDAK pernah ada di repo.
    signingConfigs {
        create("release") {
            val ks = System.getenv("ANDROID_KEYSTORE_PATH")
            if (ks != null) {
                storeFile = file(ks)
                storeType = "PKCS12"
                storePassword = System.getenv("ANDROID_KEYSTORE_PASSWORD")
                keyAlias = System.getenv("ANDROID_KEY_ALIAS")
                keyPassword = System.getenv("ANDROID_KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            if (System.getenv("ANDROID_KEYSTORE_PATH") != null) {
                signingConfig = signingConfigs.getByName("release")
            }
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro",
            )
        }
    }

    packaging {
        jniLibs {
            // 16 KB alignment: .so harus LOAD-aligned tanpa kompresi legacy.
            useLegacyPackaging = false
        }
    }

    // Binding Kotlin UniFFI dihasilkan CI ke src/main/kotlin/uniffi (lihat .gitignore).

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures {
        compose = true
    }
}

// Kotlin 2.x: kotlinOptions {} dihapus; gunakan compilerOptions DSL.
kotlin {
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17)
    }
}

dependencies {
    // JNA (runtime UniFFI). 5.19.1: semua libjnidispatch 64-bit ber-LOAD 16 KB (master §6.9).
    implementation("net.java.dev.jna:jna:5.19.1@aar")
    implementation("androidx.activity:activity-compose:1.10.1")
    implementation("androidx.compose.ui:ui:1.8.3")
    implementation("androidx.compose.ui:ui-tooling-preview:1.8.3")
    // M3 Expressive 1.5.0 (master §6.1). Tidak ada Material 2.
    implementation("androidx.compose.material3:material3:1.5.0")
    // Tes unit JVM (ProjectStore, paritas i18n). org.json memakai implementasi nyata, bukan stub android.jar.
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.json:json:20240303")
}
