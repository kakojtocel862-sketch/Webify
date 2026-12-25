package org.webify.builder

import android.app.Application
import android.content.ContentResolver
import android.content.Context
import android.content.Intent
import android.content.SharedPreferences
import android.graphics.BitmapFactory
import android.net.Uri
import android.provider.OpenableColumns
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
import uniffi.webify_core.Platform
import uniffi.webify_core.SourceKind
import uniffi.webify_core.TemplateStatus
import java.io.File
import java.io.IOException
import java.util.UUID

enum class SourceType(val label: String) {
    URL("URL"),
    HTML("HTML"),
    ZIP("ZIP"),
}

enum class HtmlMode(val label: String) {
    TEXT("Разметка"),
    FILE("Файл"),
}

enum class Screen {
    FORM,
    RESULT,
}

/** Состояние формы сборщика. */
data class FormState(
    val appName: String = "Моё приложение",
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
)

class WebifyViewModel(application: Application) : AndroidViewModel(application) {

    var form by mutableStateOf(FormState())
        private set

    var screen by mutableStateOf(Screen.FORM)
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

    /** Папка результатов внутри внешнего хранилища приложения — доступна без разрешений. */
    val outputDir: String = File(
        application.getExternalFilesDir(null) ?: application.filesDir,
        "Webify",
    ).absolutePath

    val coreVersion: String = Core.version
    val templates: TemplateStatus? = Core.templates

    private val prefs: SharedPreferences =
        application.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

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
            "«${saveTreeLabel ?: "Выбранная папка"}/Webify»"
        } else {
            "служебная папка приложения (Android/data/…/files/Webify)"
        }

    /** Запоминает выбранную в SAF папку и продлевает доступ к ней. */
    fun onLocationTreePicked(uri: Uri?) {
        if (uri == null) return
        val app = getApplication<Application>()
        val flags = Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
        runCatching { app.contentResolver.takePersistableUriPermission(uri, flags) }
        val label = DocumentFile.fromTreeUri(app, uri)?.name
            ?: uri.lastPathSegment?.substringAfterLast('/')
            ?: "Выбранная папка"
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
        notify("Готовые файлы будут оставаться в служебной папке приложения")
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

    fun removeIcon() {
        iconPreview = null
        update { it.copy(iconPath = null, iconName = null) }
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

    fun importIcon(uri: Uri) = importFile(uri, prefix = "icon", kind = "иконку") { file, displayName ->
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
                error = "Не удалось прочитать выбранный файл ($kind). Попробуйте другой файл или другое приложение-проводник."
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
        var displayName = "$prefix-файл"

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

        val input = resolver.openInputStream(uri) ?: throw IOException("Пустой поток ввода")
        input.use { source ->
            target.outputStream().use { sink -> source.copyTo(sink) }
        }
        if (target.length() == 0L) {
            target.delete()
            throw IOException("Файл пустой")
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
            error = "Укажите название приложения"
            return
        }
        if (f.platforms.isEmpty()) {
            error = "Выберите хотя бы одну платформу"
            return
        }
        val versionCode = f.versionCode.trim().toUIntOrNull()
        if (versionCode == null || versionCode == 0u || versionCode > 2_100_000_000u) {
            error = "Код версии — целое число от 1 до 2100000000"
            return
        }
        val pin = f.pinCode.trim()
        if (pin.isNotEmpty() && !Regex("\\d{4,10}").matches(pin)) {
            error = "PIN-код — от 4 до 10 цифр или оставьте поле пустым"
            return
        }
        val updateUrl = f.updateUrl.trim()
        if (updateUrl.isNotEmpty() && updateUrl.contains(':') &&
            !updateUrl.startsWith("http://", ignoreCase = true) &&
            !updateUrl.startsWith("https://", ignoreCase = true)
        ) {
            error = "Ссылка на манифест обновлений должна начинаться с http:// или https://"
            return
        }

        val kind: SourceKind
        val source: String
        when (f.sourceType) {
            SourceType.URL -> {
                if (f.url.trim().isEmpty()) {
                    error = "Укажите ссылку на сайт, например https://example.com"
                    return
                }
                kind = SourceKind.URL
                source = f.url.trim()
            }

            SourceType.HTML -> {
                kind = SourceKind.HTML
                if (f.htmlMode == HtmlMode.TEXT) {
                    if (f.htmlText.trim().isEmpty()) {
                        error = "Вставьте HTML-разметку или выберите файл"
                        return
                    }
                    source = f.htmlText.trim()
                } else {
                    val path = f.htmlPath
                    if (path == null) {
                        error = "Выберите HTML-файл"
                        return
                    }
                    source = path
                }
            }

            SourceType.ZIP -> {
                val path = f.zipPath
                if (path == null) {
                    error = "Выберите ZIP-архив"
                    return
                }
                kind = SourceKind.ZIP
                source = path
            }
        }

        val base = Core.newRequest(name)
        val request = base.copy(
            appName = name,
            packageId = f.packageId.trim().ifEmpty { base.packageId },
            sourceKind = kind,
            source = source,
            iconPath = f.iconPath,
            platforms = listOf(Platform.ANDROID, Platform.WINDOWS, Platform.LINUX, Platform.MAC_OS)
                .filter { it in f.platforms },
            themeColor = BRAND_THEME_COLOR,
            backgroundColor = BRAND_BACKGROUND_COLOR,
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
            windowWidth = 1280u,
            windowHeight = 800u,
            windowResizable = true,
        )

        building = true
        error = null
        notice = null
        stage = "Проверяем исходники…"

        viewModelScope.launch {
            val ticker = launch {
                val stages = listOf(
                    "Проверяем исходники…",
                    "Собираем выбранные платформы…",
                    "Упаковываем и подписываем…",
                )
                for (label in stages) {
                    stage = label
                    delay(1100)
                }
            }

            val outcome = withContext(Dispatchers.IO) { Core.build(request, outputDir) }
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
                            error = "Приложения собраны, но скопировать их в выбранную папку не удалось: " +
                                (copied.exceptionOrNull()?.message ?: "нет доступа") +
                                ". Файлы остались в служебной папке приложения."
                        }
                    }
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
        ?: throw IOException("Выбранная папка недоступна")
    if (!root.exists()) throw IOException("Выбранная папка больше не существует")
    if (!root.canWrite()) throw IOException("Нет прав на запись в выбранную папку")
    val folder = root.findFile("Webify")?.takeIf { it.isDirectory }
        ?: root.createDirectory("Webify")
        ?: throw IOException("Не удалось создать папку Webify")
    for (artifact in artifacts) {
        val source = File(artifact.path)
        if (!source.exists()) continue
        if (source.isDirectory) {
            copyDirectoryToDocument(resolver, folder, source)
        } else {
            copyFileToDocument(resolver, folder, source)
        }
    }
    val rootName = root.name?.takeIf { it.isNotBlank() } ?: "папка"
    return "$rootName/Webify"
}

private fun copyDirectoryToDocument(
    resolver: ContentResolver,
    parent: DocumentFile,
    source: File,
) {
    val target = parent.findFile(source.name)?.takeIf { it.isDirectory }
        ?: parent.createDirectory(source.name)
        ?: throw IOException("Не удалось создать папку «${source.name}»")
    source.listFiles()?.forEach { child ->
        if (child.isDirectory) {
            copyDirectoryToDocument(resolver, target, child)
        } else {
            copyFileToDocument(resolver, target, child)
        }
    }
}

private fun copyFileToDocument(
    resolver: ContentResolver,
    parent: DocumentFile,
    source: File,
) {
    parent.findFile(source.name)?.takeIf { it.isFile }?.delete()
    val target = parent.createFile(mimeTypeForCopy(source.name), source.name)
        ?: throw IOException("Не удалось создать файл «${source.name}»")
    val out = resolver.openOutputStream(target.uri, "wt")
        ?: throw IOException("Не удалось открыть файл «${source.name}» для записи")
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
