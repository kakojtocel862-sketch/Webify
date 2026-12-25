package org.webify.template

import android.content.Context
import android.net.Uri
import org.json.JSONObject

/**
 * Конфигурация, которую webify-core кладёт в assets/app_config.json.
 * Все поля имеют безопасные значения по умолчанию, чтобы шаблон можно было
 * запустить и без перепаковки.
 */
data class PermissionsConfig(
    val camera: Boolean = false,
    val microphone: Boolean = false,
    val geolocation: Boolean = false,
    val notifications: Boolean = false,
    val clipboard: Boolean = true,
    val downloads: Boolean = true,
)

data class AndroidOptions(
    val orientation: String = "auto",
)

data class UpdateOptions(
    /** Ссылка на JSON-манифест обновлений; пусто — проверка выключена. */
    val url: String = "",
)

data class AppConfig(
    val schemaVersion: Int = 1,
    val appName: String = "Webify App",
    val packageId: String = "org.webify.template",
    val versionName: String = "1.0.0",
    val versionCode: Int = 1,
    val sourceKind: String = "folder",
    val launchMode: String = "local", // "local" | "url"
    val startUrl: String = "",
    val entry: String = "index.html",
    val themeColor: String = "#006A60",
    val backgroundColor: String = "#F4FBF7",
    val statusBarColor: String = "#006A60",
    val navigationBarColor: String = "#00382F",
    val fullscreen: Boolean = false,
    val allowZoom: Boolean = false,
    val pullToRefresh: Boolean = true,
    val allowDevtools: Boolean = false,
    val openExternalLinksInBrowser: Boolean = true,
    val pinCode: String = "",
    val permissions: PermissionsConfig = PermissionsConfig(),
    val android: AndroidOptions = AndroidOptions(),
    val update: UpdateOptions = UpdateOptions(),
) {
    val isUrlMode: Boolean get() = launchMode == "url" && startUrl.isNotBlank()

    val urlHost: String?
        get() = runCatching { Uri.parse(startUrl).host }.getOrNull()

    companion object {
        const val ASSET_DOMAIN = "appassets.androidplatform.net"
        const val ASSET_BASE_URL = "https://$ASSET_DOMAIN/assets/www/"

        fun load(context: Context): AppConfig {
            val raw = try {
                context.assets.open("app_config.json")
                    .bufferedReader(Charsets.UTF_8)
                    .use { it.readText() }
            } catch (_: Exception) {
                return AppConfig()
            }
            return parse(raw)
        }

        fun parse(raw: String): AppConfig {
            return try {
                val j = JSONObject(raw)
                val p = j.optJSONObject("permissions") ?: JSONObject()
                val a = j.optJSONObject("android") ?: JSONObject()
                val u = j.optJSONObject("update") ?: JSONObject()
                AppConfig(
                    schemaVersion = j.optInt("schema_version", 1),
                    appName = j.optString("app_name", "Webify App"),
                    packageId = j.optString("package_id", "org.webify.template"),
                    versionName = j.optString("version_name", "1.0.0"),
                    versionCode = j.optInt("version_code", 1),
                    sourceKind = j.optString("source_kind", "folder"),
                    launchMode = j.optString("launch_mode", "local"),
                    startUrl = j.optString("start_url", ""),
                    entry = j.optString("entry", "index.html")
                        .trimStart('/')
                        .ifBlank { "index.html" },
                    themeColor = j.optString("theme_color", "#006A60"),
                    backgroundColor = j.optString("background_color", "#F4FBF7"),
                    statusBarColor = j.optString("status_bar_color", "#006A60"),
                    navigationBarColor = j.optString("navigation_bar_color", "#00382F"),
                    fullscreen = j.optBoolean("fullscreen", false),
                    allowZoom = j.optBoolean("allow_zoom", false),
                    pullToRefresh = j.optBoolean("pull_to_refresh", true),
                    allowDevtools = j.optBoolean("allow_devtools", false),
                    openExternalLinksInBrowser = j.optBoolean(
                        "open_external_links_in_browser", true
                    ),
                    pinCode = j.optString("pin_code", ""),
                    permissions = PermissionsConfig(
                        camera = p.optBoolean("camera", false),
                        microphone = p.optBoolean("microphone", false),
                        geolocation = p.optBoolean("geolocation", false),
                        notifications = p.optBoolean("notifications", false),
                        clipboard = p.optBoolean("clipboard", true),
                        downloads = p.optBoolean("downloads", true),
                    ),
                    android = AndroidOptions(
                        orientation = a.optString("orientation", "auto"),
                    ),
                    update = UpdateOptions(
                        url = u.optString("url", "").trim(),
                    ),
                )
            } catch (_: Exception) {
                AppConfig()
            }
        }
    }
}
