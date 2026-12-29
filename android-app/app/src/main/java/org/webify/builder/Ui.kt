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
import androidx.compose.foundation.rememberScrollState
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
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Info
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.Share
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.RadioButton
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
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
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
    val noFolderPicker = stringResource(R.string.err_no_folder_picker)
    val pickFolder: () -> Unit = {
        runCatching { folderPicker.launch(null) }
            .onFailure { vm.reportError(noFolderPicker) }
    }
    val chosenLabel = vm.saveTreeLabel

    Box(modifier = Modifier.fillMaxSize().background(colors.surface)) {
        LazyColumn(
            modifier = Modifier.fillMaxSize().systemBarsPadding(),
            contentPadding = PaddingValues(start = 20.dp, end = 20.dp, top = 16.dp, bottom = 40.dp),
        ) {
            item(key = "header") { BrandHeader(vm) }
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
                        stringResource(R.string.onboarding_eyebrow),
                        style = MaterialTheme.typography.labelSmall,
                        color = colors.onPrimaryContainer.copy(alpha = 0.78f),
                    )
                    Spacer(Modifier.height(6.dp))
                    Text(
                        stringResource(R.string.onboarding_title),
                        style = MaterialTheme.typography.headlineMedium,
                        color = colors.onPrimaryContainer,
                        modifier = Modifier.semantics { heading() },
                    )
                    Spacer(Modifier.height(10.dp))
                    Text(
                        stringResource(R.string.onboarding_body),
                        style = MaterialTheme.typography.bodyMedium,
                        color = colors.onPrimaryContainer.copy(alpha = 0.9f),
                    )
                    Spacer(Modifier.height(8.dp))
                    Text(
                        stringResource(R.string.onboarding_keys_note),
                        style = MaterialTheme.typography.bodySmall,
                        color = colors.onPrimaryContainer.copy(alpha = 0.78f),
                    )
                }
            }
            item(key = "pick") {
                Spacer(Modifier.height(20.dp))
                TonalCard {
                    Text(
                        stringResource(R.string.onboarding_folder_label),
                        style = MaterialTheme.typography.labelSmall,
                        color = colors.onSurfaceVariant,
                    )
                    Spacer(Modifier.height(4.dp))
                    Text(
                        text = if (chosenLabel != null) {
                            stringResource(R.string.onboarding_folder_chosen, chosenLabel)
                        } else {
                            stringResource(R.string.onboarding_folder_default)
                        },
                        style = MaterialTheme.typography.titleSmall,
                        color = colors.onSurface,
                    )
                    Spacer(Modifier.height(14.dp))
                    WPrimaryButton(
                        text = if (chosenLabel != null) stringResource(R.string.action_choose_other_folder)
                        else stringResource(R.string.action_choose_folder),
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
                        text = stringResource(R.string.action_continue),
                        onClick = vm::finishLocationSetup,
                        leading = { Icon(Icons.Filled.Check, contentDescription = null, modifier = Modifier.size(20.dp)) },
                    )
                    Spacer(Modifier.height(10.dp))
                    WPillButton(
                        text = stringResource(R.string.onboarding_keep_default),
                        onClick = {
                            vm.keepDefaultLocation()
                            vm.finishLocationSetup()
                        },
                        modifier = Modifier.fillMaxWidth(),
                    )
                } else {
                    WPrimaryButton(
                        text = stringResource(R.string.onboarding_continue_default),
                        onClick = vm::finishLocationSetup,
                        leading = { SparkGlyph(modifier = Modifier.size(20.dp), color = LocalContentColor.current) },
                    )
                }
            }
            item(key = "note") {
                Spacer(Modifier.height(14.dp))
                Text(
                    stringResource(R.string.onboarding_change_note),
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
    val pluginPicker = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { uri ->
        if (uri != null) vm.installPluginZip(uri)
    }
    val noFilePicker = stringResource(R.string.err_no_file_picker)
    val noImagePicker = stringResource(R.string.err_no_image_picker)
    val noSavePicker = stringResource(R.string.err_no_save_picker)
    val pickHtml: () -> Unit = {
        runCatching { htmlPicker.launch("*/*") }
            .onFailure { vm.reportError(noFilePicker) }
    }
    val pickZip: () -> Unit = {
        runCatching { zipPicker.launch("*/*") }
            .onFailure { vm.reportError(noFilePicker) }
    }
    val pickIcon: () -> Unit = {
        runCatching { iconPicker.launch("image/*") }
            .onFailure { vm.reportError(noImagePicker) }
    }
    val pickPluginZip: () -> Unit = {
        runCatching { pluginPicker.launch("*/*") }
            .onFailure { vm.reportError(noFilePicker) }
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
            .onFailure { vm.reportProjectsError(noFilePicker) }
    }
    val pickExport: (SavedProject) -> Unit = { project ->
        exportTarget = project
        val suggested = project.request.packageId
            .filter { it.isLetterOrDigit() || it == '.' || it == '-' || it == '_' }
            .ifEmpty { "project" } + ".webify-proj"
        runCatching { exportBundle.launch(suggested) }
            .onFailure {
                exportTarget = null
                vm.reportProjectsError(noSavePicker)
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
            item(key = "header") { BrandHeader(vm) }
            item(key = "tabs") {
                Spacer(Modifier.height(18.dp))
                PillSegmented(
                    options = BuilderTab.entries.map { tab ->
                        tab to stringResource(tab.labelRes)
                    },
                    selected = vm.tab,
                    onSelect = vm::selectTab,
                    modifier = Modifier.fillMaxWidth(),
                    contentDescription = stringResource(R.string.tabs_content_description),
                )
            }

            when (vm.tab) {
              BuilderTab.BUILD -> {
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
                item(key = "build-mode") {
                    Spacer(Modifier.height(28.dp))
                    BuildModeSection(vm)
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
              }

              BuilderTab.PROJECTS -> {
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
                                stringResource(R.string.projects_loading),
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
                                stringResource(R.string.projects_empty_eyebrow),
                                style = MaterialTheme.typography.labelSmall,
                                color = colors.onSurfaceVariant,
                            )
                            Spacer(Modifier.height(6.dp))
                            Text(
                                stringResource(R.string.projects_empty_body),
                                style = MaterialTheme.typography.bodyMedium,
                                color = colors.onSurface,
                            )
                        }
                    }
                } else {
                    item(key = "projects-label") {
                        Spacer(Modifier.height(22.dp))
                        SectionLabel(stringResource(R.string.projects_saved_label))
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
                        text = stringResource(R.string.projects_storage_note, vm.outputDir),
                        style = MaterialTheme.typography.bodySmall,
                        color = colors.onSurfaceVariant,
                        modifier = Modifier.padding(horizontal = 6.dp),
                    )
                }
              }

              BuilderTab.THEMES -> {
                item(key = "themes-tab") {
                    ThemesTab(vm)
                }
              }

              BuilderTab.PLUGINS -> {
                item(key = "plugins-tab") {
                    PluginsTab(vm, pickPluginZip)
                }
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

    vm.themeRestartId?.let { themeId ->
        val theme = AppThemeStore.findById(themeId) ?: AppThemeStore.defaultTheme
        AlertDialog(
            onDismissRequest = { vm.dismissThemeRestart() },
            title = {
                Text(
                    stringResource(R.string.theme_restart_title),
                    style = MaterialTheme.typography.headlineSmall,
                    color = colors.onSurface,
                )
            },
            text = {
                Text(
                    stringResource(R.string.theme_restart_body, stringResource(theme.nameRes)),
                    style = MaterialTheme.typography.bodyMedium,
                    color = colors.onSurfaceVariant,
                )
            },
            confirmButton = {
                WPillButton(
                    text = stringResource(R.string.theme_restart_now),
                    filled = true,
                    onClick = { vm.restartForTheme() },
                )
            },
            dismissButton = {
                WPillButton(
                    text = stringResource(R.string.theme_restart_later),
                    onClick = { vm.dismissThemeRestart() },
                )
            },
            containerColor = colors.surfaceContainerHigh,
        )
    }

    pendingDelete?.let { project ->
        AlertDialog(
            onDismissRequest = { pendingDelete = null },
            title = {
                Text(
                    stringResource(R.string.delete_dialog_title),
                    style = MaterialTheme.typography.headlineSmall,
                    color = colors.onSurface,
                )
            },
            text = {
                Text(
                    stringResource(R.string.delete_dialog_body, project.request.appName),
                    style = MaterialTheme.typography.bodyMedium,
                    color = colors.onSurfaceVariant,
                )
            },
            confirmButton = {
                WPillButton(
                    text = stringResource(R.string.action_delete),
                    filled = true,
                    onClick = {
                        vm.deleteProject(project)
                        pendingDelete = null
                    },
                )
            },
            dismissButton = {
                WPillButton(text = stringResource(R.string.action_cancel), onClick = { pendingDelete = null })
            },
            containerColor = colors.surfaceContainerHigh,
        )
    }
}

@Composable
private fun BrandHeader(vm: WebifyViewModel) {
    val colors = WTheme.colors
    val context = LocalContext.current
    val version = vm.coreVersion
    var showSettings by remember { mutableStateOf(false) }
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        WebifyMark(modifier = Modifier.size(44.dp))
        Spacer(Modifier.width(12.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text("WEBIFY", style = MaterialTheme.typography.labelMedium, color = colors.onSurfaceVariant)
            Text(
                stringResource(R.string.brand_tagline),
                style = MaterialTheme.typography.titleSmall,
                color = colors.onSurface,
            )
        }
        Text(
            text = stringResource(R.string.core_chip, version),
            style = MaterialTheme.typography.labelSmall,
            color = colors.onSurfaceVariant,
        )
        Spacer(Modifier.width(4.dp))
        IconButton(
            onClick = { showSettings = true },
            modifier = Modifier.size(40.dp),
        ) {
            Icon(
                imageVector = Icons.Filled.Settings,
                contentDescription = stringResource(R.string.action_settings),
                tint = colors.onSurfaceVariant,
                modifier = Modifier.size(22.dp),
            )
        }
    }

    if (showSettings) {
        SettingsDialog(
            vm = vm,
            current = AppLocale.selected(context),
            onDismiss = { showSettings = false },
            onLanguageSelected = { choice ->
                showSettings = false
                if (choice != AppLocale.selected(context)) {
                    AppLocale.set(context, choice)
                    context.findActivity()?.recreate()
                }
            },
        )
    }
}

/** Диалог настроек: язык интерфейса и режим сборки исходных проектов. */
@Composable
private fun SettingsDialog(
    vm: WebifyViewModel,
    current: String,
    onDismiss: () -> Unit,
    onLanguageSelected: (String) -> Unit,
) {
    val colors = WTheme.colors
    val options = listOf(
        AppLocale.SYSTEM to stringResource(R.string.language_system),
        AppLocale.ENGLISH to stringResource(R.string.language_english),
        AppLocale.RUSSIAN to stringResource(R.string.language_russian),
        AppLocale.UKRAINIAN to stringResource(R.string.language_ukrainian),
        AppLocale.KAZAKH to stringResource(R.string.language_kazakh),
        AppLocale.SPANISH to stringResource(R.string.language_spanish),
    )
    AlertDialog(
        onDismissRequest = onDismiss,
        title = {
            Text(
                text = stringResource(R.string.settings_title),
                style = MaterialTheme.typography.headlineSmall,
                color = colors.onSurface,
            )
        },
        text = {
            Column(
                modifier = Modifier
                    .heightIn(max = 440.dp)
                    .verticalScroll(rememberScrollState()),
            ) {
                Text(
                    text = stringResource(R.string.settings_language),
                    style = MaterialTheme.typography.labelMedium,
                    color = colors.onSurfaceVariant,
                    modifier = Modifier.padding(bottom = 8.dp),
                )
                options.forEach { (value, label) ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(14.dp))
                            .selectable(
                                selected = current == value,
                                role = Role.RadioButton,
                                onClick = { onLanguageSelected(value) },
                            )
                            .padding(horizontal = 8.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        RadioButton(
                            selected = current == value,
                            onClick = null,
                        )
                        Spacer(Modifier.width(12.dp))
                        Text(
                            text = label,
                            style = MaterialTheme.typography.bodyLarge,
                            color = colors.onSurface,
                        )
                    }
                }
                Spacer(Modifier.height(10.dp))
                Text(
                    text = stringResource(R.string.settings_build_mode),
                    style = MaterialTheme.typography.labelMedium,
                    color = colors.onSurfaceVariant,
                    modifier = Modifier.padding(bottom = 4.dp),
                )
                BuildModeOption.entries.forEach { option ->
                    val selected = vm.form.buildMode == option
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(14.dp))
                            .selectable(
                                selected = selected,
                                role = Role.RadioButton,
                                onClick = { vm.setBuildMode(option) },
                            )
                            .padding(horizontal = 8.dp, vertical = 8.dp),
                    ) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            RadioButton(
                                selected = selected,
                                onClick = null,
                            )
                            Spacer(Modifier.width(12.dp))
                            Text(
                                text = stringResource(option.labelRes),
                                style = MaterialTheme.typography.bodyLarge,
                                color = colors.onSurface,
                            )
                        }
                        Text(
                            text = stringResource(
                                if (option == BuildModeOption.RUST_OFFLINE) {
                                    R.string.build_mode_rust_desc
                                } else {
                                    R.string.build_mode_babel_desc
                                }
                            ),
                            style = MaterialTheme.typography.bodySmall,
                            color = colors.onSurfaceVariant,
                            modifier = Modifier.padding(start = 52.dp, end = 4.dp, bottom = 4.dp),
                        )
                    }
                }
            }
        },
        confirmButton = {
            WPillButton(
                text = stringResource(R.string.action_done),
                filled = true,
                onClick = onDismiss,
            )
        },
        containerColor = colors.surfaceContainerHigh,
    )
}

/** Один герой на экран: живой предпросмотр будущего приложения. */
@Composable
private fun HeroPreview(form: FormState, icon: ImageBitmap?) {
    val colors = WTheme.colors
    val packagePreview = if (form.packageId.trim().isEmpty()) {
        sanitizePackagePreview("", form.appName) + ".xxxxxx"
    } else {
        sanitizePackagePreview(form.packageId, form.appName)
    }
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
                    stringResource(R.string.hero_eyebrow),
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.onPrimaryContainer.copy(alpha = 0.78f),
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    text = form.appName.trim().ifEmpty { stringResource(R.string.untitled) },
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
                stringResource(R.string.platforms_not_selected),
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
                stringResource(R.string.building_title),
                style = MaterialTheme.typography.headlineSmall,
                color = colors.onSurface,
                textAlign = TextAlign.Center,
            )
            Spacer(Modifier.height(6.dp))
            Text(
                text = stage.ifBlank { stringResource(R.string.building_preparing) },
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
                    stringResource(R.string.update_mode_label),
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.onSecondaryContainer.copy(alpha = 0.78f),
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    text = stringResource(
                        R.string.update_banner_title,
                        prepared.packageId,
                        shownVersion,
                        prepared.versionCode.toString(),
                    ),
                    style = MaterialTheme.typography.titleMedium,
                    color = colors.onSecondaryContainer,
                    modifier = Modifier.semantics { heading() },
                )
                Spacer(Modifier.height(6.dp))
                Text(
                    text = if (hasKey) {
                        stringResource(R.string.update_banner_key_saved)
                    } else {
                        stringResource(R.string.update_banner_key_missing)
                    },
                    style = MaterialTheme.typography.bodySmall,
                    color = colors.onSecondaryContainer.copy(alpha = 0.86f),
                )
            }
        }
        Spacer(Modifier.height(12.dp))
        WPillButton(
            text = stringResource(R.string.update_exit),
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
            stringResource(R.string.projects_hero_eyebrow),
            style = MaterialTheme.typography.labelSmall,
            color = colors.onPrimaryContainer.copy(alpha = 0.78f),
        )
        Spacer(Modifier.height(6.dp))
        Text(
            stringResource(R.string.projects_title),
            style = MaterialTheme.typography.headlineMedium,
            color = colors.onPrimaryContainer,
            modifier = Modifier.semantics { heading() },
        )
        Spacer(Modifier.height(10.dp))
        Text(
            stringResource(R.string.projects_intro),
            style = MaterialTheme.typography.bodyMedium,
            color = colors.onPrimaryContainer.copy(alpha = 0.9f),
        )
        Spacer(Modifier.height(16.dp))
        WPillButton(
            text = stringResource(R.string.action_import_bundle),
            onClick = onImport,
            modifier = Modifier.fillMaxWidth(),
            enabled = !vm.building,
            leading = { Icon(Icons.Filled.Add, contentDescription = null, modifier = Modifier.size(18.dp)) },
        )
        Spacer(Modifier.height(8.dp))
        WPillButton(
            text = if (vm.projectsLoading) stringResource(R.string.projects_refreshing)
            else stringResource(R.string.action_refresh_list),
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
                    text = request.appName.trim().ifEmpty { stringResource(R.string.untitled) },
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
            text = if (saved.hasSigningKey) stringResource(R.string.key_saved) else stringResource(R.string.key_missing),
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
                stringResource(R.string.project_in_update_mode),
                style = MaterialTheme.typography.bodySmall,
                color = colors.primary,
            )
        }
        Spacer(Modifier.height(14.dp))
        WPillButton(
            text = stringResource(R.string.action_update),
            onClick = onUpdate,
            filled = true,
            enabled = !busy,
            modifier = Modifier.fillMaxWidth(),
            leading = { Icon(Icons.Filled.Refresh, contentDescription = null, modifier = Modifier.size(18.dp)) },
        )
        Spacer(Modifier.height(8.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
            WPillButton(
                text = stringResource(R.string.action_export),
                onClick = onExport,
                enabled = !busy,
                modifier = Modifier.weight(1f),
                leading = { Icon(Icons.Filled.Share, contentDescription = null, modifier = Modifier.size(18.dp)) },
            )
            WPillButton(
                text = stringResource(R.string.action_delete),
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
        SimpleDateFormat("d MMM yyyy, HH:mm", Locale.getDefault())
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
        SectionLabel(stringResource(R.string.section_source))
        PillSegmented(
            options = listOf(
                SourceType.URL to "URL",
                SourceType.HTML to "HTML",
                SourceType.ZIP to "ZIP",
            ),
            selected = form.sourceType,
            onSelect = { type -> vm.update { it.copy(sourceType = type) } },
            modifier = Modifier.fillMaxWidth(),
            contentDescription = stringResource(R.string.source_type_cd),
        )
        Spacer(Modifier.height(10.dp))
        TonalCard {
            when (form.sourceType) {
                SourceType.URL -> {
                    WTextField(
                        value = form.url,
                        onValueChange = { value -> vm.update { it.copy(url = value) } },
                        label = stringResource(R.string.field_url),
                        placeholder = "https://example.com",
                        supporting = stringResource(R.string.field_url_help),
                        keyboardType = KeyboardType.Uri,
                        imeAction = ImeAction.Go,
                    )
                }

                SourceType.HTML -> {
                    PillSegmented(
                        options = listOf(
                            HtmlMode.TEXT to stringResource(HtmlMode.TEXT.labelRes),
                            HtmlMode.FILE to stringResource(HtmlMode.FILE.labelRes),
                        ),
                        selected = form.htmlMode,
                        onSelect = { mode -> vm.update { it.copy(htmlMode = mode) } },
                        modifier = Modifier.fillMaxWidth(),
                        contentDescription = stringResource(R.string.html_mode_cd),
                    )
                    Spacer(Modifier.height(14.dp))
                    if (form.htmlMode == HtmlMode.TEXT) {
                        WTextField(
                            value = form.htmlText,
                            onValueChange = { value -> vm.update { it.copy(htmlText = value) } },
                            label = stringResource(R.string.field_html_label),
                            placeholder = "<!DOCTYPE html>\n<html>…</html>",
                            supporting = stringResource(R.string.field_html_help),
                            singleLine = false,
                            minLines = 4,
                            maxLines = 8,
                            keyboardType = KeyboardType.Text,
                            imeAction = ImeAction.Default,
                        )
                    } else {
                        FilePickRow(
                            badge = "HTML",
                            title = form.htmlFileName ?: stringResource(R.string.file_not_chosen),
                            supporting = if (form.htmlFileName != null) {
                                stringResource(R.string.html_file_chosen_help)
                            } else {
                                stringResource(R.string.html_file_help)
                            },
                            actionLabel = if (form.htmlFileName != null) stringResource(R.string.action_replace)
                            else stringResource(R.string.action_choose_file),
                            onAction = pickHtml,
                            onClear = if (form.htmlFileName != null) vm::clearHtmlFile else null,
                        )
                    }
                }

                SourceType.ZIP -> {
                    FilePickRow(
                        badge = "ZIP",
                        title = form.zipFileName ?: stringResource(R.string.archive_not_chosen),
                        supporting = if (form.zipFileName != null) {
                            stringResource(R.string.zip_file_chosen_help)
                        } else {
                            stringResource(R.string.zip_file_help)
                        },
                        actionLabel = if (form.zipFileName != null) stringResource(R.string.action_replace)
                        else stringResource(R.string.action_choose_zip),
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
        SectionLabel(stringResource(R.string.section_app))
        TonalCard {
            WTextField(
                value = form.appName,
                onValueChange = { value -> vm.update { it.copy(appName = value) } },
                label = stringResource(R.string.field_name),
                placeholder = stringResource(R.string.default_app_name),
                supporting = stringResource(R.string.field_name_help),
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
                placeholder = previewPackageId(form.appName) + ".xxxxxx",
                supporting = if (packageLocked) {
                    stringResource(R.string.package_locked)
                } else {
                    stringResource(R.string.package_help)
                },
                supportingColor = if (packageLocked) colors.primary else null,
                keyboardType = KeyboardType.Uri,
                imeAction = ImeAction.Next,
                enabled = !packageLocked,
                trailingIcon = if (packageLocked) {
                    {
                        Icon(
                            imageVector = Icons.Filled.Lock,
                            contentDescription = stringResource(R.string.package_locked),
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
                    label = stringResource(R.string.field_version),
                    placeholder = "1.0.0",
                    modifier = Modifier.weight(1f),
                    imeAction = ImeAction.Next,
                )
                WTextField(
                    value = form.versionCode,
                    onValueChange = { value ->
                        vm.update { it.copy(versionCode = value.filter(Char::isDigit).take(10)) }
                    },
                    label = stringResource(R.string.field_version_code),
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
                        text = form.iconName ?: stringResource(R.string.icon_default),
                        style = MaterialTheme.typography.titleSmall,
                        color = colors.onSurface,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Spacer(Modifier.height(2.dp))
                    Text(
                        text = if (form.iconName != null) {
                            stringResource(R.string.icon_formats_short)
                        } else {
                            stringResource(R.string.icon_default_help)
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
                    text = if (form.iconName != null) stringResource(R.string.action_replace)
                    else stringResource(R.string.action_choose_icon),
                    onClick = pickIcon,
                    leading = { Icon(Icons.Filled.Add, contentDescription = null, modifier = Modifier.size(18.dp)) },
                )
                if (form.iconName != null) {
                    WPillButton(text = stringResource(R.string.action_remove), onClick = vm::removeIcon)
                }
            }
        }
    }
}

@Composable
private fun BuildModeSection(vm: WebifyViewModel) {
    val colors = WTheme.colors
    val form = vm.form
    Column {
        SectionLabel(stringResource(R.string.section_build_mode))
        PillSegmented(
            options = BuildModeOption.entries.map { option ->
                option to stringResource(option.labelRes)
            },
            selected = form.buildMode,
            onSelect = vm::setBuildMode,
            modifier = Modifier.fillMaxWidth(),
            contentDescription = stringResource(R.string.section_build_mode),
        )
        Spacer(Modifier.height(10.dp))
        TonalCard {
            Text(
                text = stringResource(
                    if (form.buildMode == BuildModeOption.RUST_OFFLINE) {
                        R.string.build_mode_rust_desc
                    } else {
                        R.string.build_mode_babel_desc
                    }
                ),
                style = MaterialTheme.typography.bodyMedium,
                color = colors.onSurface,
            )
            Spacer(Modifier.height(8.dp))
            Text(
                text = stringResource(R.string.build_mode_help),
                style = MaterialTheme.typography.bodySmall,
                color = colors.onSurfaceVariant,
            )
        }
    }
}

@Composable
private fun PlatformsSection(vm: WebifyViewModel) {
    val form = vm.form
    Column {
        SectionLabel(stringResource(R.string.section_platforms))
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            PlatformRow(listOf(Platform.ANDROID, Platform.WINDOWS), form, vm)
            PlatformRow(listOf(Platform.LINUX, Platform.MAC_OS), form, vm)
        }
        Text(
            text = stringResource(R.string.platforms_note),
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
        SectionLabel(stringResource(R.string.section_behavior))
        Column(modifier = Modifier.padding(bottom = 14.dp)) {
            Text(
                stringResource(R.string.field_orientation),
                style = MaterialTheme.typography.titleSmall,
                color = colors.onSurface,
                modifier = Modifier.padding(start = 6.dp, bottom = 8.dp),
            )
            PillSegmented(
                options = listOf(
                    "auto" to stringResource(R.string.orient_auto),
                    "portrait" to stringResource(R.string.orient_portrait),
                    "landscape" to stringResource(R.string.orient_landscape),
                ),
                selected = form.orientation,
                onSelect = { value -> vm.update { state -> state.copy(orientation = value) } },
                modifier = Modifier.fillMaxWidth(),
                contentDescription = stringResource(R.string.field_orientation),
            )
            Text(
                stringResource(R.string.orient_help),
                style = MaterialTheme.typography.bodySmall,
                color = colors.onSurfaceVariant,
                modifier = Modifier.padding(start = 6.dp, top = 6.dp),
            )
        }
        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
            val count = 4
            ToggleRow(
                title = stringResource(R.string.fullscreen_title),
                supporting = stringResource(R.string.fullscreen_help),
                checked = form.fullscreen,
                onCheckedChange = { value -> vm.update { state -> state.copy(fullscreen = value) } },
                modifier = Modifier.grouped(0, count, colors.surfaceContainerLow),
            )
            ToggleRow(
                title = stringResource(R.string.zoom_title),
                supporting = stringResource(R.string.zoom_help),
                checked = form.allowZoom,
                onCheckedChange = { value -> vm.update { state -> state.copy(allowZoom = value) } },
                modifier = Modifier.grouped(1, count, colors.surfaceContainerLow),
            )
            ToggleRow(
                title = stringResource(R.string.pull_refresh_title),
                supporting = stringResource(R.string.pull_refresh_help),
                checked = form.pullToRefresh,
                onCheckedChange = { value -> vm.update { state -> state.copy(pullToRefresh = value) } },
                modifier = Modifier.grouped(2, count, colors.surfaceContainerLow),
            )
            ToggleRow(
                title = stringResource(R.string.devtools_title),
                supporting = stringResource(R.string.devtools_help),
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
        SectionLabel(stringResource(R.string.section_access))
        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
            val count = 5
            ToggleRow(
                title = stringResource(R.string.camera_title),
                supporting = stringResource(R.string.camera_help),
                checked = form.camera,
                onCheckedChange = { value -> vm.update { state -> state.copy(camera = value) } },
                modifier = Modifier.grouped(0, count, colors.surfaceContainerLow),
            )
            ToggleRow(
                title = stringResource(R.string.mic_title),
                supporting = stringResource(R.string.mic_help),
                checked = form.microphone,
                onCheckedChange = { value -> vm.update { state -> state.copy(microphone = value) } },
                modifier = Modifier.grouped(1, count, colors.surfaceContainerLow),
            )
            ToggleRow(
                title = stringResource(R.string.geo_title),
                supporting = stringResource(R.string.geo_help),
                checked = form.geolocation,
                onCheckedChange = { value -> vm.update { state -> state.copy(geolocation = value) } },
                modifier = Modifier.grouped(2, count, colors.surfaceContainerLow),
            )
            ToggleRow(
                title = stringResource(R.string.notif_title),
                supporting = stringResource(R.string.notif_help),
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
                    label = stringResource(R.string.pin_label),
                    placeholder = stringResource(R.string.pin_placeholder),
                    supporting = stringResource(R.string.pin_help),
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
        SectionLabel(stringResource(R.string.section_updates))
        TonalCard {
            WTextField(
                value = form.updateUrl,
                onValueChange = { value -> vm.update { it.copy(updateUrl = value) } },
                label = stringResource(R.string.field_update_url),
                placeholder = "https://example.com/webify-update.json",
                supporting = stringResource(R.string.update_url_help),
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
    val noFolderPicker = stringResource(R.string.err_no_folder_picker)
    val pickFolder: () -> Unit = {
        runCatching { folderPicker.launch(null) }
            .onFailure { vm.reportError(noFolderPicker) }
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
                text = stringResource(R.string.core_not_loaded),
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
                    text = stringResource(R.string.templates_missing, missing.joinToString(", ")),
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
                stringResource(R.string.save_location_label),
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
                    stringResource(R.string.save_location_help),
                    style = MaterialTheme.typography.bodySmall,
                    color = colors.onSurfaceVariant,
                )
            }
            Spacer(Modifier.height(10.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                WPillButton(
                    text = if (vm.saveTreeUri != null) stringResource(R.string.action_change_folder)
                    else stringResource(R.string.action_choose_folder),
                    onClick = pickFolder,
                )
                if (vm.saveTreeUri != null) {
                    WPillButton(text = stringResource(R.string.action_reset), onClick = vm::resetSaveLocation)
                }
            }
        }

        val updating = vm.updateTarget != null
        WPrimaryButton(
            text = when {
                vm.building -> stringResource(R.string.build_in_progress)
                updating -> stringResource(R.string.build_update)
                else -> stringResource(R.string.build_app)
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
                text = stringResource(R.string.build_update_note),
                style = MaterialTheme.typography.bodySmall,
                color = colors.onSurfaceVariant,
                modifier = Modifier.padding(horizontal = 6.dp),
            )
        }
        Spacer(Modifier.height(10.dp))
        Text(
            text = stringResource(R.string.service_copy, vm.outputDir),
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
            stringResource(R.string.footer_note),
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
    val pathCopied = stringResource(R.string.path_copied_toast)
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
                            contentDescription = stringResource(R.string.back_to_form_cd),
                            tint = colors.onSurface,
                        )
                    }
                    Spacer(Modifier.width(12.dp))
                    Text(
                        text = stringResource(R.string.result_eyebrow),
                        style = MaterialTheme.typography.labelMedium,
                        color = colors.onSurfaceVariant,
                        modifier = Modifier.weight(1f),
                    )
                    Text(
                        text = stringResource(R.string.core_chip, vm.coreVersion),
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
                            stringResource(R.string.result_empty),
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
                    SectionLabel(stringResource(R.string.section_artifacts))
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
                            vm.notify(pathCopied)
                        },
                    )
                    Spacer(Modifier.height(10.dp))
                }

                if (report.warnings.isNotEmpty()) {
                    item(key = "warnings") {
                        Spacer(Modifier.height(14.dp))
                        SectionLabel(stringResource(R.string.section_warnings))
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
                    SectionLabel(stringResource(R.string.section_config))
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
                            text = if (configExpanded) stringResource(R.string.action_collapse)
                            else stringResource(R.string.action_show_full),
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
                    stringResource(R.string.result_done_eyebrow),
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.onPrimaryContainer.copy(alpha = 0.78f),
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    stringResource(R.string.result_done_title),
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
            stringResource(R.string.result_hint),
            style = MaterialTheme.typography.bodyMedium,
            color = colors.onPrimaryContainer.copy(alpha = 0.88f),
        )
        Spacer(Modifier.height(14.dp))
        Text(
            if (savedTo != null) stringResource(R.string.saved_to_chosen)
            else stringResource(R.string.result_folder),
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
                text = stringResource(R.string.service_copy_note, outputDir),
                style = MaterialTheme.typography.bodySmall,
                color = colors.onPrimaryContainer.copy(alpha = 0.8f),
            )
        }
        Spacer(Modifier.height(18.dp))
        WPrimaryButton(
            text = stringResource(R.string.action_build_again),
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
                    stringResource(R.string.update_ready_eyebrow),
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.onSecondaryContainer.copy(alpha = 0.78f),
                )
                Spacer(Modifier.height(2.dp))
                Text(
                    stringResource(R.string.install_over_old),
                    style = MaterialTheme.typography.titleMedium,
                    color = colors.onSecondaryContainer,
                )
            }
        }
        Spacer(Modifier.height(10.dp))
        Text(
            stringResource(R.string.install_update_note),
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
            text = stringResource(R.string.action_install_update),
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
                text = stringResource(R.string.app_folder_note),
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
                    text = stringResource(R.string.action_share),
                    onClick = onShare,
                    filled = true,
                    leading = { Icon(Icons.Filled.Share, contentDescription = null, modifier = Modifier.size(18.dp)) },
                )
            }
            WPillButton(
                text = if (isDirectory) stringResource(R.string.action_copy_path)
                else stringResource(R.string.action_path),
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
                WPillButton(text = stringResource(R.string.action_remove), onClick = onClear)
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
                contentDescription = stringResource(R.string.app_icon_cd),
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
 * регистре), иначе `org.<транслит имени без пробелов и знаков>`.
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
    return "org." + ident.take(32)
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

@Composable
fun pluralFiles(count: Int): String {
    val resources = LocalContext.current.resources
    val language = resources.configuration.locales[0].language
    val wordRes = if (language == "ru") {
        val mod10 = count % 10
        val mod100 = count % 100
        when {
            mod10 == 1 && mod100 != 11 -> R.string.file_word_one
            mod10 in 2..4 && mod100 !in 12..14 -> R.string.file_word_few
            else -> R.string.file_word_many
        }
    } else {
        if (count == 1) R.string.file_word_one else R.string.file_word_many
    }
    return resources.getString(R.string.files_count, count, resources.getString(wordRes))
}

@Composable
fun formatBytes(bytes: ULong): String {
    val resources = LocalContext.current.resources
    val locale = resources.configuration.locales[0]
    val value = bytes.toDouble()
    return when {
        bytes >= 1_073_741_824UL ->
            String.format(locale, "%.2f %s", value / 1_073_741_824.0, resources.getString(R.string.unit_gb))
        bytes >= 1_048_576UL ->
            String.format(locale, "%.1f %s", value / 1_048_576.0, resources.getString(R.string.unit_mb))
        bytes >= 1024UL ->
            String.format(locale, "%.0f %s", value / 1024.0, resources.getString(R.string.unit_kb))
        else -> resources.getString(R.string.unit_bytes, bytes.toLong())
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
        onError(context.getString(R.string.share_file_missing, artifact.path))
        return
    }
    if (file.isDirectory) {
        onError(context.getString(R.string.share_folder_unsupported))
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
        val chooser = Intent.createChooser(
            send,
            context.getString(R.string.share_chooser_title, artifact.displayName),
        ).apply {
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        context.startActivity(chooser)
    }
    result
        .onSuccess {
            onError(null)
            onNotice(context.getString(R.string.share_opened))
        }
        .onFailure {
            onError(
                context.getString(
                    R.string.share_failed,
                    it.message ?: context.getString(R.string.unknown_error),
                )
            )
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
        onError(context.getString(R.string.install_update_missing, path))
        return
    }
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O &&
        !context.packageManager.canRequestPackageInstalls()
    ) {
        onError(null)
        onNotice(context.getString(R.string.install_unknown_sources))
        val settings = Intent(
            Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
            Uri.parse("package:${context.packageName}"),
        ).apply { addFlags(Intent.FLAG_ACTIVITY_NEW_TASK) }
        runCatching { context.startActivity(settings) }
            .onFailure {
                onError(
                    context.getString(
                        R.string.install_settings_failed,
                        it.message ?: context.getString(R.string.unknown_error),
                    )
                )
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
            onNotice(context.getString(R.string.install_opened))
        }
        .onFailure {
            onError(
                context.getString(
                    R.string.install_failed,
                    it.message ?: context.getString(R.string.unknown_error),
                )
            )
        }
}

private fun copyText(context: Context, text: String): Boolean {
    val manager = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
        ?: return false
    return runCatching {
        manager.setPrimaryClip(ClipData.newPlainText(context.getString(R.string.clipboard_label), text))
        true
    }.getOrDefault(false)
}


// =========================================================================
// Вкладка «Темы»: App Themes и иконка лаунчера
// =========================================================================

@Composable
private fun ThemesTab(vm: WebifyViewModel) {
    val colors = WTheme.colors
    val activeId = AppThemeRuntime.selectedId
    Column {
        Spacer(Modifier.height(18.dp))
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(28.dp))
                .background(colors.primaryContainer)
                .padding(20.dp),
        ) {
            Text(
                stringResource(R.string.themes_eyebrow),
                style = MaterialTheme.typography.labelSmall,
                color = colors.onPrimaryContainer.copy(alpha = 0.78f),
            )
            Spacer(Modifier.height(4.dp))
            Text(
                stringResource(R.string.themes_title),
                style = MaterialTheme.typography.headlineSmall,
                color = colors.onPrimaryContainer,
            )
            Spacer(Modifier.height(6.dp))
            Text(
                stringResource(R.string.themes_intro),
                style = MaterialTheme.typography.bodyMedium,
                color = colors.onPrimaryContainer.copy(alpha = 0.86f),
            )
        }
        Spacer(Modifier.height(16.dp))
        AppThemeStore.themes.forEach { theme ->
            val selected = activeId == theme.id
            val preview = theme.previewPalette()
            val cardColor = if (selected) colors.secondaryContainer else colors.surfaceContainerLow
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(26.dp))
                    .background(cardColor)
                    .padding(16.dp),
            ) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Image(
                        painter = painterResource(theme.iconRes),
                        contentDescription = stringResource(R.string.theme_icon_cd),
                        contentScale = ContentScale.Crop,
                        modifier = Modifier
                            .size(56.dp)
                            .clip(RoundedCornerShape(16.dp)),
                    )
                    Spacer(Modifier.width(14.dp))
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = stringResource(theme.nameRes),
                            style = MaterialTheme.typography.titleMedium,
                            color = if (selected) colors.onSecondaryContainer else colors.onSurface,
                        )
                        Spacer(Modifier.height(2.dp))
                        Text(
                            text = stringResource(theme.descriptionRes),
                            style = MaterialTheme.typography.bodySmall,
                            color = if (selected) {
                                colors.onSecondaryContainer.copy(alpha = 0.82f)
                            } else {
                                colors.onSurfaceVariant
                            },
                        )
                    }
                }
                Spacer(Modifier.height(12.dp))
                Row(verticalAlignment = Alignment.CenterVertically) {
                    ThemeSwatch(preview.surface, preview.primary, preview.highlight, preview.onSurface)
                    if (theme.id == "fox") {
                        Spacer(Modifier.width(10.dp))
                        Text(
                            text = "FOX // GLITCH",
                            style = MaterialTheme.typography.labelSmall,
                            color = preview.highlight,
                        )
                    }
                    Spacer(Modifier.weight(1f))
                    WPillButton(
                        text = if (selected) {
                            stringResource(R.string.theme_active)
                        } else {
                            stringResource(R.string.theme_apply)
                        },
                        filled = !selected,
                        enabled = !selected,
                        onClick = { vm.selectAppTheme(theme.id) },
                    )
                }
            }
            Spacer(Modifier.height(10.dp))
        }
        Spacer(Modifier.height(6.dp))
        Text(
            text = stringResource(R.string.themes_restart_note),
            style = MaterialTheme.typography.bodySmall,
            color = colors.onSurfaceVariant,
            modifier = Modifier.padding(horizontal = 6.dp),
        )
    }
}

@Composable
private fun ThemeSwatch(surface: Color, primary: Color, highlight: Color, onSurface: Color) {
    Row(
        modifier = Modifier
            .clip(CircleShape)
            .background(surface)
            .padding(4.dp),
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        listOf(primary, highlight, onSurface).forEach { color ->
            Box(
                modifier = Modifier
                    .size(14.dp)
                    .clip(CircleShape)
                    .background(color),
            )
        }
    }
}

// =========================================================================
// Вкладка «Плагины»: встроенные и пользовательские плагины
// =========================================================================

@Composable
private fun PluginsTab(vm: WebifyViewModel, pickPluginZip: () -> Unit) {
    val colors = WTheme.colors
    Column {
        Spacer(Modifier.height(18.dp))
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(28.dp))
                .background(colors.primaryContainer)
                .padding(20.dp),
        ) {
            Text(
                stringResource(R.string.plugins_eyebrow),
                style = MaterialTheme.typography.labelSmall,
                color = colors.onPrimaryContainer.copy(alpha = 0.78f),
            )
            Spacer(Modifier.height(4.dp))
            Text(
                stringResource(R.string.plugins_title),
                style = MaterialTheme.typography.headlineSmall,
                color = colors.onPrimaryContainer,
            )
            Spacer(Modifier.height(6.dp))
            Text(
                stringResource(R.string.plugins_intro),
                style = MaterialTheme.typography.bodyMedium,
                color = colors.onPrimaryContainer.copy(alpha = 0.86f),
            )
        }
        Spacer(Modifier.height(14.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            WPillButton(
                text = if (vm.pluginsInstalling) {
                    stringResource(R.string.plugins_installing)
                } else {
                    stringResource(R.string.plugins_install)
                },
                filled = true,
                enabled = !vm.pluginsInstalling,
                onClick = pickPluginZip,
                leading = {
                    Icon(
                        imageVector = Icons.Filled.Add,
                        contentDescription = null,
                        modifier = Modifier.size(18.dp),
                    )
                },
            )
            WPillButton(
                text = stringResource(R.string.plugins_refresh),
                enabled = !vm.pluginsLoading,
                onClick = { vm.refreshPlugins() },
                leading = {
                    Icon(
                        imageVector = Icons.Filled.Refresh,
                        contentDescription = null,
                        modifier = Modifier.size(18.dp),
                    )
                },
            )
        }
        Spacer(Modifier.height(12.dp))
        vm.pluginsError?.let { message ->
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
        vm.pluginsNotice?.let { message ->
            NoticeCard(
                text = message,
                container = colors.secondaryContainer,
                content = colors.onSecondaryContainer,
                icon = {
                    Icon(
                        imageVector = Icons.Filled.Check,
                        contentDescription = null,
                        tint = colors.primary,
                        modifier = Modifier.size(20.dp),
                    )
                },
            )
            Spacer(Modifier.height(10.dp))
        }
        when {
            vm.pluginsLoading && vm.plugins.isEmpty() -> {
                TonalCard {
                    Text(
                        stringResource(R.string.plugins_loading),
                        style = MaterialTheme.typography.bodyMedium,
                        color = colors.onSurfaceVariant,
                    )
                }
            }

            vm.plugins.isEmpty() -> {
                TonalCard {
                    Text(
                        stringResource(R.string.plugins_empty_eyebrow),
                        style = MaterialTheme.typography.labelSmall,
                        color = colors.onSurfaceVariant,
                    )
                    Spacer(Modifier.height(6.dp))
                    Text(
                        stringResource(R.string.plugins_empty),
                        style = MaterialTheme.typography.bodyMedium,
                        color = colors.onSurface,
                    )
                }
            }

            else -> {
                vm.plugins.forEach { plugin ->
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(26.dp))
                            .background(colors.surfaceContainerLow)
                            .padding(16.dp),
                    ) {
                        Row(verticalAlignment = Alignment.Top) {
                            Column(modifier = Modifier.weight(1f)) {
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    Text(
                                        text = plugin.name,
                                        style = MaterialTheme.typography.titleMedium,
                                        color = colors.onSurface,
                                    )
                                    if (plugin.builtin) {
                                        Spacer(Modifier.width(8.dp))
                                        Text(
                                            text = stringResource(R.string.plugins_builtin_badge),
                                            style = MaterialTheme.typography.labelSmall,
                                            color = colors.primary,
                                        )
                                    }
                                }
                                Text(
                                    text = plugin.id + " · " + plugin.version,
                                    style = MaterialTheme.typography.labelSmall,
                                    color = colors.onSurfaceVariant,
                                )
                                Spacer(Modifier.height(6.dp))
                                Text(
                                    text = plugin.description,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = colors.onSurfaceVariant,
                                )
                                if (plugin.author.isNotBlank()) {
                                    Spacer(Modifier.height(4.dp))
                                    Text(
                                        text = stringResource(R.string.plugins_author, plugin.author),
                                        style = MaterialTheme.typography.labelSmall,
                                        color = colors.onSurfaceVariant,
                                    )
                                }
                            }
                            Spacer(Modifier.width(12.dp))
                            Switch(
                                checked = plugin.enabled,
                                onCheckedChange = { checked ->
                                    vm.setPluginEnabled(plugin.id, checked)
                                },
                                enabled = !vm.pluginsLoading,
                            )
                        }
                        if (!plugin.builtin) {
                            Spacer(Modifier.height(10.dp))
                            WPillButton(
                                text = stringResource(R.string.plugins_remove),
                                onClick = { vm.removePlugin(plugin.id) },
                                leading = {
                                    Icon(
                                        imageVector = Icons.Filled.Delete,
                                        contentDescription = null,
                                        modifier = Modifier.size(18.dp),
                                    )
                                },
                            )
                        }
                    }
                    Spacer(Modifier.height(10.dp))
                }
            }
        }
        Spacer(Modifier.height(4.dp))
        Text(
            text = stringResource(R.string.plugins_note, vm.outputDir),
            style = MaterialTheme.typography.bodySmall,
            color = colors.onSurfaceVariant,
            modifier = Modifier.padding(horizontal = 6.dp),
        )
    }
}
