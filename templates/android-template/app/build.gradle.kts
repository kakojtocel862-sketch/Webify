plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "org.webify.template"
    compileSdk = 35

    defaultConfig {
        applicationId = "org.webify.template"
        minSdk = 24
        targetSdk = 34
        versionCode = 1
        versionName = "1.0.0"
    }

    buildTypes {
        release {
            // Шаблон должен оставаться компактным и предсказуемым для
            // перепаковки: без minify/обфускации, без ресурс-шринка.
            isMinifyEnabled = false
            isShrinkResources = false
            isCrunchPngs = false
        }
        debug {
            isMinifyEnabled = false
            isCrunchPngs = false
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions {
        jvmTarget = "17"
    }

    androidResources {
        // Иконки должны попасть в APK байт-в-байт: webify-core находит их
        // по имени файла (ic_launcher*.png) и подменяет своими.
        ignoreAssetsPattern = "!.svn:!.git:!.ds_store:!*.scc:.*:<dir>_*:!CVS:!thumbs.db:!picasa.ini:!*~"
    }

    packaging {
        resources {
            excludes += setOf(
                "/META-INF/{AL2.0,LGPL2.1}",
                "/META-INF/*.kotlin_module",
                "/META-INF/*.version"
            )
        }
    }

    // Шаблон подписывается позже — силами webify-core (APK Signature Scheme v2).
    // Поэтому release-сборка остаётся unsigned.
}

dependencies {
    implementation("androidx.core:core-ktx:1.13.1")
    implementation("androidx.webkit:webkit:1.12.1")
    implementation("androidx.swiperefreshlayout:swiperefreshlayout:1.1.0")
}
