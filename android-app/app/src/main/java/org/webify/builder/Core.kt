package org.webify.builder

import uniffi.webify_core.BuildReport
import uniffi.webify_core.BuildRequest
import uniffi.webify_core.SavedProject
import uniffi.webify_core.PluginInfo
import uniffi.webify_core.TemplateStatus
import uniffi.webify_core.appVersion
import uniffi.webify_core.buildApp
import uniffi.webify_core.configureNodeRuntime as configureNodeRuntimeNative
import uniffi.webify_core.deleteSavedProject
import uniffi.webify_core.exportProjectBundle
import uniffi.webify_core.importProjectBundle
import uniffi.webify_core.listPlugins as listPluginsNative
import uniffi.webify_core.listSavedProjects
import uniffi.webify_core.newBuildRequest
import uniffi.webify_core.prepareUpdateRequest
import uniffi.webify_core.removePlugin as removePluginNative
import uniffi.webify_core.setPluginEnabled as setPluginEnabledNative
import uniffi.webify_core.installPluginZip as installPluginZipNative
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
     * Настраивает мобильную среду Node.js для сборки проектов Google AI Studio:
     * пути к нативному лаунчеру Node.js Mobile, npm-cli.js, драйверу Vite,
     * Intl-полифиллу и бинарю esbuild для текущего ABI.
     */
    fun configureNodeRuntime(
        nodeBin: String,
        npmCli: String,
        buildDriver: String,
        intlShim: String,
        esbuildBin: String,
    ): Result<Unit> = guardCore {
        configureNodeRuntimeNative(nodeBin, npmCli, buildDriver, intlShim, esbuildBin)
    }

    /**
     * Собирает приложения в [outputDir]. Вызывать с IO-диспетчера:
     * сборка APK/PE/ELF и подпись заметно нагружают процессор.
     */
    fun build(request: BuildRequest, outputDir: String): BuildOutcome {
        return try {
            BuildOutcome.Success(buildApp(request, outputDir))
        } catch (e: UnsatisfiedLinkError) {
            BuildOutcome.Failure(missingCoreMessage())
        } catch (e: LinkageError) {
            BuildOutcome.Failure(linkageMessage(e))
        } catch (e: Exception) {
            // Сюда приходят WebifyException (flat error UniFFI) и любые другие сбои.
            BuildOutcome.Failure(
                e.message?.takeIf { it.isNotBlank() } ?: "Не удалось собрать приложение"
            )
        }
    }

    /** Сохранённые проекты из `<storageDir>/.webify/projects` (свежие первыми). */
    fun listProjects(storageDir: String): Result<List<SavedProject>> = guardCore {
        listSavedProjects(storageDir)
    }

    /**
     * Готовит запрос на обновление: `version_code + 1`, патч-версия
     * `version_name` и прежние package id / ключ подписи.
     */
    fun prepareUpdate(project: SavedProject): Result<BuildRequest> = guardCore {
        prepareUpdateRequest(project)
    }

    /** Удаляет сохранённый проект; [deleteKeys] — вместе с ключами подписи. */
    fun deleteProject(
        storageDir: String,
        packageId: String,
        deleteKeys: Boolean = false,
    ): Result<Unit> = guardCore {
        deleteSavedProject(storageDir, packageId, deleteKeys)
    }

    /** Упаковывает проект, иконку и ключи в `.webify-proj`; возвращает путь бандла. */
    fun exportProject(
        storageDir: String,
        packageId: String,
        bundlePath: String,
    ): Result<String> = guardCore {
        exportProjectBundle(storageDir, packageId, bundlePath)
    }

    /** Импортирует `.webify-proj` в [storageDir] и возвращает восстановленный проект. */
    fun importProject(storageDir: String, bundlePath: String): Result<SavedProject> = guardCore {
        importProjectBundle(storageDir, bundlePath)
    }

    /** Список плагинов Webify из `<storageDir>/.webify/plugins` (включая встроенные). */
    fun listPlugins(storageDir: String): Result<List<PluginInfo>> = guardCore {
        listPluginsNative(storageDir)
    }

    /** Устанавливает ZIP-плагин с `plugin.json` в `<storageDir>/.webify/plugins`. */
    fun installPlugin(storageDir: String, zipPath: String): Result<PluginInfo> = guardCore {
        installPluginZipNative(storageDir, zipPath)
    }

    /** Включает или выключает установленный плагин. */
    fun setPluginEnabled(
        storageDir: String,
        pluginId: String,
        enabled: Boolean,
    ): Result<PluginInfo> = guardCore {
        setPluginEnabledNative(storageDir, pluginId, enabled)
    }

    /** Удаляет пользовательский плагин (встроенные удалить нельзя). */
    fun removePlugin(storageDir: String, pluginId: String): Result<Unit> = guardCore {
        removePluginNative(storageDir, pluginId)
    }

    /**
     * Прячет `LinkageError` (нативная библиотека не загрузилась) и прочие
     * исключения UniFFI в `Result`, чтобы UI показывал понятный текст.
     */
    private inline fun <T> guardCore(block: () -> T): Result<T> {
        return try {
            Result.success(block())
        } catch (e: UnsatisfiedLinkError) {
            Result.failure(IllegalStateException(missingCoreMessage()))
        } catch (e: LinkageError) {
            Result.failure(IllegalStateException(linkageMessage(e)))
        } catch (e: Exception) {
            Result.failure(
                IllegalStateException(
                    e.message?.takeIf { it.isNotBlank() } ?: "Ошибка ядра webify-core"
                )
            )
        }
    }

    private fun missingCoreMessage(): String =
        "Ядро webify-core не подключено к этой сборке: не найдена нативная библиотека " +
            "libwebify_core.so или сгенерированные Kotlin-биндинги UniFFI. " +
            "Соберите APK через CI (job android-app подкладывает jniLibs и биндинги)."

    private fun linkageMessage(e: LinkageError): String =
        "Не удалось загрузить нативное ядро webify-core: " +
            (e.message ?: e.javaClass.simpleName)
}
