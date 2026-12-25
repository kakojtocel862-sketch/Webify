package org.webify.builder

import uniffi.webify_core.BuildReport
import uniffi.webify_core.BuildRequest
import uniffi.webify_core.TemplateStatus
import uniffi.webify_core.appVersion
import uniffi.webify_core.buildApp
import uniffi.webify_core.newBuildRequest
import uniffi.webify_core.templatesStatus

/** Итог сборки без исключений наружу: ошибки ядра показываются текстом в UI. */
sealed interface BuildOutcome {
    data class Success(val report: BuildReport) : BuildOutcome
    data class Failure(val message: String) : BuildOutcome
}

/**
 * Тонкая обёртка над Kotlin-биндингами UniFFI (пакет `uniffi.webify_core`).
 *
 * Биндинги генерируются в CI из `libwebify_core.so` и кладутся в
 * `app/src/main/java/uniffi/webify_core/webify_core.kt`; при локальной сборке
 * без них модуль просто не скомпилируется — это ожидаемо, см. README.
 */
object Core {
    /** Версия ядра (`webify-core`), либо «—», если библиотека не загрузилась. */
    val version: String
        get() = runCatching { appVersion() }.getOrNull()?.takeIf { it.isNotBlank() } ?: "—"

    /** Какие шаблоны раннеров встроены в эту сборку ядра; null — ядро не загрузилось. */
    val templates: TemplateStatus?
        get() = runCatching { templatesStatus() }.getOrNull()

    /** Запрос со значениями по умолчанию (package id и версия — из названия). */
    fun newRequest(appName: String): BuildRequest = newBuildRequest(appName)

    /**
     * Собирает приложения в [outputDir]. Вызывать с IO-диспетчера:
     * сборка APK/PE/ELF и подпись заметно нагружают процессор.
     */
    fun build(request: BuildRequest, outputDir: String): BuildOutcome {
        return try {
            BuildOutcome.Success(buildApp(request, outputDir))
        } catch (e: UnsatisfiedLinkError) {
            BuildOutcome.Failure(
                "Ядро webify-core не подключено к этой сборке: не найдена нативная библиотека " +
                    "libwebify_core.so или сгенерированные Kotlin-биндинги UniFFI. " +
                    "Соберите APK через CI (job android-app подкладывает jniLibs и биндинги)."
            )
        } catch (e: LinkageError) {
            BuildOutcome.Failure(
                "Не удалось загрузить нативное ядро webify-core: " +
                    (e.message ?: e.javaClass.simpleName)
            )
        } catch (e: Exception) {
            // Сюда приходят WebifyException (flat error UniFFI) и любые другие сбои.
            BuildOutcome.Failure(
                e.message?.takeIf { it.isNotBlank() } ?: "Не удалось собрать приложение"
            )
        }
    }
}
