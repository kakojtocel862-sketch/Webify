package org.webify.builder

import android.app.Application
import android.content.ContentResolver
import android.content.Context
import android.content.Intent
import android.content.SharedPreferences
import android.content.res.AssetManager
import android.graphics.BitmapFactory
import android.net.Uri
import android.os.Build
import android.provider.OpenableColumns
import androidx.annotation.StringRes
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.documentfile.provider.DocumentFile
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.webify_core.BuildArtifact
import uniffi.webify_core.BuildReport
import uniffi.webify_core.BuildRequest
import uniffi.webify_core.Platform
import uniffi.webify_core.PluginInfo
import uniffi.webify_core.SavedProject
import uniffi.webify_core.SourceKind
import uniffi.webify_core.TemplateStatus
import java.io.File
import java.io.IOException
import java.util.UUID

enum class SourceType(val label: String) {
    URL("URL"),
    HTML("HTML"),
    ZIP("ZIP"),
    GOOGLE_AI_STUDIO("AI Studio"),
}

/** Вкладки основного экрана: сборка новой версии или сохранённые проекты. */
enum class BuilderTab(@StringRes val labelRes: Int) {
    BUILD(R.string.tab_build),
    PROJECTS(R.string.tab_projects),
    THEMES(R.string.tab_themes),
    PLUGINS(R.string.tab_plugins),
}

/** Сохранённый проект с уже декодированной иконкой для карточки в списке. */
data class ProjectItem(
    val saved: SavedProject,
    val icon: ImageBitmap? = null,
)

/** Активный режим обновления: исходный проект и подготовленный запрос. */
data class UpdateTarget(
    val project: SavedProject,
    val request: BuildRequest,
)

enum class HtmlMode(@StringRes val labelRes: Int) {
    TEXT(R.string.html_mode_text),
    FILE(R.string.html_mode_file),
}

enum class Screen {
    FORM,
    RESULT,
}

/** Состояние формы сборщика. */
data class FormState(
    val appName: String = "",
    val packageId: String = "",
    val versionName: String = "1.0.0",
    val versionCode: String = "1",
    val sourceType: SourceType = SourceType.URL,
    val url: String = "",
    val htmlMode: HtmlMode = HtmlMode.TEXT,
    val htmlText: String = "",
    val htmlPath: String? = null,
    val htmlFileName: String? = null,
    val zipPath: String? = null,
    val zipFileName: String? = null,
    /** Исходник Google AI Studio / Vite (ZIP) для сборки через Node.js/npm. */
    val aiStudioPath: String? = null,
    val aiStudioFileName: String? = null,
    val iconPath: String? = null,
    val iconName: String? = null,
    val platforms: Set<Platform> = setOf(
        Platform.ANDROID,
        Platform.WINDOWS,
        Platform.LINUX,
        Platform.MAC_OS,
    ),
    val fullscreen: Boolean = false,
    val allowZoom: Boolean = false,
    val pullToRefresh: Boolean = true,
    val allowDevtools: Boolean = false,
    val camera: Boolean = false,
    val microphone: Boolean = false,
    val geolocation: Boolean = false,
    val notifications: Boolean = false,
    val pinCode: String = "",
    /** Ориентация Android-приложения: auto | portrait | landscape. */
    val orientation: String = "auto",
    /** Ссылка на JSON-манифест обновлений; пусто — проверка выключена. */
    val updateUrl: String = "",
    /** Цвета темы приложения (переносятся в обновление без изменений). */
    val themeColor: String = BRAND_THEME_COLOR,
    val backgroundColor: String = BRAND_BACKGROUND_COLOR,
    /** Размер и изменяемость окна desktop-раннера. */
    val windowWidth: Int = 1280,
    val windowHeight: Int = 800,
    val windowResizable: Boolean = true,
)

class WebifyViewModel(application: Application) : AndroidViewModel(application) {

    private val prefs: SharedPreferences =
        application.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    var form by mutableStateOf(FormState())
        private set

    /** Настроена ли мобильная среда Node.js (один раз за процесс). */
    private var nodeRuntimeConfigured = false

    var screen by mutableStateOf(Screen.FORM)
        private set

    /** Текущая вкладка экрана формы: «Сборка» или «Проекты». */
    var tab by mutableStateOf(BuilderTab.BUILD)
        private set

    /** Сохранённые проекты из `<outputDir>/.webify/projects`. */
    var projects by mutableStateOf<List<ProjectItem>>(emptyList())
        private set

    var projectsLoading by mutableStateOf(false)
        private set

    var projectsNotice by mutableStateOf<String?>(null)
        private set

    var projectsError by mutableStateOf<String?>(null)
        private set

    /** Режим обновления выбранного проекта; null — обычная сборка. */
    var updateTarget by mutableStateOf<UpdateTarget?>(null)
        private set

    /** Путь к только что собранному APK обновления для мгновенной установки. */
    var installApkPath by mutableStateOf<String?>(null)
        private set

    var building by mutableStateOf(false)
        private set

    var stage by mutableStateOf("")
        private set

    var report by mutableStateOf<BuildReport?>(null)
        private set

    var error by mutableStateOf<String?>(null)
        private set

    var notice by mutableStateOf<String?>(null)
        private set

    /** Уменьшенная копия выбранной иконки для превью (или null). */
    var iconPreview by mutableStateOf<ImageBitmap?>(null)
        private set

    /** Установленные плагины Webify (встроенные + пользовательские). */
    var plugins by mutableStateOf<List<PluginInfo>>(emptyList())
        private set

    var pluginsLoading by mutableStateOf(false)
        private set

    var pluginsInstalling by mutableStateOf(false)
        private set

    var pluginsError by mutableStateOf<String?>(null)
        private set

    var pluginsNotice by mutableStateOf<String?>(null)
        private set

    /** id темы, для которой нужно перезапустить приложение после смены. */
    var themeRestartId by mutableStateOf<String?>(null)
        private set

    /** Папка результатов внутри внешнего хранилища приложения — доступна без разрешений. */
    val outputDir: String = File(
        application.getExternalFilesDir(null) ?: application.filesDir,
        "Webify",
    ).absolutePath

    val coreVersion: String = Core.version
    val templates: TemplateStatus? = Core.templates

    /** Кеш предзагруженных npm-пакетов и Tailwind во внутреннем хранилище. */
    private val webifyCacheDir: String = File(application.filesDir, "webify-cache").absolutePath

    /** Контекст с выбранным языком интерфейса для строк из ресурсов. */
    private fun loc(): Context = AppLocale.wrap(getApplication())

    private fun str(@StringRes id: Int, vararg args: Any): String = loc().getString(id, *args)

    /** Первый запуск: предлагаем выбрать, куда копировать готовые приложения. */
    var showLocationSetup by mutableStateOf(!prefs.getBoolean(KEY_SETUP_DONE, false))
        private set

    /** Постоянное SAF-дерево для копирования артефактов (строка URI) или null. */
    var saveTreeUri by mutableStateOf(prefs.getString(KEY_TREE_URI, null))
        private set

    var saveTreeLabel by mutableStateOf(prefs.getString(KEY_TREE_LABEL, null))
        private set

    /** Куда скопированы файлы последней сборки (если выбрана своя папка). */
    var copiedTo by mutableStateOf<String?>(null)
        private set

    /** Описание места сохранения для формы и экрана результата. */
    fun saveLocationSummary(): String =
        if (saveTreeUri != null) {
            str(R.string.location_chosen_folder, saveTreeLabel ?: str(R.string.selected_folder))
        } else {
            str(R.string.location_default_folder)
        }

    /** Запоминает выбранную в SAF папку и продлевает доступ к ней. */
    fun onLocationTreePicked(uri: Uri?) {
        if (uri == null) return
        val app = getApplication<Application>()
        val flags = Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
        runCatching { app.contentResolver.takePersistableUriPermission(uri, flags) }
        val label = DocumentFile.fromTreeUri(app, uri)?.name
            ?: uri.lastPathSegment?.substringAfterLast('/')
            ?: str(R.string.selected_folder)
        saveTreeUri = uri.toString()
        saveTreeLabel = label
        prefs.edit()
            .putString(KEY_TREE_URI, saveTreeUri)
            .putString(KEY_TREE_LABEL, label)
            .apply()
        error = null
    }

    fun finishLocationSetup() {
        prefs.edit().putBoolean(KEY_SETUP_DONE, true).apply()
        showLocationSetup = false
    }

    /** Оставить служебную папку приложения (выбор SAF-папки сбрасывается). */
    fun keepDefaultLocation() {
        saveTreeUri = null
        saveTreeLabel = null
        prefs.edit().remove(KEY_TREE_URI).remove(KEY_TREE_LABEL).apply()
    }

    /** Сбросить выбранную папку из формы — снова копировать некуда, файлы в служебной. */
    fun resetSaveLocation() {
        keepDefaultLocation()
        notify(str(R.string.files_stay_private_toast))
    }

    fun update(transform: (FormState) -> FormState) {
        form = transform(form)
        error = null
    }

    fun notify(message: String) {
        notice = message
    }

    fun reportError(message: String?) {
        error = message
    }

    fun clearNotice() {
        notice = null
    }

    fun backToForm() {
        screen = Screen.FORM
        error = null
        notice = null
    }

    fun togglePlatform(platform: Platform) {
        update { state ->
            val next = if (platform in state.platforms) {
                state.platforms - platform
            } else {
                state.platforms + platform
            }
            state.copy(platforms = next)
        }
    }

    fun clearHtmlFile() {
        update { it.copy(htmlPath = null, htmlFileName = null) }
    }

    fun clearZip() {
        update { it.copy(zipPath = null, zipFileName = null) }
    }

    fun clearAiStudio() {
        update { it.copy(aiStudioPath = null, aiStudioFileName = null) }
    }

    /**
     * Готовит мобильную среду Node.js: распаковывает npm и JS-драйвер из
     * assets во внутреннее хранилище и передаёт пути в ядро. Вызывать с IO.
     */
    private fun ensureNodeRuntime(): String? {
        if (nodeRuntimeConfigured) return null
        val app = getApplication<Application>()
        val abi = Build.SUPPORTED_ABIS.firstOrNull { it in SUPPORTED_NODE_ABIS }
            ?: return str(
                R.string.vm_node_runtime_unsupported,
                Build.SUPPORTED_ABIS.joinToString(", "),
            )
        val libDir = File(app.applicationInfo.nativeLibraryDir)
        val nodeBin = File(libDir, "libwebify_node.so")
        val esbuildBin = File(libDir, "libwebify_esbuild.so")
        if (!nodeBin.isFile || !esbuildBin.isFile) {
            return str(R.string.vm_node_runtime_missing, abi)
        }

        val nodeDir = File(app.filesDir, "node")
        val marker = File(nodeDir, ".webify-runtime-version")
        val expectedVersion = "$NODE_RUNTIME_VERSION:${BuildConfig.VERSION_NAME}"
        val npmCli = File(nodeDir, "npm/bin/npm-cli.js")
        val driver = File(nodeDir, "webify_build_driver.js")
        val shim = File(nodeDir, "intl_shim.js")
        val needsExtract = !marker.isFile ||
            runCatching { marker.readText() }.getOrNull() != expectedVersion ||
            !npmCli.isFile || !driver.isFile || !shim.isFile
        if (needsExtract) {
            runCatching {
                if (nodeDir.exists()) nodeDir.deleteRecursively()
                nodeDir.mkdirs()
                extractAssetDir(app.assets, "node", nodeDir)
                marker.writeText(expectedVersion)
            }.onFailure { error ->
                return str(
                    R.string.vm_node_runtime_extract_failed,
                    error.message ?: str(R.string.unknown_error),
                )
            }
        }
        if (!npmCli.isFile || !driver.isFile || !shim.isFile) {
            return str(R.string.vm_node_runtime_extract_failed, "missing files")
        }
        val configured = Core.configureNodeRuntime(
            nodeBin = nodeBin.absolutePath,
            npmCli = npmCli.absolutePath,
            buildDriver = driver.absolutePath,
            intlShim = shim.absolutePath,
            esbuildBin = esbuildBin.absolutePath,
        )
        configured.exceptionOrNull()?.let { error ->
            return error.message ?: str(R.string.vm_node_runtime_failed)
        }
        nodeRuntimeConfigured = true
        return null
    }

    private fun extractAssetDir(assets: AssetManager, assetPath: String, target: File) {
        val children = assets.list(assetPath).orEmpty()
        if (children.isEmpty()) {
            target.parentFile?.mkdirs()
            assets.open(assetPath).use { input ->
                target.outputStream().use { output -> input.copyTo(output) }
            }
            return
        }
        target.mkdirs()
        for (child in children) {
            extractAssetDir(assets, "$assetPath/$child", File(target, child))
        }
    }

    fun removeIcon() {
        iconPreview = null
        update { it.copy(iconPath = null, iconName = null) }
    }

    // ---------------------------------------------------------------------
    // Мои проекты и режим обновления
    // ---------------------------------------------------------------------

    fun selectTab(next: BuilderTab) {
        if (building) return
        tab = next
        when (next) {
            BuilderTab.PROJECTS -> refreshProjects()
            BuilderTab.PLUGINS -> refreshPlugins()
            else -> Unit
        }
    }

    // ---------------------------------------------------------------------
    // App Themes
    // ---------------------------------------------------------------------

    /** Выбирает тему приложения, меняет launcher-alias и просит перезапуск. */
    fun selectAppTheme(themeId: String) {
        if (themeId == AppThemeRuntime.selectedId) return
        val app = getApplication<Application>()
        val theme = AppThemeStore.setSelected(app, themeId)
        AppThemeRuntime.selectedId = theme.id
        AppThemeStore.applyLauncherAlias(app, theme.id)
        themeRestartId = theme.id
    }

    fun dismissThemeRestart() {
        themeRestartId = null
    }

    fun restartForTheme() {
        themeRestartId = null
        AppThemeStore.restartApp(getApplication())
    }

    // ---------------------------------------------------------------------
    // Plugins
    // ---------------------------------------------------------------------

    fun clearPluginsNotice() {
        pluginsError = null
        pluginsNotice = null
    }

    /** Перечитывает список плагинов из `<outputDir>/.webify/plugins`. */
    fun refreshPlugins(silent: Boolean = false) {
        if (pluginsLoading) return
        pluginsLoading = true
        if (!silent) clearPluginsNotice()
        viewModelScope.launch {
            val result = withContext(Dispatchers.IO) { Core.listPlugins(outputDir) }
            result
                .onSuccess { list ->
                    plugins = list
                    if (!silent) pluginsError = null
                }
                .onFailure { err ->
                    if (!silent) {
                        pluginsError = str(
                            R.string.vm_plugins_load_failed,
                            err.message ?: str(R.string.unknown_error),
                        )
                    }
                }
            pluginsLoading = false
        }
    }

    fun setPluginEnabled(pluginId: String, enabled: Boolean) {
        if (pluginsLoading) return
        clearPluginsNotice()
        viewModelScope.launch {
            val result = withContext(Dispatchers.IO) {
                Core.setPluginEnabled(outputDir, pluginId, enabled)
            }
            result
                .onSuccess { updated ->
                    plugins = plugins.map { if (it.id == updated.id) updated else it }
                    pluginsNotice = str(
                        if (enabled) R.string.plugin_enabled_toast else R.string.plugin_disabled_toast,
                        updated.name,
                    )
                }
                .onFailure { err ->
                    pluginsError = str(
                        R.string.vm_plugin_toggle_failed,
                        err.message ?: str(R.string.unknown_error),
                    )
                }
        }
    }

    /** Копирует выбранный ZIP во временный файл и устанавливает как плагин. */
    fun installPluginZip(uri: Uri) {
        if (pluginsInstalling) return
        pluginsInstalling = true
        clearPluginsNotice()
        viewModelScope.launch {
            val result = withContext(Dispatchers.IO) {
                runCatching {
                    val app = getApplication<Application>()
                    val temp = File(app.cacheDir, "plugin-${UUID.randomUUID()}.zip")
                    val input = app.contentResolver.openInputStream(uri)
                        ?: throw IOException(str(R.string.vm_empty_stream))
                    input.use { source ->
                        temp.outputStream().use { sink -> source.copyTo(sink) }
                    }
                    try {
                        Core.installPlugin(outputDir, temp.absolutePath).getOrThrow()
                    } finally {
                        temp.delete()
                    }
                }.mapCatching { it }
            }
            result
                .onSuccess { installed ->
                    pluginsInstalling = false
                    refreshPlugins(silent = true)
                    pluginsNotice = str(R.string.plugin_installed_toast, installed.name)
                }
                .onFailure { err ->
                    pluginsInstalling = false
                    pluginsError = str(
                        R.string.vm_plugin_install_failed,
                        err.message ?: str(R.string.unknown_error),
                    )
                }
        }
    }

    fun removePlugin(pluginId: String) {
        if (pluginsLoading) return
        clearPluginsNotice()
        viewModelScope.launch {
            val result = withContext(Dispatchers.IO) {
                Core.removePlugin(outputDir, pluginId)
            }
            result
                .onSuccess {
                    plugins = plugins.filterNot { it.id == pluginId }
                    pluginsNotice = str(R.string.plugin_removed_toast)
                }
                .onFailure { err ->
                    pluginsError = str(
                        R.string.vm_plugin_remove_failed,
                        err.message ?: str(R.string.unknown_error),
                    )
                }
        }
    }

    fun clearProjectsNotice() {
        projectsNotice = null
        projectsError = null
    }

    fun reportProjectsError(message: String?) {
        projectsError = message?.takeIf { it.isNotBlank() }
    }

    /** Перечитывает сохранённые проекты и их иконки. */
    fun refreshProjects(silent: Boolean = false) {
        if (projectsLoading) return
        projectsLoading = true
        if (!silent) {
            projectsNotice = null
            projectsError = null
        }
        viewModelScope.launch {
            val result = withContext(Dispatchers.IO) {
                Core.listProjects(outputDir).map { list ->
                    list.map { saved -> ProjectItem(saved, decodeIcon(saved.iconPath)) }
                }
            }
            result
                .onSuccess { items ->
                    projects = items
                    if (!silent) projectsError = null
                }
                .onFailure { err ->
                    if (!silent) {
                        projectsError = str(
                            R.string.vm_projects_load_failed,
                            err.message ?: str(R.string.unknown_error),
                        )
                    }
                }
            projectsLoading = false
        }
    }

    /**
     * Включает режим обновления проекта: подставляет настройки, увеличивает
     * `version_code` и патч-версию `version_name`, фиксирует Package ID.
     * Для URL сборка запускается сразу; для ZIP/HTML открывается форма,
     * где можно выбрать новый файл (или оставить прежний) и собрать обновление.
     */
    fun startUpdate(project: SavedProject) {
        if (building) return
        val prepared = Core.prepareUpdate(project).getOrElse { err ->
            projectsError = str(
                R.string.vm_update_prepare_failed,
                err.message ?: str(R.string.unknown_error),
            )
            return
        }
        val icon = decodeIcon(prepared.iconPath ?: project.iconPath)
        applyRequestToForm(prepared, icon)
        updateTarget = UpdateTarget(project, prepared)
        tab = BuilderTab.BUILD
        screen = Screen.FORM
        error = null
        projectsError = null
        projectsNotice = null
        notice = str(
            R.string.vm_update_loaded,
            prepared.appName,
            prepared.versionName,
            prepared.versionCode.toString(),
        )
        if (prepared.sourceKind == SourceKind.URL && prepared.source.isNotBlank()) {
            // Для сайта источник не меняется — сразу собираем обновление.
            notice = null
            build()
        }
    }

    /** Выйти из режима обновления, не меняя остальные поля формы. */
    fun cancelUpdate() {
        if (updateTarget == null) return
        updateTarget = null
        error = null
        notice = null
    }

    private fun applyRequestToForm(request: BuildRequest, icon: ImageBitmap?) {
        val sourceType = when (request.sourceKind) {
            SourceKind.URL -> SourceType.URL
            SourceKind.HTML -> SourceType.HTML
            SourceKind.ZIP -> SourceType.ZIP
            SourceKind.GOOGLE_AI_STUDIO -> SourceType.GOOGLE_AI_STUDIO
            else -> SourceType.URL
        }
        val source = request.source.trim()
        var url = ""
        var htmlMode = HtmlMode.TEXT
        var htmlText = ""
        var htmlPath: String? = null
        var htmlFileName: String? = null
        var zipPath: String? = null
        var zipFileName: String? = null
        var aiStudioPath: String? = null
        var aiStudioFileName: String? = null

        when (sourceType) {
            SourceType.URL -> url = source
            SourceType.HTML -> {
                if (source.startsWith("<")) {
                    htmlMode = HtmlMode.TEXT
                    htmlText = source
                } else {
                    // Файл из прошлой сборки мог быть удалён из кэша — тогда
                    // поле останется пустым и пользователь выберет новый.
                    htmlMode = HtmlMode.FILE
                    val file = File(source)
                    if (source.isNotEmpty() && file.isFile) {
                        htmlPath = file.absolutePath
                        htmlFileName = file.name
                    }
                }
            }
            SourceType.ZIP -> {
                val file = File(source)
                if (source.isNotEmpty() && file.isFile) {
                    zipPath = file.absolutePath
                    zipFileName = file.name
                }
            }
            SourceType.GOOGLE_AI_STUDIO -> {
                val file = File(source)
                if (source.isNotEmpty() && file.isFile) {
                    aiStudioPath = file.absolutePath
                    aiStudioFileName = file.name
                }
            }
        }

        val iconPath = request.iconPath?.trim()?.takeIf { it.isNotEmpty() && File(it).isFile }
        form = FormState(
            appName = request.appName,
            packageId = request.packageId,
            versionName = request.versionName.ifBlank { "1.0.0" },
            versionCode = request.versionCode.coerceAtLeast(1u).toString(),
            sourceType = sourceType,
            url = url,
            htmlMode = htmlMode,
            htmlText = htmlText,
            htmlPath = htmlPath,
            htmlFileName = htmlFileName,
            zipPath = zipPath,
            zipFileName = zipFileName,
            aiStudioPath = aiStudioPath,
            aiStudioFileName = aiStudioFileName,
            iconPath = iconPath,
            iconName = iconPath?.let { File(it).name },
            platforms = request.platforms.toSet().ifEmpty { form.platforms },
            fullscreen = request.fullscreen,
            allowZoom = request.allowZoom,
            pullToRefresh = request.pullToRefresh,
            allowDevtools = request.allowDevtools,
            camera = request.camera,
            microphone = request.microphone,
            geolocation = request.geolocation,
            notifications = request.notifications,
            pinCode = request.pinCode,
            orientation = request.orientation.ifBlank { "auto" },
            updateUrl = request.updateUrl,
            themeColor = request.themeColor.ifBlank { BRAND_THEME_COLOR },
            backgroundColor = request.backgroundColor.ifBlank { BRAND_BACKGROUND_COLOR },
            windowWidth = request.windowWidth.toInt().takeIf { it > 0 } ?: 1280,
            windowHeight = request.windowHeight.toInt().takeIf { it > 0 } ?: 800,
            windowResizable = request.windowResizable,
        )
        iconPreview = icon
    }

    private fun decodeIcon(path: String?): ImageBitmap? {
        val raw = path?.trim().orEmpty()
        if (raw.isEmpty()) return null
        return runCatching {
            val file = File(raw)
            if (!file.isFile) return null
            BitmapFactory.decodeFile(raw)?.asImageBitmap()
        }.getOrNull()
    }

    /** Импорт бандла `.webify-proj` из выбранного файла. */
    fun importProjectBundle(uri: Uri) {
        projectsError = null
        projectsNotice = null
        viewModelScope.launch {
            val result = withContext(Dispatchers.IO) {
                try {
                    val (file, _) = copyToCache(uri, "project")
                    Core.importProject(outputDir, file.absolutePath)
                } catch (e: Exception) {
                    Result.failure(e)
                }
            }
            result
                .onSuccess { imported ->
                    projectsError = null
                    val keyNote = if (imported.hasSigningKey) {
                        str(R.string.vm_import_key_restored)
                    } else {
                        str(R.string.vm_import_key_missing)
                    }
                    projectsNotice = str(R.string.vm_imported, imported.request.appName, keyNote)
                    refreshProjects(silent = true)
                }
                .onFailure { err ->
                    projectsError = str(
                        R.string.vm_import_failed,
                        err.message ?: str(R.string.unknown_error),
                    )
                }
        }
    }

    /** Экспорт проекта (настройки, иконка и ключи) в `.webify-proj` по URI. */
    fun exportProject(project: SavedProject, uri: Uri) {
        val packageId = project.request.packageId
        projectsError = null
        projectsNotice = null
        viewModelScope.launch {
            val result = withContext(Dispatchers.IO) {
                try {
                    val app = getApplication<Application>()
                    val dir = File(app.cacheDir, "exports").apply { mkdirs() }
                    val safe = packageId
                        .filter { it.isLetterOrDigit() || it == '.' || it == '-' || it == '_' }
                        .ifEmpty { "project" }
                    val temp = File(dir, "$safe.webify-proj")
                    if (temp.exists()) temp.delete()
                    val exported = File(
                        Core.exportProject(outputDir, packageId, temp.absolutePath).getOrThrow()
                    )
                    val out = app.contentResolver.openOutputStream(uri)
                        ?: throw IOException(str(R.string.vm_open_output_failed))
                    out.use { sink ->
                        exported.inputStream().use { input -> input.copyTo(sink) }
                    }
                    runCatching { exported.delete() }
                    Result.success(Unit)
                } catch (e: Exception) {
                    Result.failure(e)
                }
            }
            result
                .onSuccess {
                    projectsError = null
                    projectsNotice = str(R.string.vm_exported, packageId)
                }
                .onFailure { err ->
                    projectsError = str(
                        R.string.vm_export_failed,
                        err.message ?: str(R.string.unknown_error),
                    )
                }
        }
    }

    /** Удаляет проект из списка; ключи подписи в `.webify/keys` остаются. */
    fun deleteProject(project: SavedProject) {
        val packageId = project.request.packageId
        viewModelScope.launch {
            val result = withContext(Dispatchers.IO) {
                Core.deleteProject(outputDir, packageId, deleteKeys = false)
            }
            result
                .onSuccess {
                    if (updateTarget?.request?.packageId == packageId) updateTarget = null
                    projectsError = null
                    projectsNotice = str(R.string.vm_deleted, project.request.appName)
                    refreshProjects(silent = true)
                }
                .onFailure { err ->
                    projectsError = str(
                        R.string.vm_delete_failed,
                        err.message ?: str(R.string.unknown_error),
                    )
                }
        }
    }

    // ---------------------------------------------------------------------
    // Импорт выбранных файлов
    // ---------------------------------------------------------------------

    fun importHtmlFile(uri: Uri) = importFile(uri, prefix = "html", kind = "HTML") { file, displayName ->
        update { it.copy(htmlMode = HtmlMode.FILE, htmlPath = file.absolutePath, htmlFileName = displayName) }
    }

    fun importZip(uri: Uri) = importFile(uri, prefix = "zip", kind = "ZIP") { file, displayName ->
        update { it.copy(zipPath = file.absolutePath, zipFileName = displayName) }
    }

    fun importAiStudio(uri: Uri) =
        importFile(uri, prefix = "aistudio", kind = str(R.string.kind_ai_studio_zip)) { file, displayName ->
            update { it.copy(aiStudioPath = file.absolutePath, aiStudioFileName = displayName) }
        }

    fun importIcon(uri: Uri) = importFile(uri, prefix = "icon", kind = str(R.string.kind_icon)) { file, displayName ->
        val bitmap = runCatching { BitmapFactory.decodeFile(file.absolutePath) }.getOrNull()
        iconPreview = bitmap?.asImageBitmap()
        update { it.copy(iconPath = file.absolutePath, iconName = displayName) }
    }

    private fun importFile(
        uri: Uri,
        prefix: String,
        kind: String,
        onDone: (File, String) -> Unit,
    ) {
        viewModelScope.launch {
            val copied = withContext(Dispatchers.IO) {
                runCatching { copyToCache(uri, prefix) }.getOrNull()
            }
            if (copied == null) {
                error = str(R.string.vm_import_file_failed, kind)
                return@launch
            }
            val (file, displayName) = copied
            onDone(file, displayName)
            notice = null
            error = null
        }
    }

    /**
     * Копирует содержимое content:// во внутренний кэш: ядро работает с
     * обычными путями файловой системы и не зависит от временных прав на URI.
     */
    private fun copyToCache(uri: Uri, prefix: String): Pair<File, String> {
        val context: Context = getApplication<Application>()
        val resolver = context.contentResolver
        var displayName = str(R.string.cache_default_filename, prefix)

        runCatching {
            resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
                if (cursor.moveToFirst()) {
                    val index = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                    if (index >= 0) {
                        cursor.getString(index)?.takeIf { it.isNotBlank() }?.let { displayName = it }
                    }
                }
            }
        }

        val dir = File(context.cacheDir, "imports").apply { mkdirs() }
        // Старые импорты старше суток удаляем, чтобы кэш не разрастался.
        runCatching {
            val now = System.currentTimeMillis()
            dir.listFiles()?.forEach { file ->
                if (file.isFile && now - file.lastModified() > 24L * 60L * 60L * 1000L) file.delete()
            }
        }

        val extension = displayName
            .substringAfterLast('.', "")
            .lowercase()
            .filter { it.isLetterOrDigit() }
            .take(8)
        val token = UUID.randomUUID().toString().take(8)
        val safePrefix = prefix.filter { it.isLetterOrDigit() }.ifEmpty { "file" }
        val target = File(dir, "$safePrefix-$token${if (extension.isEmpty()) "" else ".$extension"}")

        val input = resolver.openInputStream(uri) ?: throw IOException(str(R.string.vm_empty_stream))
        input.use { source ->
            target.outputStream().use { sink -> source.copyTo(sink) }
        }
        if (target.length() == 0L) {
            target.delete()
            throw IOException(str(R.string.vm_empty_file))
        }
        return target to displayName
    }

    // ---------------------------------------------------------------------
    // Сборка
    // ---------------------------------------------------------------------

    fun build() {
        if (building) return
        val f = form
        val name = f.appName.trim()
        if (name.isEmpty()) {
            error = str(R.string.err_app_name)
            return
        }
        if (f.platforms.isEmpty()) {
            error = str(R.string.err_platforms)
            return
        }
        val versionCode = f.versionCode.trim().toUIntOrNull()
        if (versionCode == null || versionCode == 0u || versionCode > 2_100_000_000u) {
            error = str(R.string.err_version_code)
            return
        }
        val pin = f.pinCode.trim()
        if (pin.isNotEmpty() && !Regex("\\d{4,10}").matches(pin)) {
            error = str(R.string.err_pin)
            return
        }
        val updateUrl = f.updateUrl.trim()
        if (updateUrl.isNotEmpty() && updateUrl.contains(':') &&
            !updateUrl.startsWith("http://", ignoreCase = true) &&
            !updateUrl.startsWith("https://", ignoreCase = true)
        ) {
            error = str(R.string.err_update_url)
            return
        }

        val kind: SourceKind
        val source: String
        when (f.sourceType) {
            SourceType.URL -> {
                if (f.url.trim().isEmpty()) {
                    error = str(R.string.err_url_required)
                    return
                }
                kind = SourceKind.URL
                source = f.url.trim()
            }

            SourceType.HTML -> {
                kind = SourceKind.HTML
                if (f.htmlMode == HtmlMode.TEXT) {
                    if (f.htmlText.trim().isEmpty()) {
                        error = str(R.string.err_html_required)
                        return
                    }
                    source = f.htmlText.trim()
                } else {
                    val path = f.htmlPath
                    if (path == null) {
                        error = str(R.string.err_html_file)
                        return
                    }
                    source = path
                }
            }

            SourceType.ZIP -> {
                val path = f.zipPath
                if (path == null) {
                    error = str(R.string.err_zip_file)
                    return
                }
                kind = SourceKind.ZIP
                source = path
            }

            SourceType.GOOGLE_AI_STUDIO -> {
                val path = f.aiStudioPath
                if (path == null) {
                    error = str(R.string.err_ai_studio_file)
                    return
                }
                kind = SourceKind.GOOGLE_AI_STUDIO
                source = path
            }
        }

        // В режиме обновления Package ID зафиксирован: иначе APK не встанет
        // поверх старой версии и ключ подписи не совпадёт.
        val target = updateTarget
        val packageId = target?.request?.packageId?.trim()?.takeIf { it.isNotEmpty() }
            ?: f.packageId.trim()

        val base = Core.newRequest(name)
        val request = base.copy(
            appName = name,
            packageId = packageId.ifEmpty { base.packageId },
            sourceKind = kind,
            source = source,
            iconPath = f.iconPath,
            platforms = listOf(Platform.ANDROID, Platform.WINDOWS, Platform.LINUX, Platform.MAC_OS)
                .filter { it in f.platforms },
            themeColor = f.themeColor.ifBlank { BRAND_THEME_COLOR },
            backgroundColor = f.backgroundColor.ifBlank { BRAND_BACKGROUND_COLOR },
            versionName = f.versionName.trim().ifEmpty { "1.0.0" },
            versionCode = versionCode,
            fullscreen = f.fullscreen,
            allowZoom = f.allowZoom,
            pullToRefresh = f.pullToRefresh,
            allowDevtools = f.allowDevtools,
            pinCode = pin,
            orientation = f.orientation,
            updateUrl = updateUrl,
            camera = f.camera,
            microphone = f.microphone,
            geolocation = f.geolocation,
            notifications = f.notifications,
            windowWidth = f.windowWidth.coerceAtLeast(1).toUInt(),
            windowHeight = f.windowHeight.coerceAtLeast(1).toUInt(),
            windowResizable = f.windowResizable,
            cacheDir = webifyCacheDir,
        )

        building = true
        error = null
        notice = null
        projectsError = null
        projectsNotice = null
        installApkPath = null
        stage = str(R.string.stage_checking)

        viewModelScope.launch {
            val ticker = launch {
                val stages = listOf(
                    str(R.string.stage_checking),
                    str(R.string.stage_building),
                    str(R.string.stage_signing),
                )
                for (label in stages) {
                    stage = label
                    delay(1100)
                }
            }

            val outcome = withContext(Dispatchers.IO) {
                val nodeError = if (kind == SourceKind.GOOGLE_AI_STUDIO) {
                    ensureNodeRuntime()
                } else {
                    null
                }
                if (nodeError != null) {
                    BuildOutcome.Failure(nodeError)
                } else {
                    Core.build(request, outputDir)
                }
            }
            ticker.cancel()
            when (outcome) {
                is BuildOutcome.Success -> {
                    report = outcome.report
                    building = false
                    stage = ""
                    notice = null
                    error = null
                    copiedTo = null

                    val tree = saveTreeUri
                    if (tree != null) {
                        val copied = withContext(Dispatchers.IO) {
                            runCatching {
                                copyReportToTree(
                                    context = getApplication(),
                                    treeUri = Uri.parse(tree),
                                    artifacts = outcome.report.artifacts,
                                )
                            }
                        }
                        if (copied.isSuccess) {
                            copiedTo = copied.getOrDefault("Webify")
                        } else {
                            error = str(
                                R.string.vm_copy_to_chosen_failed,
                                copied.exceptionOrNull()?.message ?: str(R.string.vm_no_access),
                            )
                        }
                    }

                    // После сборки обновления показываем кнопку мгновенной
                    // установки APK поверх старой версии.
                    if (target != null) {
                        installApkPath = outcome.report.artifacts
                            .firstOrNull { it.platform == Platform.ANDROID }
                            ?.path
                        if (installApkPath != null) {
                            notice = str(R.string.vm_update_built, name)
                        }
                        updateTarget = null
                    }
                    refreshProjects(silent = true)
                    screen = Screen.RESULT
                }

                is BuildOutcome.Failure -> {
                    building = false
                    stage = ""
                    error = outcome.message
                }
            }
        }
    }

    private companion object {
        const val PREFS_NAME = "webify_prefs"
        const val KEY_SETUP_DONE = "location_setup_done"
        const val KEY_TREE_URI = "location_tree_uri"
        const val KEY_TREE_LABEL = "location_tree_label"
        const val NODE_RUNTIME_VERSION = "npm-10.8.2-esbuild-0.25.10-driver-1"
        val SUPPORTED_NODE_ABIS = setOf("arm64-v8a", "armeabi-v7a", "x86_64")
    }
}

// -------------------------------------------------------------------------
// Копирование готовых артефактов в выбранную пользователем SAF-папку
// -------------------------------------------------------------------------

private fun copyReportToTree(
    context: Context,
    treeUri: Uri,
    artifacts: List<BuildArtifact>,
): String {
    val resolver = context.contentResolver
    val root = DocumentFile.fromTreeUri(context, treeUri)
        ?: throw IOException(context.getString(R.string.folder_unavailable))
    if (!root.exists()) throw IOException(context.getString(R.string.folder_missing))
    if (!root.canWrite()) throw IOException(context.getString(R.string.folder_no_write))
    val folder = root.findFile("Webify")?.takeIf { it.isDirectory }
        ?: root.createDirectory("Webify")
        ?: throw IOException(context.getString(R.string.folder_create_failed, "Webify"))
    for (artifact in artifacts) {
        val source = File(artifact.path)
        if (!source.exists()) continue
        if (source.isDirectory) {
            copyDirectoryToDocument(context, resolver, folder, source)
        } else {
            copyFileToDocument(context, resolver, folder, source)
        }
    }
    val rootName = root.name?.takeIf { it.isNotBlank() } ?: context.getString(R.string.folder_fallback)
    return "$rootName/Webify"
}

private fun copyDirectoryToDocument(
    context: Context,
    resolver: ContentResolver,
    parent: DocumentFile,
    source: File,
) {
    val target = parent.findFile(source.name)?.takeIf { it.isDirectory }
        ?: parent.createDirectory(source.name)
        ?: throw IOException(context.getString(R.string.folder_create_failed, source.name))
    source.listFiles()?.forEach { child ->
        if (child.isDirectory) {
            copyDirectoryToDocument(context, resolver, target, child)
        } else {
            copyFileToDocument(context, resolver, target, child)
        }
    }
}

private fun copyFileToDocument(
    context: Context,
    resolver: ContentResolver,
    parent: DocumentFile,
    source: File,
) {
    parent.findFile(source.name)?.takeIf { it.isFile }?.delete()
    val target = parent.createFile(mimeTypeForCopy(source.name), source.name)
        ?: throw IOException(context.getString(R.string.file_create_failed, source.name))
    val out = resolver.openOutputStream(target.uri, "wt")
        ?: throw IOException(context.getString(R.string.file_open_write_failed, source.name))
    out.use { sink ->
        source.inputStream().use { input -> input.copyTo(sink) }
    }
}

private fun mimeTypeForCopy(name: String): String =
    when (name.substringAfterLast('.', "").lowercase()) {
        "apk" -> "application/vnd.android.package-archive"
        "zip" -> "application/zip"
        "exe" -> "application/vnd.microsoft.portable-executable"
        "png" -> "image/png"
        else -> "application/octet-stream"
    }
