package org.webify.builder

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Info
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Share
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.scale
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.FileProvider
import uniffi.webify_core.BuildArtifact
import uniffi.webify_core.Platform
import uniffi.webify_core.SavedProject
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import kotlin.math.cos
import kotlin.math.sin

// =========================================================================
// Точка входа
// =========================================================================

@Composable
fun WebifyApp(vm: WebifyViewModel) {
    val colors = WTheme.colors
    Surface(modifier = Modifier.fillMaxSize(), color = colors.surface) {
        if (vm.showLocationSetup) {
            LocationSetupScreen(vm)
        } else {
            when (vm.screen) {
                Screen.FORM -> BuilderScreen(vm)
                Screen.RESULT -> ResultScreen(vm)
            }
        }
    }
}

/**
 * Первый запуск: выбор папки, куда копировать готовые APK/EXE/ELF/.app.
 * Служебная Android/data/… доступна приложению, но из проводника туда
 * трудно добраться, поэтому предлагаем SAF-папку (например, Download).
 */
@Composable
private fun LocationSetupScreen(vm: WebifyViewModel) {
    val colors = WTheme.colors
    val folderPicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
        if (uri != null) vm.onLocationTreePicked(uri)
    }
    val pickFolder: () -> Unit = {
        runCatching { folderPicker.launch(null) }
            .onFailure { vm.reportError("На устройстве не нашлось приложения для выбора папки") }
    }
    val chosenLabel = vm.saveTreeLabel

    Box(modifier = Modifier.fillMaxSize().background(colors.surface)) {
        LazyColumn(
            modifier = Modifier.fillMaxSize().systemBarsPadding(),
            contentPadding = PaddingValues(start = 20.dp, end = 20.dp, top = 16.dp, bottom = 40.dp),
        ) {
            item(key = "header") { BrandHeader(version = vm.coreVersion) }
            item(key = "hero") {
                Spacer(Modifier.height(24.dp))
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(36.dp))
                        .background(colors.primaryContainer)
                        .padding(24.dp),
                ) {
                    Text(
                        "ПЕРВЫЙ ЗАПУСК",
                        style = MaterialTheme.typography.labelSmall,
                        color = colors.onPrimaryContainer.copy(alpha = 0.78f),
                    )
                    Spacer(Modifier.height(6.dp))
                    Text(
                        "Куда сохранять приложения?",
                        style = MaterialTheme.typography.headlineMedium,
                        color = colors.onPrimaryContainer,
                        modifier = Modifier.semantics { heading() },
                    )
                    Spacer(Modifier.height(10.dp))
                    Text(
                        "Готовые APK, EXE, ELF и .app по умолчанию лежат в служебной папке " +
                            "Android/data/org.webify.builder/files/Webify — из проводника туда трудно попасть. " +
                            "Выберите обычную папку (например, Download), и Webify после каждой сборки будет " +
                            "копировать туда готовые файлы.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = colors.onPrimaryContainer.copy(alpha = 0.9f),
                    )
                    Spacer(Modifier.height(8.dp))
                    Text(
                        "Ключи подписи хранятся внутри приложения, поэтому новые версии собранных " +
                            "приложений ставятся поверх старых.",
                        style = MaterialTheme.typography.bodySmall,
                        color = colors.onPrimaryContainer.copy(alpha = 0.78f),
                    )
                }
            }
            item(key = "pick") {
                Spacer(Modifier.height(20.dp))
                TonalCard {
                    Text(
                        "ПАПКА ДЛЯ ГОТОВЫХ ФАЙЛОВ",
                        style = MaterialTheme.typography.labelSmall,
                        color = colors.onSurfaceVariant,
                    )
                    Spacer(Modifier.height(4.dp))
                    Text(
                        text = if (chosenLabel != null) {
                            "«$chosenLabel/Webify» — файлы будут копироваться сюда"
                        } else {
                            "Пока не выбрана — файлы останутся в служебной папке приложения"
                        },
                        style = MaterialTheme.typography.titleSmall,
                        color = colors.onSurface,
                    )
                    Spacer(Modifier.height(14.dp))
                    WPrimaryButton(
                        text = if (chosenLabel != null) "Выбрать другую папку" else "Выбрать папку",
                        onClick = pickFolder,
                        leading = {
                            Icon(
                                imageVector = Icons.Filled.Add,
                                contentDescription = null,
                                modifier = Modifier.size(20.dp),
                            )
                        },
                    )
                }
            }
            vm.error?.let { message ->
                item(key = "error") {
                    Spacer(Modifier.height(12.dp))
                    NoticeCard(
                        text = message,
                        container = colors.errorContainer,
                        content = colors.onErrorContainer,
                        icon = {
                            Icon(
                                imageVector = Icons.Filled.Warning,
                                contentDescription = null,
                                tint = colors.onErrorContainer,
                                modifier = Modifier.size(20.dp),
                            )
                        },
                    )
                }
            }
            item(key = "actions") {
                Spacer(Modifier.height(16.dp))
                if (chosenLabel != null) {
                    WPrimaryButton(
                        text = "Продолжить",
                        onClick = vm::finishLocationSetup,
                        leading = { Icon(Icons.Filled.Check, contentDescription = null, modifier = Modifier.size(20.dp)) },
                    )
                    Spacer(Modifier.height(10.dp))
                    WPillButton(
                        text = "Оставить служебную папку",
                        onClick = {
                            vm.keepDefaultLocation()
                            vm.finishLocationSetup()
                        },
                        modifier = Modifier.fillMaxWidth(),
                    )
                } else {
                    WPrimaryButton(
                        text = "Продолжить со служебной папкой",
                        onClick = vm::finishLocationSetup,
                        leading = { SparkGlyph(modifier = Modifier.size(20.dp), color = LocalContentColor.current) },
                    )
                }
            }
            item(key = "note") {
                Spacer(Modifier.height(14.dp))
                Text(
                    "Папку можно поменять в любой момент на экране сборки.",
                    style = MaterialTheme.typography.bodySmall,
                    color = colors.onSurfaceVariant,
                    modifier = Modifier.padding(horizontal = 6.dp),
                )
            }
        }
    }
}

// =========================================================================
// Экран сборки (форма)
// =========================================================================

@Composable
private fun BuilderScreen(vm: WebifyViewModel) {
    val colors = WTheme.colors

    val htmlPicker = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { uri ->
        if (uri != null) vm.importHtmlFile(uri)
    }
    val zipPicker = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { uri ->
        if (uri != null) vm.importZip(uri)
    }
    val iconPicker = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { uri ->
        if (uri != null) vm.importIcon(uri)
    }
    val pickHtml: () -> Unit = {
        runCatching { htmlPicker.launch("*/*") }
            .onFailure { vm.reportError("На устройстве не нашлось приложения для выбора файлов") }
    }
    val pickZip: () -> Unit = {
        runCatching { zipPicker.launch("*/*") }
            .onFailure { vm.reportError("На устройстве не нашлось приложения для выбора файлов") }
    }
    val pickIcon: () -> Unit = {
        runCatching { iconPicker.launch("image/*") }
            .onFailure { vm.reportError("На устройстве не нашлось приложения для выбора изображений") }
    }

    var exportTarget by remember { mutableStateOf<SavedProject?>(null) }
    var pendingDelete by remember { mutableStateOf<SavedProject?>(null) }

    val importBundle = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { uri ->
        if (uri != null) vm.importProjectBundle(uri)
    }
    val exportBundle = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/zip")) { uri ->
        val target = exportTarget
        exportTarget = null
        if (uri != null && target != null) vm.exportProject(target, uri)
    }
    val pickImport: () -> Unit = {
        runCatching { importBundle.launch("*/*") }
            .onFailure { vm.reportProjectsError("На устройстве не нашлось приложения для выбора файлов") }
    }
    val pickExport: (SavedProject) -> Unit = { project ->
        exportTarget = project
        val suggested = project.request.packageId
            .filter { it.isLetterOrDigit() || it == '.' || it == '-' || it == '_' }
            .ifEmpty { "project" } + ".webify-proj"
        runCatching { exportBundle.launch(suggested) }
            .onFailure {
                exportTarget = null
                vm.reportProjectsError("На устройстве не нашлось приложения для сохранения файла")
            }
    }

    Box(modifier = Modifier.fillMaxSize().background(colors.surface)) {
        val listState = rememberLazyListState()
        LaunchedEffect(vm.tab) {
            listState.scrollToItem(0)
        }
        LazyColumn(
            state = listState,
            modifier = Modifier.fillMaxSize().systemBarsPadding().imePadding(),
            contentPadding = PaddingValues(start = 20.dp, end = 20.dp, top = 16.dp, bottom = 40.dp),
        ) {
            item(key = "header") { BrandHeader(version = vm.coreVersion) }
            item(key = "tabs") {
                Spacer(Modifier.height(18.dp))
                PillSegmented(
                    options = listOf(
                        BuilderTab.BUILD to BuilderTab.BUILD.label,
                        BuilderTab.PROJECTS to BuilderTab.PROJECTS.label,
                    ),
                    selected = vm.tab,
                    onSelect = vm::selectTab,
                    modifier = Modifier.fillMaxWidth(),
                    contentDescription = "Раздел Webify",
                )
            }

            if (vm.tab == BuilderTab.BUILD) {
                vm.updateTarget?.let { target ->
                    item(key = "update-banner") {
                        Spacer(Modifier.height(16.dp))
                        UpdateBanner(target = target, onCancel = vm::cancelUpdate)
                    }
                }
                item(key = "hero") {
                    Spacer(Modifier.height(20.dp))
                    HeroPreview(form = vm.form, icon = vm.iconPreview)
                }
                item(key = "source") {
                    Spacer(Modifier.height(28.dp))
                    SourceSection(vm, pickHtml = pickHtml, pickZip = pickZip)
                }
                item(key = "app") {
                    Spacer(Modifier.height(28.dp))
                    AppInfoSection(vm, pickIcon = pickIcon)
                }
                item(key = "platforms") {
                    Spacer(Modifier.height(28.dp))
                    PlatformsSection(vm)
                }
                item(key = "behavior") {
                    Spacer(Modifier.height(28.dp))
                    BehaviorSection(vm)
                }
                item(key = "access") {
                    Spacer(Modifier.height(28.dp))
                    AccessSection(vm)
                }
                item(key = "updates") {
                    Spacer(Modifier.height(28.dp))
                    UpdatesSection(vm)
                }
                item(key = "build") {
                    Spacer(Modifier.height(28.dp))
                    BuildSection(vm)
                }
            } else {
                item(key = "projects-hero") {
                    Spacer(Modifier.height(18.dp))
                    ProjectsHero(
                        vm = vm,
                        onImport = pickImport,
                        onRefresh = { vm.refreshProjects() },
                    )
                }
                vm.projectsError?.let { message ->
                    item(key = "projects-error") {
                        Spacer(Modifier.height(12.dp))
                        NoticeCard(
                            text = message,
                            container = colors.errorContainer,
                            content = colors.onErrorContainer,
                            icon = {
                                Icon(
                                    imageVector = Icons.Filled.Warning,
                                    contentDescription = null,
                                    tint = colors.onErrorContainer,
                                    modifier = Modifier.size(20.dp),
                                )
                            },
                        )
                    }
                }
                vm.projectsNotice?.let { message ->
                    item(key = "projects-notice") {
                        Spacer(Modifier.height(12.dp))
                        NoticeCard(
                            text = message,
                            container = colors.surfaceContainerHigh,
                            content = colors.onSurface,
                            icon = {
                                Icon(
                                    imageVector = Icons.Filled.Info,
                                    contentDescription = null,
                                    tint = colors.primary,
                                    modifier = Modifier.size(20.dp),
                                )
                            },
                        )
                    }
                }
                if (vm.projectsLoading && vm.projects.isEmpty()) {
                    item(key = "projects-loading") {
                        Spacer(Modifier.height(16.dp))
                        TonalCard {
                            Text(
                                "Читаем сохранённые проекты…",
                                style = MaterialTheme.typography.bodyMedium,
                                color = colors.onSurfaceVariant,
                            )
                        }
                    }
                } else if (vm.projects.isEmpty()) {
                    item(key = "projects-empty") {
                        Spacer(Modifier.height(16.dp))
                        TonalCard {
                            Text(
                                "ПОКА ПУСТО",
                                style = MaterialTheme.typography.labelSmall,
                                color = colors.onSurfaceVariant,
                            )
                            Spacer(Modifier.height(6.dp))
                            Text(
                                "Соберите приложение на вкладке «Сборка» — оно появится здесь автоматически. " +
                                    "Или импортируйте бандл .webify-proj с другого устройства.",
                                style = MaterialTheme.typography.bodyMedium,
                                color = colors.onSurface,
                            )
                        }
                    }
                } else {
                    item(key = "projects-label") {
                        Spacer(Modifier.height(22.dp))
                        SectionLabel("Сохранённые приложения")
                    }
                    items(
                        items = vm.projects,
                        key = { it.saved.request.packageId },
                    ) { item ->
                        ProjectCard(
                            item = item,
                            highlighted = vm.updateTarget?.request?.packageId == item.saved.request.packageId,
                            busy = vm.building,
                            onUpdate = { vm.startUpdate(item.saved) },
                            onExport = { pickExport(item.saved) },
                            onDelete = { pendingDelete = item.saved },
                        )
                        Spacer(Modifier.height(10.dp))
                    }
                }
                item(key = "projects-note") {
                    Spacer(Modifier.height(12.dp))
                    Text(
                        text = "Проекты хранятся в ${vm.outputDir}/.webify/projects, ключи подписи — в .webify/keys.",
                        style = MaterialTheme.typography.bodySmall,
                        color = colors.onSurfaceVariant,
                        modifier = Modifier.padding(horizontal = 6.dp),
                    )
                }
            }

            item(key = "footer") {
                Spacer(Modifier.height(28.dp))
                FooterNote()
            }
        }

        if (vm.building) {
            BuildingOverlay(stage = vm.stage)
        }
    }

    pendingDelete?.let { project ->
        AlertDialog(
            onDismissRequest = { pendingDelete = null },
            title = {
                Text(
                    "Удалить проект?",
                    style = MaterialTheme.typography.headlineSmall,
                    color = colors.onSurface,
                )
            },
            text = {
                Text(
                    "Проект «${project.request.appName}» исчезнет из списка. Ключ подписи останется " +
                        "в папке результатов — обновления с тем же Package ID продолжат " +
                        "устанавливаться поверх старой версии.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = colors.onSurfaceVariant,
                )
            },
            confirmButton = {
                WPillButton(
                    text = "Удалить",
                    filled = true,
                    onClick = {
                        vm.deleteProject(project)
                        pendingDelete = null
                    },
                )
            },
            dismissButton = {
                WPillButton(text = "Отмена", onClick = { pendingDelete = null })
            },
            containerColor = colors.surfaceContainerHigh,
        )
    }
}

@Composable
private fun BrandHeader(version: String) {
    val colors = WTheme.colors
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        WebifyMark(modifier = Modifier.size(44.dp))
        Spacer(Modifier.width(12.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text("WEBIFY", style = MaterialTheme.typography.labelMedium, color = colors.onSurfaceVariant)
            Text("Сборщик приложений", style = MaterialTheme.typography.titleSmall, color = colors.onSurface)
        }
        Text("ядро $version", style = MaterialTheme.typography.labelSmall, color = colors.onSurfaceVariant)
    }
}

/** Один герой на экран: живой предпросмотр будущего приложения. */
@Composable
private fun HeroPreview(form: FormState, icon: ImageBitmap?) {
    val colors = WTheme.colors
    val packagePreview = sanitizePackagePreview(form.packageId, form.appName)
    val chosen = PLATFORM_ORDER.filter { it in form.platforms }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(32.dp))
            .background(colors.primaryContainer)
            .padding(24.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            AppIconSeat(icon = icon, size = 72.dp, corner = 20.dp)
            Spacer(Modifier.width(16.dp))
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    "БУДУЩЕЕ ПРИЛОЖЕНИЕ",
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.onPrimaryContainer.copy(alpha = 0.78f),
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    text = form.appName.trim().ifEmpty { "Без названия" },
                    style = MaterialTheme.typography.headlineMedium,
                    color = colors.onPrimaryContainer,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.semantics { heading() },
                )
            }
        }
        Spacer(Modifier.height(16.dp))
        Text(
            "PACKAGE ID",
            style = MaterialTheme.typography.labelSmall,
            color = colors.onPrimaryContainer.copy(alpha = 0.7f),
        )
        Spacer(Modifier.height(2.dp))
        Text(
            text = packagePreview,
            style = MaterialTheme.typography.labelMedium,
            color = colors.onPrimaryContainer,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Spacer(Modifier.height(14.dp))
        if (chosen.isEmpty()) {
            Text(
                "Платформы не выбраны",
                style = MaterialTheme.typography.titleSmall,
                color = colors.error,
            )
        } else {
            Text(
                text = chosen.joinToString("  ·  ") { platformDisplay(it) },
                style = MaterialTheme.typography.titleSmall,
                color = colors.onPrimaryContainer,
            )
        }
    }
}

@Composable
private fun BuildingOverlay(stage: String) {
    val colors = WTheme.colors
    val swallow = remember { MutableInteractionSource() }
    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(colors.scrim)
            .clickable(interactionSource = swallow, indication = null, onClick = {}),
        contentAlignment = Alignment.Center,
    ) {
        Column(
            modifier = Modifier
                .padding(24.dp)
                .widthIn(max = 320.dp)
                .clip(RoundedCornerShape(32.dp))
                .background(colors.surfaceContainerHigh)
                .padding(horizontal = 24.dp, vertical = 28.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            BurstSeat(
                modifier = Modifier.size(72.dp),
                burstColor = colors.highlight,
                markColor = colors.onHighlight,
            )
            Spacer(Modifier.height(16.dp))
            Text(
                "Собираем приложение",
                style = MaterialTheme.typography.headlineSmall,
                color = colors.onSurface,
                textAlign = TextAlign.Center,
            )
            Spacer(Modifier.height(6.dp))
            Text(
                text = stage.ifBlank { "Готовим сборку…" },
                style = MaterialTheme.typography.bodyMedium,
                color = colors.onSurfaceVariant,
                textAlign = TextAlign.Center,
                modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            )
            Spacer(Modifier.height(20.dp))
            WavyProgress(modifier = Modifier.fillMaxWidth().height(24.dp))
        }
    }
}

// =========================================================================
// Мои проекты и режим обновления
// =========================================================================

/** Баннер режима обновления: замок, package id, новая версия и выход. */
@Composable
private fun UpdateBanner(target: UpdateTarget, onCancel: () -> Unit) {
    val colors = WTheme.colors
    val prepared = target.request
    val versionName = prepared.versionName.trim().ifEmpty { "1.0.0" }
    val shownVersion = if (versionName.startsWith("v", ignoreCase = true)) {
        versionName
    } else {
        "v$versionName"
    }
    val hasKey = target.project.hasSigningKey

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(28.dp))
            .background(colors.secondaryContainer)
            .padding(18.dp),
    ) {
        Row(verticalAlignment = Alignment.Top) {
            Box(
                modifier = Modifier
                    .size(44.dp)
                    .clip(RoundedCornerShape(16.dp))
                    .background(colors.onSecondaryContainer),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = Icons.Filled.Lock,
                    contentDescription = null,
                    tint = colors.secondaryContainer,
                    modifier = Modifier.size(22.dp),
                )
            }
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                Text(
                    "РЕЖИМ ОБНОВЛЕНИЯ",
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.onSecondaryContainer.copy(alpha = 0.78f),
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    text = "Обновление для ${prepared.packageId} · $shownVersion (build ${prepared.versionCode})",
                    style = MaterialTheme.typography.titleMedium,
                    color = colors.onSecondaryContainer,
                    modifier = Modifier.semantics { heading() },
                )
                Spacer(Modifier.height(6.dp))
                Text(
                    text = if (hasKey) {
                        "Ключ подписи сохранён: APK встанет поверх установленной версии. " +
                            "Package ID зафиксирован."
                    } else {
                        "Ключ подписи для этого Package ID не найден — Android может попросить " +
                            "удалить старую версию перед установкой."
                    },
                    style = MaterialTheme.typography.bodySmall,
                    color = colors.onSecondaryContainer.copy(alpha = 0.86f),
                )
            }
        }
        Spacer(Modifier.height(12.dp))
        WPillButton(
            text = "Выйти из режима обновления",
            onClick = onCancel,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

/** Шапка вкладки «Проекты»: пояснение и действия со списком. */
@Composable
private fun ProjectsHero(vm: WebifyViewModel, onImport: () -> Unit, onRefresh: () -> Unit) {
    val colors = WTheme.colors
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(32.dp))
            .background(colors.primaryContainer)
            .padding(24.dp),
    ) {
        Text(
            "СОХРАНЁННЫЕ ПРИЛОЖЕНИЯ",
            style = MaterialTheme.typography.labelSmall,
            color = colors.onPrimaryContainer.copy(alpha = 0.78f),
        )
        Spacer(Modifier.height(6.dp))
        Text(
            "Мои проекты",
            style = MaterialTheme.typography.headlineMedium,
            color = colors.onPrimaryContainer,
            modifier = Modifier.semantics { heading() },
        )
        Spacer(Modifier.height(10.dp))
        Text(
            "Каждая сборка сохраняется здесь автоматически. «Обновить» загрузит настройки, " +
                "увеличит код версии и патч-версию, а ключ подписи останется прежним — новая " +
                "сборка встанет поверх старой.",
            style = MaterialTheme.typography.bodyMedium,
            color = colors.onPrimaryContainer.copy(alpha = 0.9f),
        )
        Spacer(Modifier.height(16.dp))
        WPillButton(
            text = "Импорт .webify-proj",
            onClick = onImport,
            modifier = Modifier.fillMaxWidth(),
            enabled = !vm.building,
            leading = { Icon(Icons.Filled.Add, contentDescription = null, modifier = Modifier.size(18.dp)) },
        )
        Spacer(Modifier.height(8.dp))
        WPillButton(
            text = if (vm.projectsLoading) "Обновляем…" else "Обновить список",
            onClick = onRefresh,
            modifier = Modifier.fillMaxWidth(),
            enabled = !vm.projectsLoading && !vm.building,
            leading = { Icon(Icons.Filled.Refresh, contentDescription = null, modifier = Modifier.size(18.dp)) },
        )
    }
}

@Composable
private fun ProjectCard(
    item: ProjectItem,
    highlighted: Boolean,
    busy: Boolean,
    onUpdate: () -> Unit,
    onExport: () -> Unit,
    onDelete: () -> Unit,
) {
    val colors = WTheme.colors
    val saved = item.saved
    val request = saved.request
    val versionName = request.versionName.trim().ifEmpty { "1.0.0" }
    val builtAt = formatBuiltAt(saved.lastBuiltAt)

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(28.dp))
            .background(colors.surfaceContainerLow)
            .then(
                if (highlighted) {
                    Modifier.border(2.dp, colors.primary, RoundedCornerShape(28.dp))
                } else {
                    Modifier
                }
            )
            .padding(16.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            AppIconSeat(icon = item.icon, size = 56.dp, corner = 18.dp)
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                Text(
                    text = request.appName.trim().ifEmpty { "Без названия" },
                    style = MaterialTheme.typography.titleMedium,
                    color = colors.onSurface,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
                Spacer(Modifier.height(2.dp))
                Text(
                    text = request.packageId,
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.onSurfaceVariant,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        Spacer(Modifier.height(12.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            ProjectBadge(
                text = "$versionName (build ${request.versionCode})",
                container = colors.secondaryContainer,
                content = colors.onSecondaryContainer,
            )
            if (builtAt != null) {
                Spacer(Modifier.width(8.dp))
                Text(
                    text = builtAt,
                    style = MaterialTheme.typography.bodySmall,
                    color = colors.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
            }
        }
        Spacer(Modifier.height(6.dp))
        ProjectBadge(
            text = if (saved.hasSigningKey) "Ключ подписи сохранён" else "Ключ подписи не найден",
            container = if (saved.hasSigningKey) colors.primaryContainer else colors.errorContainer,
            content = if (saved.hasSigningKey) colors.onPrimaryContainer else colors.onErrorContainer,
            icon = if (saved.hasSigningKey) {
                { Icon(Icons.Filled.Lock, contentDescription = null, modifier = Modifier.size(14.dp)) }
            } else {
                { Icon(Icons.Filled.Warning, contentDescription = null, modifier = Modifier.size(14.dp)) }
            },
        )
        if (highlighted) {
            Spacer(Modifier.height(8.dp))
            Text(
                "Проект загружен в режим обновления",
                style = MaterialTheme.typography.bodySmall,
                color = colors.primary,
            )
        }
        Spacer(Modifier.height(14.dp))
        WPillButton(
            text = "Обновить",
            onClick = onUpdate,
            filled = true,
            enabled = !busy,
            modifier = Modifier.fillMaxWidth(),
            leading = { Icon(Icons.Filled.Refresh, contentDescription = null, modifier = Modifier.size(18.dp)) },
        )
        Spacer(Modifier.height(8.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
            WPillButton(
                text = "Экспорт",
                onClick = onExport,
                enabled = !busy,
                modifier = Modifier.weight(1f),
                leading = { Icon(Icons.Filled.Share, contentDescription = null, modifier = Modifier.size(18.dp)) },
            )
            WPillButton(
                text = "Удалить",
                onClick = onDelete,
                enabled = !busy,
                modifier = Modifier.weight(1f),
                leading = { Icon(Icons.Filled.Delete, contentDescription = null, modifier = Modifier.size(18.dp)) },
            )
        }
    }
}

@Composable
private fun ProjectBadge(
    text: String,
    container: Color,
    content: Color,
    icon: (@Composable () -> Unit)? = null,
) {
    Row(
        modifier = Modifier
            .clip(CircleShape)
            .background(container)
            .padding(horizontal = 10.dp, vertical = 5.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) {
            CompositionLocalProvider(LocalContentColor provides content) { icon() }
            Spacer(Modifier.width(5.dp))
        }
        Text(
            text = text,
            style = MaterialTheme.typography.labelSmall,
            color = content,
            maxLines = 1,
        )
    }
}

private fun formatBuiltAt(seconds: Long): String? {
    if (seconds <= 0L) return null
    return runCatching {
        SimpleDateFormat("d MMM yyyy, HH:mm", Locale.forLanguageTag("ru-RU"))
            .format(Date(seconds * 1000L))
    }.getOrNull()
}

// =========================================================================
// Секции формы
// =========================================================================

@Composable
private fun SourceSection(vm: WebifyViewModel, pickHtml: () -> Unit, pickZip: () -> Unit) {
    val form = vm.form
    Column {
        SectionLabel("Источник")
        PillSegmented(
            options = listOf(
                SourceType.URL to "URL",
                SourceType.HTML to "HTML",
                SourceType.ZIP to "ZIP",
            ),
            selected = form.sourceType,
            onSelect = { type -> vm.update { it.copy(sourceType = type) } },
            modifier = Modifier.fillMaxWidth(),
            contentDescription = "Тип исходника",
        )
        Spacer(Modifier.height(10.dp))
        TonalCard {
            when (form.sourceType) {
                SourceType.URL -> {
                    WTextField(
                        value = form.url,
                        onValueChange = { value -> vm.update { it.copy(url = value) } },
                        label = "Адрес сайта",
                        placeholder = "https://example.com",
                        supporting = "Приложение откроет сайт во встроенном WebView, а без сети покажет страницу-заглушку.",
                        keyboardType = KeyboardType.Uri,
                        imeAction = ImeAction.Go,
                    )
                }

                SourceType.HTML -> {
                    PillSegmented(
                        options = listOf(
                            HtmlMode.TEXT to "Разметка",
                            HtmlMode.FILE to "Файл",
                        ),
                        selected = form.htmlMode,
                        onSelect = { mode -> vm.update { it.copy(htmlMode = mode) } },
                        modifier = Modifier.fillMaxWidth(),
                        contentDescription = "Способ задать HTML",
                    )
                    Spacer(Modifier.height(14.dp))
                    if (form.htmlMode == HtmlMode.TEXT) {
                        WTextField(
                            value = form.htmlText,
                            onValueChange = { value -> vm.update { it.copy(htmlText = value) } },
                            label = "HTML-разметка",
                            placeholder = "<!DOCTYPE html>\n<html>…</html>",
                            supporting = "Одиночная страница: скрипты и стили сохранятся как есть.",
                            singleLine = false,
                            minLines = 4,
                            maxLines = 8,
                            keyboardType = KeyboardType.Text,
                            imeAction = ImeAction.Default,
                        )
                    } else {
                        FilePickRow(
                            badge = "HTML",
                            title = form.htmlFileName ?: "Файл не выбран",
                            supporting = if (form.htmlFileName != null) {
                                "Страница вшивается внутрь как index.html"
                            } else {
                                "Одиночный .html или .htm файл"
                            },
                            actionLabel = if (form.htmlFileName != null) "Заменить" else "Выбрать файл",
                            onAction = pickHtml,
                            onClear = if (form.htmlFileName != null) vm::clearHtmlFile else null,
                        )
                    }
                }

                SourceType.ZIP -> {
                    FilePickRow(
                        badge = "ZIP",
                        title = form.zipFileName ?: "Архив не выбран",
                        supporting = if (form.zipFileName != null) {
                            "Ищем index.html и отбрасываем лишнее"
                        } else {
                            "Экспорт Google AI Studio или статическая сборка сайта"
                        },
                        actionLabel = if (form.zipFileName != null) "Заменить" else "Выбрать ZIP",
                        onAction = pickZip,
                        onClear = if (form.zipFileName != null) vm::clearZip else null,
                    )
                }
            }
        }
    }
}

@Composable
private fun AppInfoSection(vm: WebifyViewModel, pickIcon: () -> Unit) {
    val colors = WTheme.colors
    val form = vm.form
    Column {
        SectionLabel("Приложение")
        TonalCard {
            WTextField(
                value = form.appName,
                onValueChange = { value -> vm.update { it.copy(appName = value) } },
                label = "Название",
                placeholder = "Моё приложение",
                supporting = "Показывается на домашнем экране и в заголовке окна",
                imeAction = ImeAction.Next,
            )
            Spacer(Modifier.height(16.dp))
            val packageLocked = vm.updateTarget != null
            WTextField(
                value = form.packageId,
                onValueChange = { value ->
                    if (!packageLocked) vm.update { it.copy(packageId = value) }
                },
                label = "Package ID",
                placeholder = previewPackageId(form.appName),
                supporting = if (packageLocked) {
                    "Зафиксировано для установки поверх старой версии"
                } else {
                    "Оставьте пустым — соберём из названия (org.webify.…)"
                },
                supportingColor = if (packageLocked) colors.primary else null,
                keyboardType = KeyboardType.Uri,
                imeAction = ImeAction.Next,
                enabled = !packageLocked,
                trailingIcon = if (packageLocked) {
                    {
                        Icon(
                            imageVector = Icons.Filled.Lock,
                            contentDescription = "Зафиксировано для установки поверх старой версии",
                            tint = colors.primary,
                            modifier = Modifier.size(20.dp),
                        )
                    }
                } else {
                    null
                },
            )
            Spacer(Modifier.height(16.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                WTextField(
                    value = form.versionName,
                    onValueChange = { value -> vm.update { it.copy(versionName = value) } },
                    label = "Версия",
                    placeholder = "1.0.0",
                    modifier = Modifier.weight(1f),
                    imeAction = ImeAction.Next,
                )
                WTextField(
                    value = form.versionCode,
                    onValueChange = { value ->
                        vm.update { it.copy(versionCode = value.filter(Char::isDigit).take(10)) }
                    },
                    label = "Код версии",
                    placeholder = "1",
                    modifier = Modifier.weight(1f),
                    keyboardType = KeyboardType.Number,
                    imeAction = ImeAction.Done,
                )
            }
        }
        Spacer(Modifier.height(10.dp))
        TonalCard {
            Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth()) {
                AppIconSeat(icon = vm.iconPreview, size = 48.dp, corner = 14.dp)
                Spacer(Modifier.width(12.dp))
                Column(Modifier.weight(1f)) {
                    Text(
                        text = form.iconName ?: "Иконка по умолчанию",
                        style = MaterialTheme.typography.titleSmall,
                        color = colors.onSurface,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Spacer(Modifier.height(2.dp))
                    Text(
                        text = if (form.iconName != null) {
                            "PNG, JPG, WebP, ICO, BMP или GIF"
                        } else {
                            "Сгенерируем фирменную иконку Webify"
                        },
                        style = MaterialTheme.typography.bodySmall,
                        color = colors.onSurfaceVariant,
                        maxLines = 2,
                    )
                }
            }
            Spacer(Modifier.height(10.dp))
            Row(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
                modifier = Modifier.padding(start = 60.dp),
            ) {
                WPillButton(
                    text = if (form.iconName != null) "Заменить" else "Выбрать иконку",
                    onClick = pickIcon,
                    leading = { Icon(Icons.Filled.Add, contentDescription = null, modifier = Modifier.size(18.dp)) },
                )
                if (form.iconName != null) {
                    WPillButton(text = "Убрать", onClick = vm::removeIcon)
                }
            }
        }
    }
}

@Composable
private fun PlatformsSection(vm: WebifyViewModel) {
    val form = vm.form
    Column {
        SectionLabel("Платформы")
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            PlatformRow(listOf(Platform.ANDROID, Platform.WINDOWS), form, vm)
            PlatformRow(listOf(Platform.LINUX, Platform.MAC_OS), form, vm)
        }
        Text(
            text = "Desktop-сборки появятся в папке результатов рядом с APK; macOS сохраняется как .app-бандл.",
            style = MaterialTheme.typography.bodySmall,
            color = WTheme.colors.onSurfaceVariant,
            modifier = Modifier.padding(start = 6.dp, end = 6.dp, top = 10.dp),
        )
    }
}

@Composable
private fun PlatformRow(platforms: List<Platform>, form: FormState, vm: WebifyViewModel) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        platforms.forEach { platform ->
            PlatformChip(
                platform = platform,
                selected = platform in form.platforms,
                onToggle = { vm.togglePlatform(platform) },
                modifier = Modifier.weight(1f),
            )
        }
    }
}

@Composable
private fun PlatformChip(
    platform: Platform,
    selected: Boolean,
    onToggle: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = WTheme.colors
    val background by animateColorAsState(
        targetValue = if (selected) colors.primaryContainer else colors.surfaceContainerHigh,
        label = "chipBackground",
    )
    val foreground by animateColorAsState(
        targetValue = if (selected) colors.onPrimaryContainer else colors.onSurfaceVariant,
        label = "chipForeground",
    )
    Row(
        modifier = modifier
            .heightIn(min = 62.dp)
            .clip(RoundedCornerShape(20.dp))
            .background(background)
            .toggleable(value = selected, role = Role.Checkbox, onValueChange = { onToggle() })
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(
                text = platformDisplay(platform),
                style = MaterialTheme.typography.titleSmall,
                color = foreground,
                maxLines = 1,
            )
            Spacer(Modifier.height(2.dp))
            Text(
                text = platformHint(platform),
                style = MaterialTheme.typography.labelSmall,
                color = foreground.copy(alpha = 0.72f),
                maxLines = 1,
            )
        }
        if (selected) {
            Icon(
                imageVector = Icons.Filled.Check,
                contentDescription = null,
                tint = colors.primary,
                modifier = Modifier.size(18.dp),
            )
        }
    }
}

@Composable
private fun BehaviorSection(vm: WebifyViewModel) {
    val colors = WTheme.colors
    val form = vm.form
    Column {
        SectionLabel("Поведение")
        Column(modifier = Modifier.padding(bottom = 14.dp)) {
            Text(
                "Ориентация экрана",
                style = MaterialTheme.typography.titleSmall,
                color = colors.onSurface,
                modifier = Modifier.padding(start = 6.dp, bottom = 8.dp),
            )
            PillSegmented(
                options = listOf(
                    "auto" to "Авто",
                    "portrait" to "Портрет",
                    "landscape" to "Альбомная",
                ),
                selected = form.orientation,
                onSelect = { value -> vm.update { state -> state.copy(orientation = value) } },
                modifier = Modifier.fillMaxWidth(),
                contentDescription = "Ориентация экрана",
            )
            Text(
                "Авто — по датчику и системной настройке; портрет и альбомная — жёстко закреплены.",
                style = MaterialTheme.typography.bodySmall,
                color = colors.onSurfaceVariant,
                modifier = Modifier.padding(start = 6.dp, top = 6.dp),
            )
        }
        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
            val count = 4
            ToggleRow(
                title = "На весь экран",
                supporting = "Скрыть системные панели внутри приложения",
                checked = form.fullscreen,
                onCheckedChange = { value -> vm.update { state -> state.copy(fullscreen = value) } },
                modifier = Modifier.grouped(0, count, colors.surfaceContainerLow),
            )
            ToggleRow(
                title = "Масштабирование",
                supporting = "Разрешить щипковое масштабирование страниц",
                checked = form.allowZoom,
                onCheckedChange = { value -> vm.update { state -> state.copy(allowZoom = value) } },
                modifier = Modifier.grouped(1, count, colors.surfaceContainerLow),
            )
            ToggleRow(
                title = "Обновление жестом",
                supporting = "Потянуть страницу вниз, чтобы перезагрузить её",
                checked = form.pullToRefresh,
                onCheckedChange = { value -> vm.update { state -> state.copy(pullToRefresh = value) } },
                modifier = Modifier.grouped(2, count, colors.surfaceContainerLow),
            )
            ToggleRow(
                title = "Отладка WebView",
                supporting = "Разрешить инспектор страниц (для разработки)",
                checked = form.allowDevtools,
                onCheckedChange = { value -> vm.update { state -> state.copy(allowDevtools = value) } },
                modifier = Modifier.grouped(3, count, colors.surfaceContainerLow),
            )
        }
    }
}

@Composable
private fun AccessSection(vm: WebifyViewModel) {
    val colors = WTheme.colors
    val form = vm.form
    Column {
        SectionLabel("Доступы и защита")
        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
            val count = 5
            ToggleRow(
                title = "Камера",
                supporting = "Съёмка и QR-коды внутри приложения",
                checked = form.camera,
                onCheckedChange = { value -> vm.update { state -> state.copy(camera = value) } },
                modifier = Modifier.grouped(0, count, colors.surfaceContainerLow),
            )
            ToggleRow(
                title = "Микрофон",
                supporting = "Запись звука и голосовой ввод",
                checked = form.microphone,
                onCheckedChange = { value -> vm.update { state -> state.copy(microphone = value) } },
                modifier = Modifier.grouped(1, count, colors.surfaceContainerLow),
            )
            ToggleRow(
                title = "Геолокация",
                supporting = "Определение местоположения",
                checked = form.geolocation,
                onCheckedChange = { value -> vm.update { state -> state.copy(geolocation = value) } },
                modifier = Modifier.grouped(2, count, colors.surfaceContainerLow),
            )
            ToggleRow(
                title = "Уведомления",
                supporting = "Запрос права на push-уведомления",
                checked = form.notifications,
                onCheckedChange = { value -> vm.update { state -> state.copy(notifications = value) } },
                modifier = Modifier.grouped(3, count, colors.surfaceContainerLow),
            )
            Column(
                modifier = Modifier
                    .grouped(4, count, colors.surfaceContainerLow)
                    .padding(16.dp),
            ) {
                WTextField(
                    value = form.pinCode,
                    onValueChange = { value ->
                        vm.update { state -> state.copy(pinCode = value.filter(Char::isDigit).take(10)) }
                    },
                    label = "PIN-код при запуске",
                    placeholder = "Не задан",
                    supporting = "4–10 цифр; пустое поле — без блокировки",
                    keyboardType = KeyboardType.NumberPassword,
                    imeAction = ImeAction.Done,
                )
            }
        }
    }
}

@Composable
private fun UpdatesSection(vm: WebifyViewModel) {
    val form = vm.form
    Column {
        SectionLabel("Обновления")
        TonalCard {
            WTextField(
                value = form.updateUrl,
                onValueChange = { value -> vm.update { it.copy(updateUrl = value) } },
                label = "Манифест обновлений",
                placeholder = "https://example.com/webify-update.json",
                supporting = "Ссылка на webify-update.json: приложение проверит его при запуске и предложит установить версию с большим кодом. Пусто — проверка выключена.",
                keyboardType = KeyboardType.Uri,
                imeAction = ImeAction.Done,
            )
        }
    }
}

@Composable
private fun ToggleRow(
    title: String,
    supporting: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = WTheme.colors
    Row(
        modifier = modifier
            .fillMaxWidth()
            .toggleable(value = checked, role = Role.Switch, onValueChange = onCheckedChange)
            .padding(horizontal = 16.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(title, style = MaterialTheme.typography.titleSmall, color = colors.onSurface)
            Spacer(Modifier.height(2.dp))
            Text(supporting, style = MaterialTheme.typography.bodySmall, color = colors.onSurfaceVariant)
        }
        Spacer(Modifier.width(12.dp))
        Switch(
            checked = checked,
            onCheckedChange = null,
            colors = SwitchDefaults.colors(
                checkedThumbColor = colors.onPrimary,
                checkedTrackColor = colors.primary,
                checkedBorderColor = colors.primary,
                uncheckedThumbColor = colors.outline,
                uncheckedTrackColor = colors.surfaceContainerHighest,
                uncheckedBorderColor = colors.outline,
            ),
        )
    }
}

@Composable
private fun BuildSection(vm: WebifyViewModel) {
    val colors = WTheme.colors
    val templates = vm.templates
    val folderPicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
        if (uri != null) vm.onLocationTreePicked(uri)
    }
    val pickFolder: () -> Unit = {
        runCatching { folderPicker.launch(null) }
            .onFailure { vm.reportError("На устройстве не нашлось приложения для выбора папки") }
    }

    Column {
        vm.error?.let { message ->
            NoticeCard(
                text = message,
                container = colors.errorContainer,
                content = colors.onErrorContainer,
                icon = {
                    Icon(
                        imageVector = Icons.Filled.Warning,
                        contentDescription = null,
                        tint = colors.onErrorContainer,
                        modifier = Modifier.size(20.dp),
                    )
                },
            )
            Spacer(Modifier.height(10.dp))
        }
        vm.notice?.let { message ->
            NoticeCard(
                text = message,
                container = colors.surfaceContainerHigh,
                content = colors.onSurface,
                icon = {
                    Icon(
                        imageVector = Icons.Filled.Info,
                        contentDescription = null,
                        tint = colors.primary,
                        modifier = Modifier.size(20.dp),
                    )
                },
            )
            Spacer(Modifier.height(10.dp))
        }

        if (templates == null) {
            NoticeCard(
                text = "Ядро webify-core не загрузилось. Проверьте, что в APK упакованы jniLibs и сгенерированные Kotlin-биндинги UniFFI.",
                container = colors.errorContainer,
                content = colors.onErrorContainer,
                icon = {
                    Icon(
                        imageVector = Icons.Filled.Warning,
                        contentDescription = null,
                        tint = colors.onErrorContainer,
                        modifier = Modifier.size(20.dp),
                    )
                },
            )
            Spacer(Modifier.height(10.dp))
        } else {
            val missing = buildList {
                if (!templates.android) add("Android (base_template.apk)")
                if (!templates.windows) add("Windows (runner-win.exe)")
                if (!templates.linux) add("Linux (runner-linux)")
                if (!templates.macos) add("macOS (runner-macos)")
            }
            if (missing.isNotEmpty()) {
                NoticeCard(
                    text = "В это ядро не встроены шаблоны раннеров: ${missing.joinToString(", ")}. " +
                        "Сборка этих платформ вернёт ошибку «шаблон не встроен» — пересоберите ядро через CI.",
                    container = colors.surfaceContainerHigh,
                    content = colors.onSurface,
                    icon = {
                        Icon(
                            imageVector = Icons.Filled.Info,
                            contentDescription = null,
                            tint = colors.primary,
                            modifier = Modifier.size(20.dp),
                        )
                    },
                )
                Spacer(Modifier.height(10.dp))
            }
        }

        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(bottom = 12.dp)
                .clip(RoundedCornerShape(24.dp))
                .background(colors.surfaceContainerLow)
                .padding(16.dp),
        ) {
            Text(
                "КУДА СОХРАНЯТЬ",
                style = MaterialTheme.typography.labelSmall,
                color = colors.onSurfaceVariant,
            )
            Spacer(Modifier.height(4.dp))
            Text(
                text = vm.saveLocationSummary(),
                style = MaterialTheme.typography.titleSmall,
                color = colors.onSurface,
            )
            if (vm.saveTreeUri != null) {
                Spacer(Modifier.height(4.dp))
                Text(
                    "После каждой сборки готовые файлы копируются в выбранную папку; ключи подписи остаются в приложении.",
                    style = MaterialTheme.typography.bodySmall,
                    color = colors.onSurfaceVariant,
                )
            }
            Spacer(Modifier.height(10.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                WPillButton(
                    text = if (vm.saveTreeUri != null) "Изменить папку" else "Выбрать папку",
                    onClick = pickFolder,
                )
                if (vm.saveTreeUri != null) {
                    WPillButton(text = "Сбросить", onClick = vm::resetSaveLocation)
                }
            }
        }

        val updating = vm.updateTarget != null
        WPrimaryButton(
            text = when {
                vm.building -> "Собираем…"
                updating -> "Собрать обновление"
                else -> "Собрать приложение"
            },
            onClick = vm::build,
            enabled = !vm.building,
            leading = {
                if (updating) {
                    Icon(
                        imageVector = Icons.Filled.Lock,
                        contentDescription = null,
                        modifier = Modifier.size(20.dp),
                    )
                } else {
                    SparkGlyph(modifier = Modifier.size(20.dp), color = LocalContentColor.current)
                }
            },
        )
        if (updating) {
            Spacer(Modifier.height(8.dp))
            Text(
                text = "Package ID и ключ подписи остаются прежними; код версии и патч-версия уже увеличены. " +
                    "Для ZIP/HTML можно выбрать новый файл или оставить прежний.",
                style = MaterialTheme.typography.bodySmall,
                color = colors.onSurfaceVariant,
                modifier = Modifier.padding(horizontal = 6.dp),
            )
        }
        Spacer(Modifier.height(10.dp))
        Text(
            text = "Служебная копия: ${vm.outputDir}",
            style = MaterialTheme.typography.bodySmall,
            color = colors.onSurfaceVariant,
            modifier = Modifier.padding(horizontal = 6.dp),
        )
    }
}

@Composable
private fun FooterNote() {
    val colors = WTheme.colors
    Column(modifier = Modifier.padding(horizontal = 6.dp)) {
        Text(
            "WEBIFY · MATERIAL 3 EXPRESSIVE",
            style = MaterialTheme.typography.labelSmall,
            color = colors.onSurfaceVariant.copy(alpha = 0.8f),
        )
        Spacer(Modifier.height(4.dp))
        Text(
            "Сборка идёт прямо на устройстве, без сети. Исходники и готовые файлы никуда не отправляются.",
            style = MaterialTheme.typography.bodySmall,
            color = colors.onSurfaceVariant,
        )
    }
}

// =========================================================================
// Экран результата
// =========================================================================

@Composable
private fun ResultScreen(vm: WebifyViewModel) {
    val colors = WTheme.colors
    val context = LocalContext.current
    val report = vm.report
    var configExpanded by remember { mutableStateOf(false) }

    Box(modifier = Modifier.fillMaxSize().background(colors.surface)) {
        LazyColumn(
            modifier = Modifier.fillMaxSize().systemBarsPadding(),
            contentPadding = PaddingValues(start = 20.dp, end = 20.dp, top = 16.dp, bottom = 40.dp),
        ) {
            item(key = "top") {
                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth()) {
                    IconButton(
                        onClick = vm::backToForm,
                        modifier = Modifier
                            .size(44.dp)
                            .clip(CircleShape)
                            .background(colors.surfaceContainerHigh),
                    ) {
                        Icon(
                            imageVector = Icons.AutoMirrored.Filled.ArrowBack,
                            contentDescription = "Вернуться к форме",
                            tint = colors.onSurface,
                        )
                    }
                    Spacer(Modifier.width(12.dp))
                    Text(
                        text = "РЕЗУЛЬТАТ СБОРКИ",
                        style = MaterialTheme.typography.labelMedium,
                        color = colors.onSurfaceVariant,
                        modifier = Modifier.weight(1f),
                    )
                    Text(
                        text = "ядро ${vm.coreVersion}",
                        style = MaterialTheme.typography.labelSmall,
                        color = colors.onSurfaceVariant,
                    )
                }
            }

            if (report == null) {
                item(key = "empty") {
                    Spacer(Modifier.height(24.dp))
                    TonalCard {
                        Text(
                            "Пока ничего не собрано.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = colors.onSurfaceVariant,
                        )
                    }
                }
            } else {
                val artifacts = report.artifacts
                val totalBytes = artifacts.fold(0UL) { acc, artifact -> acc + artifact.sizeBytes }

                item(key = "hero") {
                    Spacer(Modifier.height(20.dp))
                    ResultHero(
                        artifactCount = artifacts.size,
                        totalBytes = totalBytes,
                        outputDir = vm.outputDir,
                        savedTo = vm.copiedTo,
                        onAgain = vm::backToForm,
                    )
                }

                item(key = "alerts") {
                    val hasError = vm.error != null
                    val hasNotice = vm.notice != null
                    if (hasError || hasNotice) {
                        Spacer(Modifier.height(12.dp))
                    }
                    vm.error?.let { message ->
                        NoticeCard(
                            text = message,
                            container = colors.errorContainer,
                            content = colors.onErrorContainer,
                            icon = {
                                Icon(
                                    imageVector = Icons.Filled.Warning,
                                    contentDescription = null,
                                    tint = colors.onErrorContainer,
                                    modifier = Modifier.size(20.dp),
                                )
                            },
                        )
                        if (hasNotice) Spacer(Modifier.height(8.dp))
                    }
                    vm.notice?.let { message ->
                        NoticeCard(
                            text = message,
                            container = colors.surfaceContainerHigh,
                            content = colors.onSurface,
                            icon = {
                                Icon(
                                    imageVector = Icons.Filled.Info,
                                    contentDescription = null,
                                    tint = colors.primary,
                                    modifier = Modifier.size(20.dp),
                                )
                            },
                        )
                    }
                }

                vm.installApkPath?.let { apkPath ->
                    item(key = "install-update") {
                        Spacer(Modifier.height(16.dp))
                        InstallUpdateCard(
                            apkPath = apkPath,
                            onInstall = {
                                installApkUpdate(
                                    context = context,
                                    path = apkPath,
                                    onNotice = vm::notify,
                                    onError = vm::reportError,
                                )
                            },
                        )
                    }
                }

                item(key = "artifacts-label") {
                    Spacer(Modifier.height(28.dp))
                    SectionLabel("Артефакты")
                }

                items(items = artifacts, key = { it.path }) { artifact ->
                    ArtifactCard(
                        artifact = artifact,
                        onShare = {
                            shareArtifact(
                                context = context,
                                artifact = artifact,
                                onNotice = vm::notify,
                                onError = vm::reportError,
                            )
                        },
                        onCopyPath = {
                            copyText(context, artifact.path)
                            vm.notify("Путь скопирован в буфер обмена")
                        },
                    )
                    Spacer(Modifier.height(10.dp))
                }

                if (report.warnings.isNotEmpty()) {
                    item(key = "warnings") {
                        Spacer(Modifier.height(14.dp))
                        SectionLabel("Предупреждения")
                        TonalCard(color = colors.surfaceContainerHigh, corner = 24.dp) {
                            report.warnings.forEach { warning ->
                                Row(
                                    verticalAlignment = Alignment.Top,
                                    modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                                ) {
                                    Icon(
                                        imageVector = Icons.Filled.Info,
                                        contentDescription = null,
                                        tint = colors.secondary,
                                        modifier = Modifier.size(18.dp),
                                    )
                                    Spacer(Modifier.width(8.dp))
                                    Text(
                                        text = warning,
                                        style = MaterialTheme.typography.bodySmall,
                                        color = colors.onSurfaceVariant,
                                        modifier = Modifier.weight(1f),
                                    )
                                }
                            }
                        }
                    }
                }

                item(key = "config") {
                    Spacer(Modifier.height(20.dp))
                    SectionLabel("Итоговый app_config.json")
                    TonalCard(color = colors.surfaceContainerLow, corner = 24.dp) {
                        Text(
                            text = report.configJson,
                            style = MaterialTheme.typography.labelSmall.copy(
                                fontFamily = FontFamily.Monospace,
                                lineHeight = 18.sp,
                            ),
                            color = colors.onSurfaceVariant,
                            maxLines = if (configExpanded) Int.MAX_VALUE else 10,
                            overflow = if (configExpanded) TextOverflow.Clip else TextOverflow.Ellipsis,
                        )
                        Spacer(Modifier.height(10.dp))
                        WPillButton(
                            text = if (configExpanded) "Свернуть" else "Показать полностью",
                            onClick = { configExpanded = !configExpanded },
                        )
                    }
                }
            }

            item(key = "footer") {
                Spacer(Modifier.height(28.dp))
                FooterNote()
            }
        }
    }
}

@Composable
private fun ResultHero(
    artifactCount: Int,
    totalBytes: ULong,
    outputDir: String,
    savedTo: String?,
    onAgain: () -> Unit,
) {
    val colors = WTheme.colors
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(32.dp))
            .background(colors.primaryContainer)
            .padding(24.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            BurstSeat(
                modifier = Modifier.size(64.dp),
                burstColor = colors.highlight,
                markColor = colors.onHighlight,
            )
            Spacer(Modifier.width(16.dp))
            Column(Modifier.weight(1f)) {
                Text(
                    "СБОРКА ЗАВЕРШЕНА",
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.onPrimaryContainer.copy(alpha = 0.78f),
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    "Готово",
                    style = MaterialTheme.typography.displaySmall,
                    color = colors.onPrimaryContainer,
                    modifier = Modifier.semantics { heading() },
                )
            }
        }
        Spacer(Modifier.height(14.dp))
        Text(
            text = "${pluralFiles(artifactCount)} · ${formatBytes(totalBytes)}",
            style = MaterialTheme.typography.headlineSmall,
            color = colors.onPrimaryContainer,
        )
        Spacer(Modifier.height(6.dp))
        Text(
            "APK можно установить сразу, остальные сборки лежат рядом в папке Webify.",
            style = MaterialTheme.typography.bodyMedium,
            color = colors.onPrimaryContainer.copy(alpha = 0.88f),
        )
        Spacer(Modifier.height(14.dp))
        Text(
            if (savedTo != null) "СОХРАНЕНО В ВЫБРАННУЮ ПАПКУ" else "ПАПКА РЕЗУЛЬТАТА",
            style = MaterialTheme.typography.labelSmall,
            color = colors.onPrimaryContainer.copy(alpha = 0.72f),
        )
        Spacer(Modifier.height(4.dp))
        Text(
            text = if (savedTo != null) savedTo else outputDir,
            style = MaterialTheme.typography.labelSmall,
            color = colors.onPrimaryContainer,
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(14.dp))
                .background(colors.onPrimaryContainer.copy(alpha = 0.08f))
                .padding(horizontal = 12.dp, vertical = 10.dp),
        )
        if (savedTo != null) {
            Spacer(Modifier.height(6.dp))
            Text(
                text = "Служебная копия остаётся в $outputDir — оттуда работают «Поделиться» и обновления.",
                style = MaterialTheme.typography.bodySmall,
                color = colors.onPrimaryContainer.copy(alpha = 0.8f),
            )
        }
        Spacer(Modifier.height(18.dp))
        WPrimaryButton(
            text = "Собрать ещё раз",
            onClick = onAgain,
            leading = { SparkGlyph(modifier = Modifier.size(20.dp), color = LocalContentColor.current) },
        )
    }
}

/** Карточка мгновенной установки собранного обновления APK. */
@Composable
private fun InstallUpdateCard(apkPath: String, onInstall: () -> Unit) {
    val colors = WTheme.colors
    TonalCard(color = colors.secondaryContainer) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Box(
                modifier = Modifier
                    .size(44.dp)
                    .clip(RoundedCornerShape(16.dp))
                    .background(colors.onSecondaryContainer),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = Icons.Filled.Lock,
                    contentDescription = null,
                    tint = colors.secondaryContainer,
                    modifier = Modifier.size(22.dp),
                )
            }
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                Text(
                    "ОБНОВЛЕНИЕ ГОТОВО",
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.onSecondaryContainer.copy(alpha = 0.78f),
                )
                Spacer(Modifier.height(2.dp))
                Text(
                    "Установить поверх старой версии",
                    style = MaterialTheme.typography.titleMedium,
                    color = colors.onSecondaryContainer,
                )
            }
        }
        Spacer(Modifier.height(10.dp))
        Text(
            "APK подписан тем же ключом, а Package ID совпадает — Android поставит новую версию " +
                "поверх установленной, данные и настройки сохранятся.",
            style = MaterialTheme.typography.bodySmall,
            color = colors.onSecondaryContainer.copy(alpha = 0.86f),
        )
        Spacer(Modifier.height(6.dp))
        Text(
            text = apkPath,
            style = MaterialTheme.typography.labelSmall,
            color = colors.onSecondaryContainer.copy(alpha = 0.72f),
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
        Spacer(Modifier.height(14.dp))
        WPrimaryButton(
            text = "Установить обновление",
            onClick = onInstall,
            leading = { SparkGlyph(modifier = Modifier.size(20.dp), color = LocalContentColor.current) },
        )
    }
}

@Composable
private fun ArtifactCard(
    artifact: BuildArtifact,
    onShare: () -> Unit,
    onCopyPath: () -> Unit,
) {
    val colors = WTheme.colors
    val isDirectory = remember(artifact.path) { File(artifact.path).isDirectory }

    val seatColor = when (artifact.platform) {
        Platform.ANDROID -> colors.primaryContainer
        Platform.WINDOWS -> colors.secondaryContainer
        Platform.LINUX -> colors.surfaceContainerHighest
        Platform.MAC_OS -> colors.highlight
    }
    val seatContent = when (artifact.platform) {
        Platform.ANDROID -> colors.onPrimaryContainer
        Platform.WINDOWS -> colors.onSecondaryContainer
        Platform.LINUX -> colors.onSurface
        Platform.MAC_OS -> colors.onHighlight
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(28.dp))
            .background(colors.surfaceContainerLow)
            .padding(16.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Box(
                modifier = Modifier
                    .size(48.dp)
                    .clip(RoundedCornerShape(16.dp))
                    .background(seatColor),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = platformLetter(artifact.platform),
                    style = MaterialTheme.typography.titleMedium,
                    color = seatContent,
                )
            }
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                Text(
                    text = artifact.displayName,
                    style = MaterialTheme.typography.titleSmall,
                    color = colors.onSurface,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Spacer(Modifier.height(2.dp))
                Text(
                    text = "${platformDisplay(artifact.platform)} · ${platformHint(artifact.platform)} · ${formatBytes(artifact.sizeBytes)}",
                    style = MaterialTheme.typography.bodySmall,
                    color = colors.onSurfaceVariant,
                )
            }
        }
        Spacer(Modifier.height(10.dp))
        Text(
            text = artifact.path,
            style = MaterialTheme.typography.labelSmall,
            color = colors.onSurfaceVariant,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(start = 60.dp),
        )
        if (isDirectory) {
            Spacer(Modifier.height(6.dp))
            Text(
                text = "Это папка .app: отправить её целиком через «Поделиться» нельзя — скопируйте путь и перенесите бандл с компьютера.",
                style = MaterialTheme.typography.bodySmall,
                color = colors.onSurfaceVariant,
                modifier = Modifier.padding(start = 60.dp),
            )
        }
        Spacer(Modifier.height(12.dp))
        Row(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (!isDirectory) {
                WPillButton(
                    text = "Поделиться",
                    onClick = onShare,
                    filled = true,
                    leading = { Icon(Icons.Filled.Share, contentDescription = null, modifier = Modifier.size(18.dp)) },
                )
            }
            WPillButton(
                text = if (isDirectory) "Копировать путь" else "Путь",
                onClick = onCopyPath,
            )
        }
    }
}

// =========================================================================
// Компоненты Material 3 Expressive
// =========================================================================

@Composable
private fun SectionLabel(text: String) {
    Text(
        text = text.uppercase(),
        style = MaterialTheme.typography.labelMedium,
        color = WTheme.colors.onSurfaceVariant,
        modifier = Modifier.padding(start = 6.dp, bottom = 10.dp),
    )
}

@Composable
private fun TonalCard(
    modifier: Modifier = Modifier,
    color: Color = WTheme.colors.surfaceContainerLow,
    corner: Dp = 28.dp,
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(corner))
            .background(color)
            .padding(16.dp),
        content = content,
    )
}

@Composable
private fun NoticeCard(
    text: String,
    container: Color,
    content: Color,
    icon: (@Composable () -> Unit)? = null,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(20.dp))
            .background(container)
            .padding(horizontal = 16.dp, vertical = 12.dp)
            .semantics { liveRegion = LiveRegionMode.Polite },
        verticalAlignment = Alignment.Top,
    ) {
        if (icon != null) {
            icon()
            Spacer(Modifier.width(10.dp))
        }
        Text(
            text = text,
            style = MaterialTheme.typography.bodyMedium,
            color = content,
            modifier = Modifier.weight(1f),
        )
    }
}

/** Заполненная пилюля-CTA с morph формы при нажатии: 28dp → 16dp и лёгкое сжатие. */
@Composable
private fun WPrimaryButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    leading: (@Composable () -> Unit)? = null,
) {
    val colors = WTheme.colors
    val reduced = WTheme.reducedMotion
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val morph = pressed && enabled && !reduced

    val corner by animateDpAsState(
        targetValue = if (morph) 16.dp else 28.dp,
        animationSpec = spring(dampingRatio = 0.62f, stiffness = 900f),
        label = "primaryCorner",
    )
    val scale by animateFloatAsState(
        targetValue = if (morph) 0.97f else 1f,
        animationSpec = spring(dampingRatio = 0.62f, stiffness = 900f),
        label = "primaryScale",
    )

    val background = if (enabled) colors.primary else colors.onSurface.copy(alpha = 0.12f)
    val foreground = if (enabled) colors.onPrimary else colors.onSurface.copy(alpha = 0.38f)

    Row(
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = 60.dp)
            .scale(scale)
            .clip(RoundedCornerShape(corner))
            .background(background)
            .clickable(
                interactionSource = interaction,
                indication = LocalIndication.current,
                enabled = enabled,
                role = Role.Button,
                onClickLabel = text,
                onClick = onClick,
            )
            .padding(horizontal = 24.dp, vertical = 16.dp),
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (leading != null) {
            CompositionLocalProvider(LocalContentColor provides foreground) { leading() }
            Spacer(Modifier.width(10.dp))
        }
        Text(
            text = text,
            style = MaterialTheme.typography.titleMedium,
            color = foreground,
            textAlign = TextAlign.Center,
            maxLines = 2,
        )
    }
}

/** Тональная или заполненная пилюля для вторичных действий. */
@Composable
private fun WPillButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    filled: Boolean = false,
    enabled: Boolean = true,
    leading: (@Composable () -> Unit)? = null,
) {
    val colors = WTheme.colors
    val background = when {
        !enabled -> colors.onSurface.copy(alpha = 0.12f)
        filled -> colors.primary
        else -> colors.secondaryContainer
    }
    val foreground = when {
        !enabled -> colors.onSurface.copy(alpha = 0.38f)
        filled -> colors.onPrimary
        else -> colors.onSecondaryContainer
    }
    Row(
        modifier = modifier
            .heightIn(min = 44.dp)
            .clip(CircleShape)
            .background(background)
            .clickable(
                enabled = enabled,
                role = Role.Button,
                onClickLabel = text,
                onClick = onClick,
            )
            .padding(horizontal = 18.dp, vertical = 10.dp),
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (leading != null) {
            CompositionLocalProvider(LocalContentColor provides foreground) { leading() }
            Spacer(Modifier.width(6.dp))
        }
        Text(
            text = text,
            style = MaterialTheme.typography.labelLarge,
            color = foreground,
            maxLines = 1,
        )
    }
}

/** Сегментированный переключатель: выбранный сегмент — заполненная пилюля. */
@Composable
private fun <T> PillSegmented(
    options: List<Pair<T, String>>,
    selected: T,
    onSelect: (T) -> Unit,
    modifier: Modifier = Modifier,
    contentDescription: String? = null,
) {
    val colors = WTheme.colors
    Row(
        modifier = modifier
            .clip(CircleShape)
            .background(colors.surfaceContainerHigh)
            .padding(4.dp)
            .selectableGroup(),
        horizontalArrangement = Arrangement.spacedBy(2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        options.forEach { (value, label) ->
            val isSelected = value == selected
            val background by animateColorAsState(
                targetValue = if (isSelected) colors.primary else Color.Transparent,
                label = "segmentBackground",
            )
            val foreground by animateColorAsState(
                targetValue = if (isSelected) colors.onPrimary else colors.onSurfaceVariant,
                label = "segmentForeground",
            )
            Box(
                modifier = Modifier
                    .weight(1f)
                    .heightIn(min = 44.dp)
                    .clip(CircleShape)
                    .background(background)
                    .selectable(
                        selected = isSelected,
                        role = Role.RadioButton,
                        onClick = { onSelect(value) },
                    )
                    .semantics {
                        if (contentDescription != null) {
                            this.contentDescription = "$contentDescription: $label"
                        }
                    }
                    .padding(horizontal = 12.dp, vertical = 10.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = label,
                    style = MaterialTheme.typography.labelLarge,
                    color = foreground,
                    maxLines = 1,
                    textAlign = TextAlign.Center,
                )
            }
        }
    }
}

/**
 * Тональное поле ввода: подпись сверху, контейнер 16dp, фокусная рамка primary.
 * При [enabled] = false поле заблокировано (например, Package ID в режиме
 * обновления), справа можно показать [trailingIcon] — замок.
 */
@Composable
private fun WTextField(
    value: String,
    onValueChange: (String) -> Unit,
    label: String,
    modifier: Modifier = Modifier,
    placeholder: String = "",
    supporting: String? = null,
    supportingColor: Color? = null,
    singleLine: Boolean = true,
    minLines: Int = 1,
    maxLines: Int = if (singleLine) 1 else 8,
    keyboardType: KeyboardType = KeyboardType.Text,
    imeAction: ImeAction = if (singleLine) ImeAction.Done else ImeAction.Default,
    enabled: Boolean = true,
    trailingIcon: (@Composable () -> Unit)? = null,
) {
    val colors = WTheme.colors
    var focused by remember { mutableStateOf(false) }
    val active = focused && enabled
    val borderColor by animateColorAsState(
        targetValue = if (active) colors.primary else colors.outlineVariant,
        label = "fieldBorder",
    )

    Column(modifier = modifier) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium,
            color = if (active) colors.primary else colors.onSurfaceVariant,
            modifier = Modifier.padding(start = 4.dp, bottom = 6.dp),
        )
        BasicTextField(
            value = value,
            onValueChange = onValueChange,
            enabled = enabled,
            singleLine = singleLine,
            minLines = if (singleLine) 1 else minLines,
            maxLines = maxLines,
            textStyle = MaterialTheme.typography.bodyLarge.copy(
                color = if (enabled) colors.onSurface else colors.onSurfaceVariant,
            ),
            cursorBrush = SolidColor(if (enabled) colors.primary else Color.Transparent),
            keyboardOptions = KeyboardOptions(keyboardType = keyboardType, imeAction = imeAction),
            modifier = Modifier
                .fillMaxWidth()
                .onFocusChanged { focused = it.isFocused && enabled },
            decorationBox = { innerTextField ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(16.dp))
                        .background(if (enabled) colors.surfaceContainerHigh else colors.surfaceContainerLow)
                        .border(
                            width = if (active) 2.dp else 1.dp,
                            color = borderColor,
                            shape = RoundedCornerShape(16.dp),
                        )
                        .padding(horizontal = 16.dp, vertical = if (singleLine) 15.dp else 13.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(modifier = Modifier.weight(1f)) {
                        if (value.isEmpty() && placeholder.isNotEmpty()) {
                            Text(
                                text = placeholder,
                                style = MaterialTheme.typography.bodyLarge,
                                color = colors.onSurfaceVariant.copy(alpha = 0.65f),
                                maxLines = if (singleLine) 1 else 4,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        innerTextField()
                    }
                    if (trailingIcon != null) {
                        Spacer(Modifier.width(8.dp))
                        trailingIcon()
                    }
                }
            },
        )
        if (supporting != null) {
            Text(
                text = supporting,
                style = MaterialTheme.typography.bodySmall,
                color = supportingColor ?: colors.onSurfaceVariant,
                modifier = Modifier.padding(start = 4.dp, top = 6.dp),
            )
        }
    }
}

@Composable
private fun FilePickRow(
    badge: String,
    title: String,
    supporting: String,
    actionLabel: String,
    onAction: () -> Unit,
    onClear: (() -> Unit)? = null,
) {
    val colors = WTheme.colors
    Column(modifier = Modifier.fillMaxWidth()) {
        Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth()) {
            Box(
                modifier = Modifier
                    .size(48.dp)
                    .clip(RoundedCornerShape(42.dp, 42.dp, 42.dp, 24.dp))
                    .background(colors.secondaryContainer),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = badge,
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.onSecondaryContainer,
                )
            }
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleSmall,
                    color = colors.onSurface,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Spacer(Modifier.height(2.dp))
                Text(
                    text = supporting,
                    style = MaterialTheme.typography.bodySmall,
                    color = colors.onSurfaceVariant,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        Spacer(Modifier.height(10.dp))
        Row(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
            modifier = Modifier.padding(start = 60.dp),
        ) {
            WPillButton(
                text = actionLabel,
                onClick = onAction,
                leading = { Icon(Icons.Filled.Add, contentDescription = null, modifier = Modifier.size(18.dp)) },
            )
            if (onClear != null) {
                WPillButton(text = "Убрать", onClick = onClear)
            }
        }
    }
}

/** Волнистый индикатор прогресса M3E; при reduced motion волна замирает. */
@Composable
private fun WavyProgress(
    modifier: Modifier = Modifier,
    color: Color = WTheme.colors.primary,
    trackColor: Color = WTheme.colors.outlineVariant,
) {
    val reduced = WTheme.reducedMotion
    val transition = rememberInfiniteTransition(label = "wavyProgress")
    val animatedPhase by transition.animateFloat(
        initialValue = 0f,
        targetValue = (2.0 * Math.PI).toFloat(),
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 1300, easing = LinearEasing),
            repeatMode = RepeatMode.Restart,
        ),
        label = "wavyPhase",
    )
    val phase = if (reduced) 0f else animatedPhase

    Canvas(modifier = modifier) {
        val width = size.width
        val middle = size.height / 2f
        val amplitude = size.height * 0.22f
        val wavelength = width / 5f
        val steps = 72

        val track = Path()
        val wave = Path()
        for (step in 0..steps) {
            val x = width * step / steps
            val y = middle + (
                sin((x / wavelength).toDouble() * 2.0 * Math.PI - phase) * amplitude
                ).toFloat()
            if (step == 0) {
                track.moveTo(x, middle)
                wave.moveTo(x, y)
            } else {
                track.lineTo(x, middle)
                wave.lineTo(x, y)
            }
        }
        drawPath(
            path = track,
            color = trackColor.copy(alpha = 0.55f),
            style = Stroke(width = size.height * 0.12f, cap = StrokeCap.Round),
        )
        drawPath(
            path = wave,
            color = color,
            style = Stroke(
                width = size.height * 0.24f,
                cap = StrokeCap.Round,
                join = StrokeJoin.Round,
            ),
        )
    }
}

// =========================================================================
// Знак, сиденья и глифы
// =========================================================================

/** Фирменный знак Webify: squircle-градиент, белая W и искра #E8F5A2. */
@Composable
fun WebifyMark(modifier: Modifier = Modifier) {
    Canvas(modifier = modifier) {
        val side = size.minDimension
        drawRoundRect(
            brush = Brush.linearGradient(
                colors = listOf(BrandDeep, BrandTeal, BrandBright),
                start = Offset(side * 0.09f, side * 0.04f),
                end = Offset(side * 0.91f, side * 0.96f),
            ),
            size = Size(side, side),
            cornerRadius = CornerRadius(side * 0.25f, side * 0.25f),
        )
        val w = Path().apply {
            moveTo(side * 0.207f, side * 0.324f)
            lineTo(side * 0.354f, side * 0.666f)
            lineTo(side * 0.504f, side * 0.477f)
            lineTo(side * 0.653f, side * 0.666f)
            lineTo(side * 0.793f, side * 0.324f)
        }
        drawPath(
            path = w,
            color = Color.White,
            style = Stroke(
                width = side * 0.113f,
                cap = StrokeCap.Round,
                join = StrokeJoin.Round,
            ),
        )
        drawSparkle(
            center = Offset(side * 0.793f, side * 0.195f),
            radius = side * 0.07f,
            color = BrandSpark,
        )
    }
}

/** Сиденье-звезда (burst) из библиотеки форм M3E с искрой внутри. */
@Composable
fun BurstSeat(
    modifier: Modifier = Modifier,
    burstColor: Color = WTheme.colors.highlight,
    markColor: Color = WTheme.colors.onHighlight,
) {
    Canvas(modifier = modifier) {
        val side = size.minDimension
        val centerX = size.width / 2f
        val centerY = size.height / 2f
        val spikes = 12
        val outer = side * 0.5f
        val inner = side * 0.36f
        val burst = Path()
        for (index in 0 until spikes * 2) {
            val angle = Math.toRadians(-90.0 + index * (360.0 / (spikes * 2)))
            val radius = if (index % 2 == 0) outer else inner
            val x = centerX + (radius * cos(angle)).toFloat()
            val y = centerY + (radius * sin(angle)).toFloat()
            if (index == 0) burst.moveTo(x, y) else burst.lineTo(x, y)
        }
        burst.close()
        drawPath(path = burst, color = burstColor)
        drawSparkle(
            center = Offset(centerX, centerY),
            radius = side * 0.17f,
            color = markColor,
        )
    }
}

/** Четырёхискрая звёздочка — общий элемент знака и сидений. */
private fun androidx.compose.ui.graphics.drawscope.DrawScope.drawSparkle(
    center: Offset,
    radius: Float,
    color: Color,
) {
    val r = radius
    val sparkle = Path().apply {
        moveTo(center.x, center.y - r)
        cubicTo(center.x + r * 0.14f, center.y - r * 0.32f, center.x + r * 0.32f, center.y - r * 0.14f, center.x + r, center.y)
        cubicTo(center.x + r * 0.32f, center.y + r * 0.14f, center.x + r * 0.14f, center.y + r * 0.32f, center.x, center.y + r)
        cubicTo(center.x - r * 0.14f, center.y + r * 0.32f, center.x - r * 0.32f, center.y + r * 0.14f, center.x - r, center.y)
        cubicTo(center.x - r * 0.32f, center.y - r * 0.14f, center.x - r * 0.14f, center.y - r * 0.32f, center.x, center.y - r)
        close()
    }
    drawPath(path = sparkle, color = color)
}

@Composable
private fun SparkGlyph(modifier: Modifier = Modifier, color: Color) {
    Canvas(modifier = modifier) {
        val side = size.minDimension
        val cx = size.width / 2f
        val cy = size.height / 2f
        val r = side * 0.48f
        val path = Path().apply {
            moveTo(cx, cy - r)
            cubicTo(cx + r * 0.12f, cy - r * 0.3f, cx + r * 0.3f, cy - r * 0.12f, cx + r, cy)
            cubicTo(cx + r * 0.3f, cy + r * 0.12f, cx + r * 0.12f, cy + r * 0.3f, cx, cy + r)
            cubicTo(cx - r * 0.12f, cy + r * 0.3f, cx - r * 0.3f, cy + r * 0.12f, cx - r, cy)
            cubicTo(cx - r * 0.3f, cy - r * 0.12f, cx - r * 0.12f, cy - r * 0.3f, cx, cy - r)
            close()
        }
        drawPath(path = path, color = color)
    }
}

@Composable
private fun AppIconSeat(icon: ImageBitmap?, size: Dp, corner: Dp, modifier: Modifier = Modifier) {
    val colors = WTheme.colors
    Box(
        modifier = modifier
            .size(size)
            .clip(RoundedCornerShape(corner))
            .background(colors.primaryContainer),
        contentAlignment = Alignment.Center,
    ) {
        if (icon != null) {
            Image(
                bitmap = icon,
                contentDescription = "Иконка приложения",
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
        } else {
            BurstSeat(
                modifier = Modifier.fillMaxSize(0.78f),
                burstColor = colors.onPrimaryContainer.copy(alpha = 0.16f),
                markColor = colors.onPrimaryContainer,
            )
        }
    }
}

// =========================================================================
// Вспомогательные функции
// =========================================================================

private val PLATFORM_ORDER = listOf(
    Platform.ANDROID,
    Platform.WINDOWS,
    Platform.LINUX,
    Platform.MAC_OS,
)

private fun Modifier.grouped(
    index: Int,
    count: Int,
    background: Color,
    outer: Dp = 28.dp,
    inner: Dp = 12.dp,
): Modifier {
    val shape = when {
        count <= 1 -> RoundedCornerShape(outer)
        index == 0 -> RoundedCornerShape(
            topStart = outer,
            topEnd = outer,
            bottomStart = inner,
            bottomEnd = inner,
        )
        index == count - 1 -> RoundedCornerShape(
            topStart = inner,
            topEnd = inner,
            bottomStart = outer,
            bottomEnd = outer,
        )
        else -> RoundedCornerShape(inner)
    }
    return this.clip(shape).background(background)
}

/**
 * Зеркало `transliterate` из `webify-core` (config.rs): кириллица → латиница
 * для предпросмотра package id и версий файлов.
 */
private fun transliterateChar(ch: Char): String? = when (ch.lowercaseChar()) {
    'а' -> "a"
    'б' -> "b"
    'в' -> "v"
    'г' -> "g"
    'д' -> "d"
    'е' -> "e"
    'ё' -> "e"
    'ж' -> "zh"
    'з' -> "z"
    'и' -> "i"
    'й' -> "y"
    'к' -> "k"
    'л' -> "l"
    'м' -> "m"
    'н' -> "n"
    'о' -> "o"
    'п' -> "p"
    'р' -> "r"
    'с' -> "s"
    'т' -> "t"
    'у' -> "u"
    'ф' -> "f"
    'х' -> "kh"
    'ц' -> "ts"
    'ч' -> "ch"
    'ш' -> "sh"
    'щ' -> "shch"
    'ъ', 'ь' -> ""
    'ы' -> "y"
    'э' -> "e"
    'ю' -> "yu"
    'я' -> "ya"
    'і' -> "i"
    'ї' -> "yi"
    'є' -> "ye"
    'ґ' -> "g"
    else -> null
}

fun transliterate(input: String): String = buildString {
    for (ch in input) {
        val mapped = transliterateChar(ch)
        if (mapped != null) {
            if (ch.isUpperCase()) append(mapped.replaceFirstChar { it.uppercaseChar() }) else append(mapped)
        } else {
            append(ch)
        }
    }
}

private fun isValidPackageId(id: String): Boolean {
    val parts = id.split('.')
    if (parts.size < 2 || parts.size > 8) return false
    return parts.all { seg ->
        seg.isNotEmpty() && seg.length <= 40 && seg[0] in 'a'..'z' &&
            seg.all { it in 'a'..'z' || it in '0'..'9' || it == '_' }
    }
}

/**
 * Зеркало `sanitize_package_id` ядра: допустимый ввод — как есть (в нижнем
 * регистре), иначе `org.webify.<транслит имени без пробелов и знаков>`.
 */
fun sanitizePackagePreview(raw: String, appName: String): String {
    val candidate = raw.trim()
        .filter { it in 'A'..'Z' || it in 'a'..'z' || it in '0'..'9' || it == '.' || it == '_' }
        .map { it.lowercaseChar() }
        .joinToString("")
        .trim('.')
    if (isValidPackageId(candidate)) return candidate
    var ident = transliterate(appName).lowercase(Locale.ROOT).filter { it in 'a'..'z' || it in '0'..'9' }
    if (ident.isEmpty()) ident = "app"
    if (ident[0] in '0'..'9') ident = "app$ident"
    return "org.webify." + ident.take(32)
}

/** Предпросмотр package id по одному имени (плейсхолдер поля). */
fun previewPackageId(name: String): String = sanitizePackagePreview("", name)

fun platformDisplay(platform: Platform): String = when (platform) {
    Platform.ANDROID -> "Android"
    Platform.WINDOWS -> "Windows"
    Platform.LINUX -> "Linux"
    Platform.MAC_OS -> "macOS"
}

fun platformHint(platform: Platform): String = when (platform) {
    Platform.ANDROID -> "APK"
    Platform.WINDOWS -> "EXE"
    Platform.LINUX -> "ELF"
    Platform.MAC_OS -> "APP"
}

fun platformLetter(platform: Platform): String = when (platform) {
    Platform.ANDROID -> "A"
    Platform.WINDOWS -> "W"
    Platform.LINUX -> "L"
    Platform.MAC_OS -> "M"
}

fun pluralFiles(count: Int): String {
    val mod10 = count % 10
    val mod100 = count % 100
    val word = when {
        mod10 == 1 && mod100 != 11 -> "файл"
        mod10 in 2..4 && mod100 !in 12..14 -> "файла"
        else -> "файлов"
    }
    return "$count $word"
}

fun formatBytes(bytes: ULong): String {
    val value = bytes.toDouble()
    return when {
        bytes >= 1_073_741_824UL -> String.format(Locale.forLanguageTag("ru-RU"), "%.2f ГБ", value / 1_073_741_824.0)
        bytes >= 1_048_576UL -> String.format(Locale.forLanguageTag("ru-RU"), "%.1f МБ", value / 1_048_576.0)
        bytes >= 1024UL -> String.format(Locale.forLanguageTag("ru-RU"), "%.0f КБ", value / 1024.0)
        else -> "$bytes Б"
    }
}

private fun mimeTypeFor(name: String): String = when (name.substringAfterLast('.', "").lowercase(Locale.ROOT)) {
    "apk" -> "application/vnd.android.package-archive"
    "zip" -> "application/zip"
    "exe" -> "application/vnd.microsoft.portable-executable"
    else -> "application/octet-stream"
}

private fun shareArtifact(
    context: Context,
    artifact: BuildArtifact,
    onNotice: (String) -> Unit,
    onError: (String?) -> Unit,
) {
    val file = File(artifact.path)
    if (!file.exists()) {
        onError("Файл не найден: ${artifact.path}. Возможно, папку результатов очистили.")
        return
    }
    if (file.isDirectory) {
        onError("Папка .app не отправляется через «Поделиться» — скопируйте путь и перенесите её целиком.")
        return
    }
    val result = runCatching {
        val uri = FileProvider.getUriForFile(context, "${context.packageName}.files", file)
        val send = Intent(Intent.ACTION_SEND).apply {
            type = mimeTypeFor(artifact.displayName)
            putExtra(Intent.EXTRA_STREAM, uri)
            putExtra(Intent.EXTRA_SUBJECT, artifact.displayName)
            clipData = ClipData.newUri(context.contentResolver, artifact.displayName, uri)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        val chooser = Intent.createChooser(send, "Поделиться: ${artifact.displayName}").apply {
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        context.startActivity(chooser)
    }
    result
        .onSuccess {
            onError(null)
            onNotice("Открыто меню «Поделиться»")
        }
        .onFailure {
            onError("Не удалось поделиться файлом: ${it.message ?: "неизвестная ошибка"}")
        }
}

/**
 * Запускает установку APK поверх старой версии. На Android 8+ сначала
 * проверяет разрешение «Установка неизвестных приложений» и при
 * необходимости открывает системные настройки для Webify.
 */
private fun installApkUpdate(
    context: Context,
    path: String,
    onNotice: (String) -> Unit,
    onError: (String?) -> Unit,
) {
    val file = File(path)
    if (!file.isFile) {
        onError("APK обновления не найден: $path. Соберите обновление ещё раз.")
        return
    }
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O &&
        !context.packageManager.canRequestPackageInstalls()
    ) {
        onError(null)
        onNotice(
            "Разрешите Webify установку неизвестных приложений, затем вернитесь и нажмите " +
                "«Установить обновление» ещё раз."
        )
        val settings = Intent(
            Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
            Uri.parse("package:${context.packageName}"),
        ).apply { addFlags(Intent.FLAG_ACTIVITY_NEW_TASK) }
        runCatching { context.startActivity(settings) }
            .onFailure {
                onError("Не удалось открыть настройки разрешения установки: ${it.message ?: "неизвестная ошибка"}")
            }
        return
    }
    val result = runCatching {
        val uri = FileProvider.getUriForFile(context, "${context.packageName}.files", file)
        val install = Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(uri, "application/vnd.android.package-archive")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
            clipData = ClipData.newUri(context.contentResolver, file.name, uri)
        }
        context.startActivity(install)
    }
    result
        .onSuccess {
            onError(null)
            onNotice("Открыто окно установки обновления. Нажмите «Обновить» — данные приложения сохранятся.")
        }
        .onFailure {
            onError("Не удалось запустить установку обновления: ${it.message ?: "неизвестная ошибка"}")
        }
}

private fun copyText(context: Context, text: String): Boolean {
    val manager = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
        ?: return false
    return runCatching {
        manager.setPrimaryClip(ClipData.newPlainText("Путь", text))
        true
    }.getOrDefault(false)
}
