package org.webify.builder

import android.app.Activity
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import androidx.annotation.StringRes
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Color

/**
 * Темы приложения Webify («App Themes»): палитра Compose, карточка выбора
 * и собственный значок в лаунчере Android через activity-alias.
 *
 * Список иконок и alias'ов синхронизирован с AndroidManifest.xml и
 * scripts/gen_theme_icons.py.
 */
data class AppThemeOption(
    val id: String,
    @StringRes val nameRes: Int,
    @StringRes val descriptionRes: Int,
    val aliasName: String,
    /**
     * Растровый preview для Compose (`painterResource`). Нельзя передавать
     * `R.mipmap.ic_launcher*`: на API 26+ это adaptive-icon XML, который
     * painterResource не умеет декодировать и роняет вкладку «Темы».
     */
    val iconRes: Int,
    /** null — стандартная светлая/тёмная палитра Webify. */
    val lightPalette: WColors? = null,
    val darkPalette: WColors? = null,
) {
    fun palette(systemDark: Boolean): WColors = when {
        darkPalette != null -> darkPalette
        systemDark -> DarkWColors
        else -> LightWColors
    }

    fun previewPalette(): WColors = darkPalette ?: lightPalette ?: DarkWColors
}

// ---------------------------------------------------------------------------
// Палитры авторских тем (первая — Watch_Dogs 1 / ctOS)
// ---------------------------------------------------------------------------

private val WatchDogsColors = WColors(
    surface = Color(0xFF000000),
    onSurface = Color(0xFFF4F7F8),
    onSurfaceVariant = Color(0xFF9AA7AC),
    surfaceContainerLowest = Color(0xFF020405),
    surfaceContainerLow = Color(0xFF0A0E10),
    surfaceContainer = Color(0xFF0F1518),
    surfaceContainerHigh = Color(0xFF161E22),
    surfaceContainerHighest = Color(0xFF1F2A2F),
    primary = Color(0xFF19E3FF),
    onPrimary = Color(0xFF001418),
    primaryContainer = Color(0xFF06323C),
    onPrimaryContainer = Color(0xFFB8F6FF),
    secondary = Color(0xFFE8EDEF),
    onSecondary = Color(0xFF0A0E10),
    secondaryContainer = Color(0xFF232D31),
    onSecondaryContainer = Color(0xFFF4F7F8),
    outline = Color(0xFF58686E),
    outlineVariant = Color(0xFF273338),
    highlight = Color(0xFFFF2B3E),
    onHighlight = Color(0xFFFFFFFF),
    positive = Color(0xFF55E6A5),
    error = Color(0xFFFF4657),
    onError = Color(0xFF1F0004),
    errorContainer = Color(0xFF5C0A14),
    onErrorContainer = Color(0xFFFFD9DC),
    scrim = Color(0xCC000000),
)

private val SynthwaveColors = WColors(
    surface = Color(0xFF120725),
    onSurface = Color(0xFFF7E9FF),
    onSurfaceVariant = Color(0xFFC6AEDB),
    surfaceContainerLowest = Color(0xFF0B0418),
    surfaceContainerLow = Color(0xFF1A0C32),
    surfaceContainer = Color(0xFF22113F),
    surfaceContainerHigh = Color(0xFF2C1850),
    surfaceContainerHighest = Color(0xFF382063),
    primary = Color(0xFFFF4FA8),
    onPrimary = Color(0xFF3A0020),
    primaryContainer = Color(0xFF641340),
    onPrimaryContainer = Color(0xFFFFD8EA),
    secondary = Color(0xFF40E4FF),
    onSecondary = Color(0xFF002A33),
    secondaryContainer = Color(0xFF133D52),
    onSecondaryContainer = Color(0xFFC7F6FF),
    outline = Color(0xFF8D74A6),
    outlineVariant = Color(0xFF453061),
    highlight = Color(0xFFFFE45C),
    onHighlight = Color(0xFF2C2300),
    positive = Color(0xFF6DFFC4),
    error = Color(0xFFFF6B81),
    onError = Color(0xFF3B0010),
    errorContainer = Color(0xFF6B0B23),
    onErrorContainer = Color(0xFFFFD9DF),
    scrim = Color(0xCC080112),
)

private val NordicColors = WColors(
    surface = Color(0xFF07182B),
    onSurface = Color(0xFFE4F2FF),
    onSurfaceVariant = Color(0xFFA7C0D6),
    surfaceContainerLowest = Color(0xFF040F1C),
    surfaceContainerLow = Color(0xFF0D2238),
    surfaceContainer = Color(0xFF122B45),
    surfaceContainerHigh = Color(0xFF193652),
    surfaceContainerHighest = Color(0xFF224462),
    primary = Color(0xFF8BD3FF),
    onPrimary = Color(0xFF00293F),
    primaryContainer = Color(0xFF0D4B71),
    onPrimaryContainer = Color(0xFFD6EEFF),
    secondary = Color(0xFFB8D9CC),
    onSecondary = Color(0xFF16332A),
    secondaryContainer = Color(0xFF23473D),
    onSecondaryContainer = Color(0xFFD5F4E8),
    outline = Color(0xFF7B98AF),
    outlineVariant = Color(0xFF2C4862),
    highlight = Color(0xFFE8F6FF),
    onHighlight = Color(0xFF0B2940),
    positive = Color(0xFF7DE0B0),
    error = Color(0xFFFF9A9A),
    onError = Color(0xFF3F0000),
    errorContainer = Color(0xFF6E1117),
    onErrorContainer = Color(0xFFFFDAD9),
    scrim = Color(0xCC020A14),
)

private val SolarColors = WColors(
    surface = Color(0xFF1B0F06),
    onSurface = Color(0xFFFFF0DD),
    onSurfaceVariant = Color(0xFFD6B797),
    surfaceContainerLowest = Color(0xFF110803),
    surfaceContainerLow = Color(0xFF26160A),
    surfaceContainer = Color(0xFF301D0E),
    surfaceContainerHigh = Color(0xFF3D2613),
    surfaceContainerHighest = Color(0xFF4C3019),
    primary = Color(0xFFFFB224),
    onPrimary = Color(0xFF3A2400),
    primaryContainer = Color(0xFF6A4208),
    onPrimaryContainer = Color(0xFFFFE1B5),
    secondary = Color(0xFFFF8F5E),
    onSecondary = Color(0xFF3D1300),
    secondaryContainer = Color(0xFF572510),
    onSecondaryContainer = Color(0xFFFFDCCB),
    outline = Color(0xFFAA8B6C),
    outlineVariant = Color(0xFF553C24),
    highlight = Color(0xFFE8FF6A),
    onHighlight = Color(0xFF232E00),
    positive = Color(0xFF9EE073),
    error = Color(0xFFFF736B),
    onError = Color(0xFF3D0000),
    errorContainer = Color(0xFF6B100C),
    onErrorContainer = Color(0xFFFFDAD6),
    scrim = Color(0xCC140B03),
)

/** Каталог тем приложения и переключение launcher-иконки. */
object AppThemeStore {
    const val PREFS_NAME = "webify_prefs"
    const val KEY_THEME = "app_theme_id"
    const val DEFAULT_ID = "webify"

    /** Порядок карточек в разделе «Темы»: авторские темы, затем базовые. */
    val themes: List<AppThemeOption> = listOf(
        AppThemeOption(
            id = "watchdogs",
            nameRes = R.string.theme_watchdogs_name,
            descriptionRes = R.string.theme_watchdogs_description,
            aliasName = "org.webify.builder.MainActivityWatchDogs",
            iconRes = R.drawable.theme_preview_watchdogs,
            lightPalette = WatchDogsColors,
            darkPalette = WatchDogsColors,
        ),
        AppThemeOption(
            id = "synthwave",
            nameRes = R.string.theme_synthwave_name,
            descriptionRes = R.string.theme_synthwave_description,
            aliasName = "org.webify.builder.MainActivitySynthwave",
            iconRes = R.drawable.theme_preview_synthwave,
            lightPalette = SynthwaveColors,
            darkPalette = SynthwaveColors,
        ),
        AppThemeOption(
            id = "nordic",
            nameRes = R.string.theme_nordic_name,
            descriptionRes = R.string.theme_nordic_description,
            aliasName = "org.webify.builder.MainActivityNordic",
            iconRes = R.drawable.theme_preview_nordic,
            lightPalette = NordicColors,
            darkPalette = NordicColors,
        ),
        AppThemeOption(
            id = "solar",
            nameRes = R.string.theme_solar_name,
            descriptionRes = R.string.theme_solar_description,
            aliasName = "org.webify.builder.MainActivitySolar",
            iconRes = R.drawable.theme_preview_solar,
            lightPalette = SolarColors,
            darkPalette = SolarColors,
        ),
        AppThemeOption(
            id = DEFAULT_ID,
            nameRes = R.string.theme_webify_name,
            descriptionRes = R.string.theme_webify_description,
            aliasName = "org.webify.builder.MainActivityWebify",
            iconRes = R.drawable.theme_preview_webify,
        ),
    )

    val defaultTheme: AppThemeOption get() = findById(DEFAULT_ID)!!

    fun findById(id: String?): AppThemeOption? =
        themes.firstOrNull { it.id == id } ?: themes.firstOrNull { it.id == DEFAULT_ID }

    fun selectedId(context: Context): String {
        val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        val raw = prefs.getString(KEY_THEME, DEFAULT_ID) ?: DEFAULT_ID
        return if (themes.any { it.id == raw }) raw else DEFAULT_ID
    }

    fun selected(context: Context): AppThemeOption =
        findById(selectedId(context)) ?: defaultTheme

    fun setSelected(context: Context, id: String): AppThemeOption {
        val theme = findById(id) ?: defaultTheme
        val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        prefs.edit().putString(KEY_THEME, theme.id).apply()
        return theme
    }

    private fun effectiveEnabled(context: Context, aliasName: String): Boolean {
        val component = ComponentName(context.packageName, aliasName)
        val state = runCatching {
            context.packageManager.getComponentEnabledSetting(component)
        }.getOrDefault(PackageManager.COMPONENT_ENABLED_STATE_DEFAULT)
        return when (state) {
            PackageManager.COMPONENT_ENABLED_STATE_ENABLED -> true
            PackageManager.COMPONENT_ENABLED_STATE_DISABLED,
            PackageManager.COMPONENT_ENABLED_STATE_DISABLED_USER,
            PackageManager.COMPONENT_ENABLED_STATE_DISABLED_UNTIL_USED
            -> false
            else -> aliasName == "org.webify.builder.MainActivityWebify"
        }
    }

    /**
     * Включает alias выбранной темы и выключает остальные. Сначала включаем
     * новый alias, потом выключаем старые — лаунчер не остаётся без иконки.
     * Возвращает true, если состояние компонентов изменилось.
     */
    fun applyLauncherAlias(context: Context, themeId: String): Boolean {
        val chosen = findById(themeId) ?: defaultTheme
        val pm = context.packageManager
        val pkg = context.packageName
        var changed = false
        // 1. Включаем выбранный alias.
        val chosenComponent = ComponentName(pkg, chosen.aliasName)
        val chosenState = runCatching { pm.getComponentEnabledSetting(chosenComponent) }
            .getOrDefault(PackageManager.COMPONENT_ENABLED_STATE_DEFAULT)
        if (chosenState != PackageManager.COMPONENT_ENABLED_STATE_ENABLED) {
            val ok = runCatching {
                pm.setComponentEnabledSetting(
                    chosenComponent,
                    PackageManager.COMPONENT_ENABLED_STATE_ENABLED,
                    PackageManager.DONT_KILL_APP,
                )
            }.isSuccess
            if (ok) changed = true
        }
        // 2. Выключаем все остальные alias'ы.
        for (theme in themes) {
            if (theme.id == chosen.id) continue
            if (!effectiveEnabled(context, theme.aliasName)) continue
            val ok = runCatching {
                pm.setComponentEnabledSetting(
                    ComponentName(pkg, theme.aliasName),
                    PackageManager.COMPONENT_ENABLED_STATE_DISABLED,
                    PackageManager.DONT_KILL_APP,
                )
            }.isSuccess
            if (ok) changed = true
        }
        return changed
    }

    /** Приводит alias'ы к сохранённой теме (например, после обновления APK). */
    fun syncLauncherAlias(context: Context) {
        applyLauncherAlias(context, selectedId(context))
    }

    /**
     * Перезапуск интерфейса после смены темы/иконки: запускает новый
     * MainActivity поверх задачи и закрывает старую.
     */
    fun restartApp(context: Context) {
        val activity = context.findActivity()
        val intent = Intent(context, MainActivity::class.java).apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK)
        }
        activity?.startActivity(intent) ?: context.startActivity(intent)
        if (activity is Activity) activity.finishAffinity()
    }
}

/** Текущая выбранная тема для Compose (меняется без перезапуска Activity). */
object AppThemeRuntime {
    var selectedId by mutableStateOf(AppThemeStore.DEFAULT_ID)
}
