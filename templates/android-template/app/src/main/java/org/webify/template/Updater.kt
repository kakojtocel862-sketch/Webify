package org.webify.template

import android.app.Activity
import android.app.AlertDialog
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.util.Log
import android.widget.Toast
import androidx.core.content.FileProvider
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
import java.util.Locale
import java.util.concurrent.Executors

/**
 * Проверка и установка обновлений приложения по JSON-манифесту
 * (`update.url` в app_config.json).
 *
 * Манифест:
 * ```json
 * {
 *   "version_name": "1.2.0",
 *   "version_code": 12,
 *   "notes": "Что нового",
 *   "platforms": {
 *     "android": { "url": "https://…/App.apk", "sha256": "…" }
 *   }
 * }
 * ```
 *
 * Если `version_code` больше установленного, показывается диалог;
 * после согласия APK скачивается в кэш, проверяется по SHA-256 (если
 * задан) и отдаётся системному установщику через FileProvider. APK
 * должен быть собран с тем же package id и ключом подписи, иначе Android
 * не поставит его поверх установленного приложения.
 */
class Updater(private val activity: Activity, private val cfg: AppConfig) {

    companion object {
        private const val TAG = "WebifyUpdate"
        private const val MAX_MANIFEST_BYTES = 512L * 1024
        private const val MAX_APK_BYTES = 1024L * 1024 * 1024
        private const val CONNECT_TIMEOUT_MS = 10_000
        private const val READ_TIMEOUT_MS = 20_000
        private const val MAX_REDIRECTS = 5
    }

    private data class UpdateInfo(
        val versionName: String,
        val versionCode: Int,
        val notes: String,
        val apkUrl: String,
        val sha256: String,
    )

    private val io = Executors.newSingleThreadExecutor()

    @Volatile
    private var pendingApk: File? = null

    @Volatile
    private var pendingInstallAfterPermission = false

    /** Тихая проверка в фоне при запуске приложения. */
    fun checkOnStart() {
        val manifestUrl = cfg.update.url.trim()
        if (manifestUrl.isEmpty()) return
        if (!manifestUrl.startsWith("https://", true) &&
            !manifestUrl.startsWith("http://", true)
        ) {
            return
        }
        io.execute {
            val info = try {
                fetchUpdate(manifestUrl)
            } catch (e: Exception) {
                Log.w(TAG, "Не удалось проверить обновления", e)
                null
            } ?: return@execute
            if (info.versionCode <= cfg.versionCode) return@execute
            activity.runOnUiThread {
                if (!activity.isFinishing && !activity.isDestroyed) showDialog(info)
            }
        }
    }

    /** Вызывается из Activity.onResume: продолжаем установку после выдачи разрешения. */
    fun onResume() {
        if (!pendingInstallAfterPermission) return
        pendingInstallAfterPermission = false
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O ||
            activity.packageManager.canRequestPackageInstalls()
        ) {
            installPendingApk()
        }
    }

    fun close() {
        io.shutdownNow()
    }

    // ------------------------------------------------------------------
    // Проверка и диалог
    // ------------------------------------------------------------------

    private fun fetchUpdate(manifestUrl: String): UpdateInfo? {
        val raw = httpGetBytes(manifestUrl, MAX_MANIFEST_BYTES).toString(Charsets.UTF_8)
        val json = JSONObject(raw)
        // Неизвестную будущую схему не трогаем — пусть обновится вручную.
        if (json.optInt("schema_version", 1) > 1) return null
        val versionCode = json.optInt("version_code", 0)
        if (versionCode <= 0) return null
        val platforms = json.optJSONObject("platforms") ?: return null
        val android = platforms.optJSONObject("android") ?: return null
        val apkUrlRaw = android.optString("url", "").trim()
        if (apkUrlRaw.isEmpty()) return null
        // Ссылку можно задать относительной — тогда она разрешается
        // относительно адреса манифеста.
        val apkUrl = resolveUrl(manifestUrl, apkUrlRaw) ?: return null
        return UpdateInfo(
            versionName = json.optString("version_name", "").trim(),
            versionCode = versionCode,
            notes = json.optString("notes", "").trim(),
            apkUrl = apkUrl,
            sha256 = android.optString("sha256", "").trim().lowercase(Locale.US),
        )
    }

    private fun resolveUrl(base: String, relative: String): String? = try {
        val resolved = URL(URL(base), relative)
        val scheme = resolved.protocol.lowercase(Locale.US)
        if (scheme == "http" || scheme == "https") resolved.toString() else null
    } catch (e: Exception) {
        null
    }

    private fun showDialog(info: UpdateInfo) {
        val versionLine = if (info.versionName.isNotEmpty()) {
            "Версия ${info.versionName} (сборка ${info.versionCode})"
        } else {
            "Сборка ${info.versionCode}"
        }
        val message = buildString {
            append(versionLine)
            if (info.notes.isNotEmpty()) {
                append("\n\n")
                append(info.notes)
            }
        }
        AlertDialog.Builder(activity)
            .setTitle("Доступно обновление")
            .setMessage(message)
            .setNegativeButton("Позже", null)
            .setPositiveButton("Обновить") { _, _ -> startDownload(info) }
            .show()
    }

    // ------------------------------------------------------------------
    // Загрузка и установка
    // ------------------------------------------------------------------

    private fun startDownload(info: UpdateInfo) {
        Toast.makeText(activity, "Скачиваем обновление…", Toast.LENGTH_SHORT).show()
        io.execute {
            try {
                val dir = File(activity.cacheDir, "webify-updates")
                if (dir.exists()) dir.listFiles()?.forEach { it.delete() }
                if (!dir.exists() && !dir.mkdirs()) {
                    throw IOException("Не удалось создать папку обновления")
                }
                val apk = File(dir, "update.apk")
                downloadToFile(info.apkUrl, apk, MAX_APK_BYTES)

                if (info.sha256.isNotEmpty()) {
                    val actual = sha256Hex(apk)
                    if (actual != info.sha256) {
                        apk.delete()
                        throw IOException("Контрольная сумма обновления не совпала")
                    }
                }

                val apkPackage = packageNameOf(apk)
                if (apkPackage != null && apkPackage != activity.packageName) {
                    apk.delete()
                    throw IOException("Файл обновления принадлежит другому приложению")
                }

                pendingApk = apk
                activity.runOnUiThread {
                    if (!activity.isFinishing && !activity.isDestroyed) installPendingApk()
                }
            } catch (e: Exception) {
                Log.w(TAG, "Не удалось скачать обновление", e)
                activity.runOnUiThread {
                    if (!activity.isFinishing && !activity.isDestroyed) {
                        Toast.makeText(
                            activity,
                            "Не удалось скачать обновление: ${e.message ?: "ошибка сети"}",
                            Toast.LENGTH_LONG
                        ).show()
                    }
                }
            }
        }
    }

    private fun installPendingApk() {
        val apk = pendingApk ?: return
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O &&
            !activity.packageManager.canRequestPackageInstalls()
        ) {
            pendingInstallAfterPermission = true
            try {
                val intent = Intent(
                    Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                    Uri.parse("package:${activity.packageName}")
                )
                activity.startActivity(intent)
                Toast.makeText(
                    activity,
                    "Разрешите установку обновлений и вернитесь в приложение",
                    Toast.LENGTH_LONG
                ).show()
            } catch (e: Exception) {
                Log.w(TAG, "Не удалось открыть настройки установки", e)
                pendingInstallAfterPermission = false
                Toast.makeText(
                    activity,
                    "Разрешите установку из неизвестных источников в настройках",
                    Toast.LENGTH_LONG
                ).show()
            }
            return
        }
        launchInstaller(apk)
    }

    private fun launchInstaller(apk: File) {
        try {
            val uri = FileProvider.getUriForFile(
                activity,
                "${activity.packageName}.webify.update",
                apk
            )
            val intent = Intent(Intent.ACTION_VIEW).apply {
                setDataAndType(uri, "application/vnd.android.package-archive")
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            activity.startActivity(intent)
        } catch (e: Exception) {
            Log.w(TAG, "Не удалось запустить установщик", e)
            Toast.makeText(activity, "Не удалось открыть системный установщик", Toast.LENGTH_LONG)
                .show()
        }
    }

    private fun packageNameOf(apk: File): String? {
        val pm = activity.packageManager
        val info = try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                pm.getPackageArchiveInfo(apk.absolutePath, PackageManager.PackageInfoFlags.of(0))
            } else {
                @Suppress("DEPRECATION")
                pm.getPackageArchiveInfo(apk.absolutePath, 0)
            }
        } catch (e: Exception) {
            Log.w(TAG, "Не удалось прочитать APK обновления", e)
            null
        }
        return info?.packageName
    }

    // ------------------------------------------------------------------
    // Сеть
    // ------------------------------------------------------------------

    private fun httpGetBytes(url: String, maxBytes: Long): ByteArray {
        val connection = openConnection(url)
        try {
            val declared = connection.contentLengthLong
            if (declared > maxBytes) throw IOException("Ответ больше допустимого размера")
            val out = ByteArrayOutputStream()
            connection.inputStream.use { input ->
                val buf = ByteArray(16 * 1024)
                var total = 0L
                while (true) {
                    val read = input.read(buf)
                    if (read < 0) break
                    total += read
                    if (total > maxBytes) throw IOException("Ответ больше допустимого размера")
                    out.write(buf, 0, read)
                }
            }
            return out.toByteArray()
        } finally {
            connection.disconnect()
        }
    }

    private fun downloadToFile(url: String, dest: File, maxBytes: Long) {
        val connection = openConnection(url)
        try {
            val declared = connection.contentLengthLong
            if (declared > maxBytes) throw IOException("Файл обновления слишком большой")
            connection.inputStream.use { input ->
                FileOutputStream(dest).use { output ->
                    val buf = ByteArray(64 * 1024)
                    var total = 0L
                    while (true) {
                        val read = input.read(buf)
                        if (read < 0) break
                        total += read
                        if (total > maxBytes) throw IOException("Файл обновления слишком большой")
                        output.write(buf, 0, read)
                    }
                    output.flush()
                }
            }
        } finally {
            connection.disconnect()
        }
    }

    /** Открывает http(s)-ссылку, вручную следуя редиректам (в т.ч. http → https). */
    private fun openConnection(url: String): HttpURLConnection {
        var current = url
        var redirects = 0
        while (true) {
            val scheme = try {
                URL(current).protocol.lowercase(Locale.US)
            } catch (e: Exception) {
                throw IOException("Некорректная ссылка")
            }
            if (scheme != "http" && scheme != "https") {
                throw IOException("Неподдерживаемая ссылка")
            }
            val connection = URL(current).openConnection() as HttpURLConnection
            connection.connectTimeout = CONNECT_TIMEOUT_MS
            connection.readTimeout = READ_TIMEOUT_MS
            connection.instanceFollowRedirects = false
            connection.setRequestProperty("User-Agent", "WebifyUpdater/1.0")
            connection.setRequestProperty("Accept", "application/json, application/octet-stream, */*")
            val code = connection.responseCode
            if (code in 300..399 && redirects < MAX_REDIRECTS) {
                val location = connection.getHeaderField("Location")
                connection.disconnect()
                if (location.isNullOrBlank()) throw IOException("Редирект без адреса")
                current = URL(URL(current), location).toString()
                redirects++
                continue
            }
            if (code != HttpURLConnection.HTTP_OK) {
                connection.disconnect()
                throw IOException("Сервер ответил HTTP $code")
            }
            return connection
        }
    }

    private fun sha256Hex(file: File): String {
        val digest = MessageDigest.getInstance("SHA-256")
        file.inputStream().use { input ->
            val buf = ByteArray(64 * 1024)
            while (true) {
                val read = input.read(buf)
                if (read < 0) break
                digest.update(buf, 0, read)
            }
        }
        return digest.digest().joinToString("") { String.format(Locale.US, "%02x", it) }
    }
}
