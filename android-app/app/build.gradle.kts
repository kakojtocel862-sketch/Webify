plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

// Release-подпись включается только когда CI передал keystore в окружении.
// Без секретов APK собирается unsigned — как и шаблон раннера.
val keystorePath: String? = System.getenv("WEBIFY_KEYSTORE_PATH")?.takeIf { it.isNotBlank() }

android {
    namespace = "org.webify.builder"
    compileSdk = 35

    defaultConfig {
        applicationId = "org.webify.builder"
        minSdk = 24
        targetSdk = 34
        versionCode = System.getenv("WEBIFY_VERSION_CODE")?.toIntOrNull() ?: 1
        versionName = "0.1.2" // x-release-please-version

        ndk {
            abiFilters += listOf("arm64-v8a", "armeabi-v7a", "x86_64")
        }

        vectorDrawables {
            useSupportLibrary = true
        }
    }

    signingConfigs {
        if (keystorePath != null) {
            create("release") {
                storeFile = file(keystorePath)
                storePassword = System.getenv("WEBIFY_KEYSTORE_PASSWORD")
                keyAlias = System.getenv("WEBIFY_KEY_ALIAS")
                keyPassword = System.getenv("WEBIFY_KEY_PASSWORD")
            }
        } else if (file("../webify-ci.keystore").exists()) {
            // Постоянный ключ из репозитория: APK подписывается им и при
            // секретах (CI копирует этот же файл), поэтому новая версия
            // ставится поверх старой.
            create("ci") {
                storeFile = file("../webify-ci.keystore")
                storePassword = "android"
                keyAlias = "webify-ci"
                keyPassword = "android"
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            isShrinkResources = false
            signingConfig = if (keystorePath != null) {
                // Боевой ключ передан через секреты CI.
                signingConfigs.getByName("release")
            } else {
                // Без секретов APK подписывается постоянным ключом CI
                // (android-app/webify-ci.keystore), а если его нет — debug-ключом,
                // иначе Android откажется его устанавливать.
                signingConfigs.getByName(
                    when {
                        file("../webify-ci.keystore").exists() -> "ci"
                        else -> "debug"
                    }
                )
            }
        }
        debug {
            isMinifyEnabled = false
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions {
        jvmTarget = "17"
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    packaging {
        resources {
            excludes += setOf(
                "/META-INF/{AL2.0,LGPL2.1}",
                "/META-INF/*.kotlin_module",
                "/META-INF/*.version",
                "/META-INF/DEPENDENCIES"
            )
        }
    }
}

dependencies {
    val composeBom = platform("androidx.compose:compose-bom:2024.12.01")
    implementation(composeBom)

    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.activity:activity-compose:1.9.3")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.8.7")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.8.7")

    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.ui:ui-graphics")
    implementation("androidx.compose.ui:ui-tooling-preview")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-core")

    // JNA нужен сгенерированным UniFFI Kotlin-биндингам (com.sun.jna.*).
    implementation("net.java.dev.jna:jna:5.15.0@aar")
    // SAF-копирование результатов в выбранную пользователем папку.
    implementation("androidx.documentfile:documentfile:1.0.1")

    debugImplementation("androidx.compose.ui:ui-tooling")
}
