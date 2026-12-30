import java.io.File
import java.io.IOException
import org.gradle.api.GradleException
import java.net.HttpURLConnection
import java.net.URI
import java.util.zip.ZipFile

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

// Release-подпись включается только когда CI передал keystore в окружении.
// Без секретов APK собирается unsigned — как и шаблон раннера.
val keystorePath: String? = System.getenv("WEBIFY_KEYSTORE_PATH")?.takeIf { it.isNotBlank() }

val nodeMobileVersion = "18.20.4"
val nodeNdkVersion = "27.0.12077973"
val npmVersion = "10.8.2"
val esbuildVersion = "0.25.10"
val nodeAbis = listOf("arm64-v8a", "armeabi-v7a", "x86_64")
val esbuildPackages = mapOf(
    "arm64-v8a" to "android-arm64",
    "armeabi-v7a" to "android-arm",
    "x86_64" to "android-x64",
)
val webifyGeneratedJniDir = layout.buildDirectory.dir("generated/webifyNodeJniLibs")
val webifyGeneratedAssetsDir = layout.buildDirectory.dir("generated/webifyNodeAssets")

fun downloadCached(url: String, target: File) {
    if (target.isFile && target.length() > 0L) return
    target.parentFile?.mkdirs()
    val temp = File(target.parentFile, target.name + ".part")
    var lastError: Exception? = null
    repeat(3) { attempt ->
        try {
            temp.delete()
            val connection = URI(url).toURL().openConnection()
            if (connection is HttpURLConnection) {
                connection.instanceFollowRedirects = true
                connection.connectTimeout = 30_000
                connection.readTimeout = 180_000
                connection.setRequestProperty("User-Agent", "Webify-Builder")
            }
            connection.getInputStream().use { input ->
                temp.outputStream().use { output -> input.copyTo(output) }
            }
            if (temp.length() == 0L) throw IOException("empty response")
            if (target.exists()) target.delete()
            if (!temp.renameTo(target)) {
                temp.copyTo(target, overwrite = true)
                temp.delete()
            }
            return
        } catch (error: Exception) {
            lastError = error
            temp.delete()
            if (attempt < 2) Thread.sleep(1_500L * (attempt + 1))
        }
    }
    throw GradleException("Failed to download $url: ${lastError?.message}", lastError)
}

fun extractZipEntries(
    archive: File,
    onEntry: (name: String, read: () -> ByteArray) -> Unit,
) {
    ZipFile(archive).use { zip ->
        val entries = zip.entries()
        while (entries.hasMoreElements()) {
            val entry = entries.nextElement()
            if (entry.isDirectory) continue
            val name = entry.name.replace('\\', '/')
            if (name.endsWith("/")) continue
            val input = zip.getInputStream(entry)
            onEntry(name) { input.use { it.readBytes() } }
        }
    }
}

fun findNdkDir(sdkDir: File): File {
    val candidates = mutableListOf<File>()
    System.getenv("ANDROID_NDK_HOME")?.takeIf { it.isNotBlank() }?.let { candidates += File(it) }
    System.getenv("ANDROID_NDK_ROOT")?.takeIf { it.isNotBlank() }?.let { candidates += File(it) }
    candidates += File(sdkDir, "ndk/$nodeNdkVersion")
    File(sdkDir, "ndk").listFiles()?.sortedByDescending { it.name }?.forEach { candidates += it }
    return candidates.firstOrNull { File(it, "build/cmake/android.toolchain.cmake").isFile }
        ?: throw GradleException(
            "Android NDK not found. Install NDK $nodeNdkVersion and CMake via Android SDK Manager " +
                "(in CI: android-actions/setup-android packages).",
        )
}

fun findCmake(sdkDir: File): File {
    System.getenv("ANDROID_CMAKE")?.takeIf { it.isNotBlank() }?.let { path ->
        val file = File(path)
        if (file.isFile) return file
    }
    val cmakeExe =
        if (System.getProperty("os.name").startsWith("Windows", true)) "cmake.exe" else "cmake"
    val sdkCmake = File(sdkDir, "cmake").listFiles()
        ?.filter { it.isDirectory }
        ?.sortedByDescending { it.name }
        ?.map { File(it, "bin/$cmakeExe") }
        ?.firstOrNull { it.isFile }
    if (sdkCmake != null) return sdkCmake
    val pathDirs = System.getenv("PATH")?.split(File.pathSeparator).orEmpty()
    for (dir in pathDirs) {
        val candidate = File(dir, cmakeExe)
        if (candidate.isFile) return candidate
    }
    throw GradleException(
        "CMake not found. Install CMake 3.22.1 via Android SDK Manager " +
            "(in CI: android-actions/setup-android packages).",
    )
}

fun runProcess(command: List<String>, workDir: File) {
    val process = ProcessBuilder(command)
        .directory(workDir)
        .redirectErrorStream(true)
        .also { it.environment()["LC_ALL"] = "C" }
        .start()
    val output = process.inputStream.bufferedReader().use { it.readText() }
    val status = process.waitFor()
    if (status != 0) {
        throw GradleException(
            "Command failed (${status}): ${command.joinToString(" ")}\n${output.takeLast(4000)}",
        )
    }
}

android {
    namespace = "org.webify.builder"
    compileSdk = 35
    ndkVersion = nodeNdkVersion

    defaultConfig {
        applicationId = "org.webify.builder"
        minSdk = 24
        targetSdk = 34
        versionCode = System.getenv("WEBIFY_VERSION_CODE")?.toIntOrNull() ?: 1
        versionName = "0.1.32"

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

    sourceSets {
        getByName("main") {
            jniLibs.srcDir(webifyGeneratedJniDir)
            assets.srcDir(webifyGeneratedAssetsDir)
        }
    }

    packaging {
        jniLibs {
            // Native libs are extracted into nativeLibraryDir so libwebify_node.so
            // and libwebify_esbuild.so can be executed directly with libnode.so.
            useLegacyPackaging = true
            keepDebugSymbols += listOf(
                "**/libnode.so",
                "**/libwebify_node.so",
                "**/libwebify_esbuild.so",
            )
        }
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

val webifySdkDirectory = androidComponents.sdkComponents.sdkDirectory

val prepareNodeRuntime = tasks.register("prepareNodeRuntime") {
    group = "webify"
    description = "Packages Node.js Mobile, npm, esbuild and the native launcher into the APK"

    val cacheDir = layout.buildDirectory.dir("node-runtime").get().asFile
    val jniOut = webifyGeneratedJniDir.get().asFile
    val assetsOut = webifyGeneratedAssetsDir.get().asFile
    val cppDir = file("src/main/cpp")
    val nodeZipUrl =
        "https://github.com/nodejs-mobile/nodejs-mobile/releases/download/" +
            "v$nodeMobileVersion/nodejs-mobile-v$nodeMobileVersion-android.zip"
    val npmTgzUrl = "https://registry.npmjs.org/npm/-/npm-$npmVersion.tgz"

    inputs.dir(cppDir)
    inputs.property("nodeMobileVersion", nodeMobileVersion)
    inputs.property("npmVersion", npmVersion)
    inputs.property("esbuildVersion", esbuildVersion)
    outputs.dir(jniOut)
    outputs.dir(assetsOut)

    doLast {
        cacheDir.mkdirs()
        jniOut.mkdirs()
        assetsOut.mkdirs()

        // 1. Node.js Mobile: libnode.so per ABI + headers for the native launcher.
        val nodeZip = File(cacheDir, "nodejs-mobile-v$nodeMobileVersion-android.zip")
        downloadCached(nodeZipUrl, nodeZip)
        val headersDir = File(cacheDir, "node-headers")
        val headersMarker = File(headersDir, ".complete")
        val includeDir = File(headersDir, "include/node")
        val needHeaders = !headersMarker.isFile || !File(includeDir, "node.h").isFile
        val neededLibs = nodeAbis.filter { abi ->
            val target = File(jniOut, "$abi/libnode.so")
            !target.isFile || target.length() == 0L
        }.toMutableSet()
        if (needHeaders || neededLibs.isNotEmpty()) {
            if (needHeaders) {
                headersDir.deleteRecursively()
                headersDir.mkdirs()
            }
            extractZipEntries(nodeZip) { name, read ->
                if (needHeaders && name.startsWith("include/node/")) {
                    val relative = name.removePrefix("include/node/")
                    val target = File(includeDir, relative)
                    target.parentFile?.mkdirs()
                    target.writeBytes(read())
                } else if (name.startsWith("bin/") && name.endsWith("/libnode.so")) {
                    val abi = name.removePrefix("bin/").removeSuffix("/libnode.so")
                    if (abi in neededLibs) {
                        val target = File(jniOut, "$abi/libnode.so")
                        target.parentFile?.mkdirs()
                        target.writeBytes(read())
                    }
                }
            }
            if (needHeaders) {
                if (!File(includeDir, "node.h").isFile) {
                    throw GradleException("Node.js Mobile archive does not contain include/node/node.h")
                }
                headersMarker.writeText(nodeMobileVersion)
            }
        }
        for (abi in nodeAbis) {
            if (!File(jniOut, "$abi/libnode.so").isFile) {
                throw GradleException("Node.js Mobile archive does not contain bin/$abi/libnode.so")
            }
        }

        // 2. npm 10.8.2 JS assets (npm 12 is incompatible with Node 18).
        val npmOut = File(assetsOut, "node/npm")
        if (!File(npmOut, "bin/npm-cli.js").isFile) {
            val npmTgz = File(cacheDir, "npm-$npmVersion.tgz")
            downloadCached(npmTgzUrl, npmTgz)
            val stage = File(cacheDir, "npm-stage")
            stage.deleteRecursively()
            project.copy {
                from(project.tarTree(project.resources.gzip(npmTgz)))
                into(stage)
            }
            val packageDir = File(stage, "package")
            if (!File(packageDir, "bin/npm-cli.js").isFile) {
                throw GradleException("npm archive does not contain package/bin/npm-cli.js")
            }
            npmOut.deleteRecursively()
            npmOut.parentFile?.mkdirs()
            if (!packageDir.renameTo(npmOut)) {
                packageDir.copyRecursively(npmOut, overwrite = true)
            }
            stage.deleteRecursively()
        }
        if (!File(npmOut, "bin/npm-cli.js").isFile) {
            throw GradleException("Failed to prepare npm assets")
        }

        // 3. Per-ABI esbuild 0.25.10 binaries, packaged as libwebify_esbuild.so.
        for (abi in nodeAbis) {
            val target = File(jniOut, "$abi/libwebify_esbuild.so")
            if (target.isFile && target.length() > 0L) continue
            val packageName = esbuildPackages.getValue(abi)
            val tgz = File(cacheDir, "esbuild-$packageName-$esbuildVersion.tgz")
            downloadCached(
                "https://registry.npmjs.org/@esbuild/$packageName/-/$packageName-$esbuildVersion.tgz",
                tgz,
            )
            val stage = File(cacheDir, "esbuild-stage-$abi")
            stage.deleteRecursively()
            project.copy {
                from(project.tarTree(project.resources.gzip(tgz))) {
                    include("package/bin/esbuild")
                }
                into(stage)
            }
            val binary = File(stage, "package/bin/esbuild")
            if (!binary.isFile) {
                throw GradleException("esbuild archive for $abi does not contain package/bin/esbuild")
            }
            target.parentFile?.mkdirs()
            binary.copyTo(target, overwrite = true)
            stage.deleteRecursively()
        }

        // 4. Native launcher (PIE executable calling node::Start), packaged as
        // libwebify_node.so alongside libnode.so.
        val sdkDir = webifySdkDirectory.get().asFile
        val ndkDir = findNdkDir(sdkDir)
        val cmake = findCmake(sdkDir)
        val toolchain = File(ndkDir, "build/cmake/android.toolchain.cmake")
        val prebuiltDir = File(ndkDir, "toolchains/llvm/prebuilt")
            .listFiles()
            ?.firstOrNull { File(it, "bin/clang++").isFile || File(it, "bin/clang++.exe").isFile }
            ?: throw GradleException("LLVM toolchain not found in NDK: ${ndkDir.absolutePath}")
        val sysrootLib = File(prebuiltDir, "sysroot/usr/lib")
        val triples = mapOf(
            "arm64-v8a" to "aarch64-linux-android",
            "armeabi-v7a" to "arm-linux-androideabi",
            "x86_64" to "x86_64-linux-android",
        )

        for (abi in nodeAbis) {
            val libnode = File(jniOut, "$abi/libnode.so")
            val launchBuildDir = File(cacheDir, "cmake/$abi")
            launchBuildDir.mkdirs()
            runProcess(
                listOf(
                    cmake.absolutePath,
                    "-S", cppDir.absolutePath,
                    "-B", launchBuildDir.absolutePath,
                    "-DCMAKE_TOOLCHAIN_FILE=${toolchain.absolutePath}",
                    "-DANDROID_ABI=$abi",
                    "-DANDROID_PLATFORM=android-24",
                    "-DANDROID_STL=c++_shared",
                    "-DCMAKE_BUILD_TYPE=Release",
                    "-DNODE_INCLUDE_DIR=${includeDir.parentFile.absolutePath}/node",
                    "-DNODE_LIB=${libnode.absolutePath}",
                ),
                cacheDir,
            )
            runProcess(
                listOf(
                    cmake.absolutePath,
                    "--build", launchBuildDir.absolutePath,
                    "--target", "webify_node",
                    "--config", "Release",
                ),
                cacheDir,
            )
            val launcherName =
                if (System.getProperty("os.name").startsWith("Windows", true)) "webify_node.exe" else "webify_node"
            val built = File(launchBuildDir, launcherName)
            if (!built.isFile) {
                throw GradleException("Native Node.js launcher was not built for $abi")
            }
            built.copyTo(File(jniOut, "$abi/libwebify_node.so"), overwrite = true)

            // libnode.so and the launcher require libc++_shared.so from the NDK.
            val triple = triples.getValue(abi)
            val cxx = File(sysrootLib, "$triple/libc++_shared.so")
            if (!cxx.isFile) {
                throw GradleException("libc++_shared.so not found for $abi: ${cxx.absolutePath}")
            }
            cxx.copyTo(File(jniOut, "$abi/libc++_shared.so"), overwrite = true)
        }
    }
}

tasks.named("preBuild") {
    dependsOn(prepareNodeRuntime)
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
