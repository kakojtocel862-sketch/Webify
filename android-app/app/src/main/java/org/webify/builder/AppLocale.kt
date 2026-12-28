package org.webify.builder

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.content.res.Configuration
import java.util.Locale

/**
 * Язык интерфейса: системный (по умолчанию), English, Русский, Українська,
 * Қазақша или Español.
 *
 * Выбор хранится в SharedPreferences. Activity оборачивает базовый контекст
 * в [attachBaseContext] до создания разметки, а ViewModel (у которого контекст
 * Application, не получающий локаль Activity) берёт строки через [wrap].
 */
object AppLocale {
    const val PREFS_NAME = "webify_prefs"
    const val KEY_LANGUAGE = "ui_language"

    const val SYSTEM = "system"
    const val ENGLISH = "en"
    const val RUSSIAN = "ru"
    const val UKRAINIAN = "uk"
    const val KAZAKH = "kk"
    const val SPANISH = "es"

    fun selected(context: Context): String {
        val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        return prefs.getString(KEY_LANGUAGE, SYSTEM) ?: SYSTEM
    }

    fun set(context: Context, value: String) {
        val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        prefs.edit().putString(KEY_LANGUAGE, value).apply()
    }

    /** Контекст с выбранной локалью для строк из ресурсов. */
    fun wrap(base: Context): Context {
        val choice = selected(base)
        val locale = when (choice) {
            RUSSIAN -> Locale.forLanguageTag("ru")
            UKRAINIAN -> Locale.forLanguageTag("uk")
            KAZAKH -> Locale.forLanguageTag("kk")
            SPANISH -> Locale.forLanguageTag("es")
            ENGLISH -> Locale.ENGLISH
            else -> base.resources.configuration.locales[0]
        }
        Locale.setDefault(locale)
        if (choice == SYSTEM) return base
        val config = Configuration(base.resources.configuration)
        config.setLocale(locale)
        return base.createConfigurationContext(config)
    }
}

/** Ищет Activity в цепочке ContextWrapper (для пересоздания экрана при смене языка). */
tailrec fun Context.findActivity(): Activity? = when (this) {
    is Activity -> this
    is ContextWrapper -> baseContext.findActivity()
    else -> null
}
