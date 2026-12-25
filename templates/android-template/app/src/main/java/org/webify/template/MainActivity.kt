package org.webify.template

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.app.DownloadManager
import android.content.Context
import android.content.Intent
import android.content.pm.ActivityInfo
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.util.Log
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.webkit.CookieManager
import android.webkit.DownloadListener
import android.webkit.GeolocationPermissions
import android.webkit.MimeTypeMap
import android.webkit.PermissionRequest
import android.webkit.URLUtil
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import android.widget.ProgressBar
import android.widget.Toast
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.swiperefreshlayout.widget.SwipeRefreshLayout
import androidx.webkit.WebViewAssetLoader
import java.io.IOException

/**
 * Универсальный раннер Webify для Android.
 *
 * Он ничего не знает о конкретном сайте: при запуске читает
 * assets/app_config.json и assets/www/ (которые webify-core внедряет в
 * base_template.apk), после чего:
 *   • в режиме URL открывает внешний сайт;
 *   • в локальном режиме отдаёт assets/www/ через WebViewAssetLoader по
 *     виртуальному HTTPS-домену https://appassets.androidplatform.net/...
 *     (поэтому fetch/WASM/ES-модули работают без CORS-ошибок);
 *   • применяет цвета, зум, Pull-to-Refresh, PIN-экран, разрешения
 *     (камера, микрофон, GPS, уведомления), файловый chooser, скачивания
 *     и открытие внешних ссылок в системном браузере.
 */
class MainActivity : Activity() {

    companion object {
        private const val TAG = "Webify"
        private const val REQ_WEB_PERMISSION = 2201
        private const val REQ_GEOLOCATION = 2202
        private const val REQ_NOTIFICATIONS = 2203
        private const val REQ_LEGACY_STORAGE = 2204
        private const val REQ_FILE_CHOOSER = 3301
    }

    private lateinit var cfg: AppConfig
    private lateinit var root: FrameLayout
    private lateinit var swipe: SwipeRefreshLayout
    private lateinit var webView: WebView
    private lateinit var progressBar: ProgressBar
    private lateinit var pinLockView: PinLockView
    private lateinit var assetLoader: WebViewAssetLoader
    private lateinit var updater: Updater

    private var locked = false
    private var loadedOnce = false
    private var webPaused = false

    private var pendingFileCallback: ValueCallback<Array<Uri>>? = null
    private var pendingGeo: Pair<String, GeolocationPermissions.Callback>? = null
    private var pendingWebPermission: PermissionRequest? = null
    private var pendingWebResources: Array<String> = emptyArray()
    private var pendingWebRuntimePerms: Array<String> = emptyArray()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        cfg = AppConfig.load(this)

        applyWindowChrome()
        applyOrientation()

        root = FrameLayout(this).apply {
            setBackgroundColor(safeColor(cfg.backgroundColor, 0xFFF4FBF7.toInt()))
        }

        swipe = SwipeRefreshLayout(this).apply {
            setColorSchemeColors(safeColor(cfg.themeColor, 0xFF006A60.toInt()))
            setProgressBackgroundColorSchemeColor(Color.WHITE)
            isEnabled = cfg.pullToRefresh
            setOnRefreshListener { webView.reload() }
        }

        webView = WebView(this).also { configureWebView(it) }
        swipe.addView(
            webView,
            ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT
            )
        )
        root.addView(
            swipe,
            FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT,
                FrameLayout.LayoutParams.MATCH_PARENT
            )
        )

        progressBar = ProgressBar(
            this,
            null,
            android.R.attr.progressBarStyleHorizontal
        ).apply {
            max = 100
            progressTintList = android.content.res.ColorStateList.valueOf(
                safeColor(cfg.themeColor, 0xFF006A60.toInt())
            )
        }
        root.addView(
            progressBar,
            FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT,
                6
            ).apply { gravity = Gravity.TOP }
        )

        pinLockView = PinLockView(this)
        root.addView(
            pinLockView,
            FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT,
                FrameLayout.LayoutParams.MATCH_PARENT
            )
        )

        setContentView(root)
        handleStartupPermissions()

        // Проверка обновлений выключена, если update.url пуст.
        updater = Updater(this, cfg)
        updater.checkOnStart()

        if (cfg.pinCode.isNotEmpty()) {
            locked = true
            pinLockView.showFor(cfg.pinCode) {
                locked = false
                resumeWebIfNeeded()
                loadStartIfNeeded()
            }
        } else {
            loadStartIfNeeded()
        }
    }

    // ------------------------------------------------------------------
    // Window / config
    // ------------------------------------------------------------------
    @Suppress("DEPRECATION")
    private fun applyWindowChrome() {
        window.addFlags(WindowManager.LayoutParams.FLAG_DRAWS_SYSTEM_BAR_BACKGROUNDS)
        window.statusBarColor = safeColor(cfg.statusBarColor, 0xFF006A60.toInt())
        window.navigationBarColor = safeColor(cfg.navigationBarColor, 0xFF00382F.toInt())
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            window.isNavigationBarContrastEnforced = false
        }
        window.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE)

        // Бары тёмные (изумрудные), поэтому иконки статус-бара — светлые.
        window.decorView.systemUiVisibility = 0

        if (cfg.fullscreen) {
            WindowCompat.setDecorFitsSystemWindows(window, false)
            val controller = WindowCompat.getInsetsController(window, window.decorView)
            controller.systemBarsBehavior =
                WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            controller.hide(WindowInsetsCompat.Type.systemBars())
        }
    }

    private fun applyOrientation() {
        requestedOrientation = when (cfg.android.orientation.lowercase()) {
            "portrait" -> ActivityInfo.SCREEN_ORIENTATION_PORTRAIT
            "landscape" -> ActivityInfo.SCREEN_ORIENTATION_LANDSCAPE
            "sensor" -> ActivityInfo.SCREEN_ORIENTATION_FULL_SENSOR
            else -> ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
        }
    }

    // ------------------------------------------------------------------
    // WebView setup
    // ------------------------------------------------------------------
    @SuppressLint("SetJavaScriptEnabled")
    private fun configureWebView(view: WebView) {
        view.setBackgroundColor(safeColor(cfg.backgroundColor, 0xFFF4FBF7.toInt()))
        view.setLayerType(View.LAYER_TYPE_HARDWARE, null)

        // Куки и DOM Storage — многие современные сайты и AI Studio-экспорт
        // используют localStorage / IndexedDB / session cookies.
        CookieManager.getInstance().apply {
            setAcceptCookie(true)
            setAcceptThirdPartyCookies(view, true)
        }

        WebView.setWebContentsDebuggingEnabled(cfg.allowDevtools || (applicationInfo.flags and
            android.content.pm.ApplicationInfo.FLAG_DEBUGGABLE) != 0)

        view.settings.apply {
            javaScriptEnabled = true
            domStorageEnabled = true
            databaseEnabled = true
            javaScriptCanOpenWindowsAutomatically = true
            setSupportMultipleWindows(false)
            loadsImagesAutomatically = true
            useWideViewPort = true
            loadWithOverviewMode = true
            builtInZoomControls = cfg.allowZoom
            displayZoomControls = false
            setSupportZoom(cfg.allowZoom)
            mediaPlaybackRequiresUserGesture = false
            mixedContentMode = WebSettings.MIXED_CONTENT_COMPATIBILITY_MODE
            cacheMode = WebSettings.LOAD_DEFAULT
            allowFileAccess = false
            allowContentAccess = false
            // Только HTTPS-ассеты через WebViewAssetLoader; для внешних
            // http-сайтов в режиме URL разрешаем смешанный контент.
            if (cfg.isUrlMode) {
                mixedContentMode = WebSettings.MIXED_CONTENT_ALWAYS_ALLOW
            }
        }

        // Один виртуальный домен для локальных файлов:
        //   https://appassets.androidplatform.net/assets/www/index.html
        // Хендлер "/" обслуживает корневые пути (/app.js, /assets/app.js),
        // которые встречаются в проектах, экспортированных из Google AI Studio.
        assetLoader = WebViewAssetLoader.Builder()
            .setDomain(AppConfig.ASSET_DOMAIN)
            .addPathHandler("/assets/www/", WwwAssetsPathHandler(this))
            .addPathHandler("/", WwwAssetsPathHandler(this))
            .build()

        view.webViewClient = object : WebViewClient() {
            override fun shouldInterceptRequest(
                webView: WebView?,
                request: WebResourceRequest?
            ): WebResourceResponse? {
                val url = request?.url ?: return null
                return assetLoader.shouldInterceptRequest(url)
            }

            override fun shouldOverrideUrlLoading(
                webView: WebView?,
                request: WebResourceRequest?
            ): Boolean {
                val uri = request?.url ?: return false
                return handleNavigation(uri)
            }

            @Deprecated("Deprecated in Java")
            override fun shouldOverrideUrlLoading(webView: WebView?, url: String?): Boolean {
                val uri = url?.let { Uri.parse(it) } ?: return false
                return handleNavigation(uri)
            }

            override fun onPageStarted(webView: WebView?, url: String?, favicon: Bitmap?) {
                super.onPageStarted(webView, url, favicon)
                progressBar.visibility = View.VISIBLE
            }

            override fun onPageFinished(webView: WebView?, url: String?) {
                super.onPageFinished(webView, url)
                swipe.isRefreshing = false
                progressBar.visibility = View.GONE
            }

            override fun onReceivedError(
                webView: WebView?,
                request: WebResourceRequest?,
                error: WebResourceError?
            ) {
                super.onReceivedError(webView, request, error)
                if (request?.isForMainFrame != true) return
                val failed = request.url
                Log.w(TAG, "Ошибка загрузки ${failed}: ${error?.description}")
                // Для режима URL показываем локальную страницу с предложением
                // повторить попытку (webify-core кладёт её в www/index.html).
                if (cfg.isUrlMode && !isAssetUrl(failed)) {
                    swipe.isRefreshing = false
                    webView?.loadUrl(AppConfig.ASSET_BASE_URL + cfg.entry)
                }
            }
        }

        view.webChromeClient = object : WebChromeClient() {
            override fun onProgressChanged(webView: WebView?, newProgress: Int) {
                progressBar.progress = newProgress
                if (newProgress >= 100) {
                    progressBar.visibility = View.GONE
                } else if (progressBar.visibility != View.VISIBLE) {
                    progressBar.visibility = View.VISIBLE
                }
            }

            override fun onShowFileChooser(
                webView: WebView?,
                filePathCallback: ValueCallback<Array<Uri>>?,
                fileChooserParams: FileChooserParams?
            ): Boolean {
                pendingFileCallback?.onReceiveValue(null)
                pendingFileCallback = filePathCallback
                return try {
                    val intent = fileChooserParams?.createIntent()
                        ?: Intent(Intent.ACTION_GET_CONTENT).apply {
                            addCategory(Intent.CATEGORY_OPENABLE)
                            type = "*/*"
                        }
                    startActivityForResult(
                        Intent.createChooser(intent, "Выберите файл"),
                        REQ_FILE_CHOOSER
                    )
                    true
                } catch (e: Exception) {
                    Log.w(TAG, "Не удалось открыть chooser", e)
                    pendingFileCallback = null
                    filePathCallback?.onReceiveValue(null)
                    false
                }
            }

            override fun onGeolocationPermissionsShowPrompt(
                origin: String?,
                callback: GeolocationPermissions.Callback?
            ) {
                if (callback == null) return
                val safeOrigin = origin ?: ""
                if (!cfg.permissions.geolocation) {
                    callback.invoke(safeOrigin, false, false)
                    return
                }
                if (hasLocationPermission()) {
                    callback.invoke(safeOrigin, true, false)
                    return
                }
                pendingGeo?.let { (oldOrigin, oldCallback) ->
                    oldCallback.invoke(oldOrigin, false, false)
                }
                pendingGeo = safeOrigin to callback
                requestPermissions(
                    arrayOf(
                        Manifest.permission.ACCESS_FINE_LOCATION,
                        Manifest.permission.ACCESS_COARSE_LOCATION
                    ),
                    REQ_GEOLOCATION
                )
            }

            override fun onPermissionRequest(request: PermissionRequest?) {
                if (request == null) return
                val allowedResources = mutableListOf<String>()
                val neededRuntime = linkedSetOf<String>()

                for (resource in request.resources) {
                    when (resource) {
                        PermissionRequest.RESOURCE_VIDEO_CAPTURE -> {
                            if (cfg.permissions.camera) {
                                allowedResources += resource
                                neededRuntime += Manifest.permission.CAMERA
                            }
                        }
                        PermissionRequest.RESOURCE_AUDIO_CAPTURE -> {
                            if (cfg.permissions.microphone) {
                                allowedResources += resource
                                neededRuntime += Manifest.permission.RECORD_AUDIO
                            }
                        }
                        PermissionRequest.RESOURCE_PROTECTED_MEDIA_ID -> {
                            // DRM/EME (Widevine) не требует runtime-разрешения.
                            allowedResources += resource
                        }
                        else -> Unit // всё остальное запрещено настройками
                    }
                }

                if (allowedResources.isEmpty()) {
                    request.deny()
                    return
                }

                val missing = neededRuntime.filter {
                    checkSelfPermission(it) != PackageManager.PERMISSION_GRANTED
                }
                if (missing.isEmpty()) {
                    request.grant(allowedResources.toTypedArray())
                    return
                }

                pendingWebPermission?.deny()
                pendingWebPermission = request
                pendingWebResources = allowedResources.toTypedArray()
                pendingWebRuntimePerms = neededRuntime.toTypedArray()
                requestPermissions(missing.toTypedArray(), REQ_WEB_PERMISSION)
            }
        }

        view.setDownloadListener(DownloadListener { url, userAgent, contentDisposition, mimeType, _ ->
            handleDownload(url, userAgent, contentDisposition, mimeType)
        })
    }

    // ------------------------------------------------------------------
    // Navigation / external links
    // ------------------------------------------------------------------
    private fun isAssetUrl(uri: Uri): Boolean =
        uri.scheme.equals("https", ignoreCase = true) &&
            uri.host.equals(AppConfig.ASSET_DOMAIN, ignoreCase = true)

    private fun isInternalUrl(uri: Uri): Boolean {
        if (isAssetUrl(uri)) return true
        val scheme = uri.scheme?.lowercase() ?: return false
        if (scheme == "about" || scheme == "data" || scheme == "blob" || scheme == "javascript") {
            return true
        }
        if (cfg.isUrlMode && (scheme == "http" || scheme == "https")) {
            val host = uri.host ?: return false
            val allowedHost = cfg.urlHost ?: return false
            return host.equals(allowedHost, ignoreCase = true) ||
                host.endsWith(".$allowedHost", ignoreCase = true)
        }
        return false
    }

    private fun handleNavigation(uri: Uri): Boolean {
        if (isInternalUrl(uri)) return false

        if (cfg.openExternalLinksInBrowser || isCustomScheme(uri)) {
            openExternally(uri)
            return true
        }

        // Настройка «не открывать внешние ссылки в браузере»: http/https
        // разрешаем открыть прямо в WebView, остальные схемы — наружу.
        val scheme = uri.scheme?.lowercase()
        return scheme != "http" && scheme != "https"
    }

    private fun isCustomScheme(uri: Uri): Boolean {
        val scheme = uri.scheme?.lowercase() ?: return false
        return scheme != "http" && scheme != "https"
    }

    private fun openExternally(uri: Uri) {
        try {
            val intent = if (uri.scheme.equals("intent", ignoreCase = true)) {
                Intent.parseUri(uri.toString(), Intent.URI_INTENT_SCHEME)
            } else {
                Intent(Intent.ACTION_VIEW, uri)
            }
            intent.addCategory(Intent.CATEGORY_BROWSABLE)
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            startActivity(intent)
        } catch (e: Exception) {
            Log.w(TAG, "Не удалось открыть внешнюю ссылку: $uri", e)
            Toast.makeText(this, "Не удалось открыть ссылку", Toast.LENGTH_SHORT).show()
        }
    }

    // ------------------------------------------------------------------
    // Downloads
    // ------------------------------------------------------------------
    private fun handleDownload(
        url: String,
        userAgent: String,
        contentDisposition: String,
        mimeType: String
    ) {
        if (!cfg.permissions.downloads) {
            Toast.makeText(this, "Загрузки отключены в настройках приложения", Toast.LENGTH_SHORT).show()
            return
        }
        if (!url.startsWith("http://", true) && !url.startsWith("https://", true)) {
            // blob: и data: нельзя отдать DownloadManager напрямую.
            Toast.makeText(this, "Этот тип ссылки нельзя скачать напрямую", Toast.LENGTH_SHORT).show()
            return
        }
        try {
            val fileName = URLUtil.guessFileName(url, contentDisposition, mimeType)
            val request = DownloadManager.Request(Uri.parse(url))
                .setMimeType(mimeType)
                .addRequestHeader("User-Agent", userAgent)
                .setTitle(fileName)
                .setNotificationVisibility(
                    DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED
                )
                .setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, fileName)
            val manager = getSystemService(DOWNLOAD_SERVICE) as DownloadManager
            manager.enqueue(request)
            Toast.makeText(this, "Загрузка: $fileName", Toast.LENGTH_SHORT).show()
        } catch (e: Exception) {
            Log.w(TAG, "Ошибка скачивания", e)
            Toast.makeText(this, "Не удалось начать загрузку", Toast.LENGTH_SHORT).show()
        }
    }

    // ------------------------------------------------------------------
    // Permissions
    // ------------------------------------------------------------------
    private fun handleStartupPermissions() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            cfg.permissions.notifications &&
            checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) !=
            PackageManager.PERMISSION_GRANTED
        ) {
            requestPermissions(
                arrayOf(Manifest.permission.POST_NOTIFICATIONS),
                REQ_NOTIFICATIONS
            )
        }
        // На Android 7–9 для записи в общую папку Download нужен WRITE_EXTERNAL_STORAGE.
        if (Build.VERSION.SDK_INT <= Build.VERSION_CODES.P &&
            cfg.permissions.downloads
        ) {
            @Suppress("DEPRECATION")
            val perm = Manifest.permission.WRITE_EXTERNAL_STORAGE
            if (checkSelfPermission(perm) != PackageManager.PERMISSION_GRANTED) {
                requestPermissions(arrayOf(perm), REQ_LEGACY_STORAGE)
            }
        }
    }

    private fun hasLocationPermission(): Boolean {
        val fine = checkSelfPermission(Manifest.permission.ACCESS_FINE_LOCATION) ==
            PackageManager.PERMISSION_GRANTED
        val coarse = checkSelfPermission(Manifest.permission.ACCESS_COARSE_LOCATION) ==
            PackageManager.PERMISSION_GRANTED
        return fine || coarse
    }

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        when (requestCode) {
            REQ_WEB_PERMISSION -> {
                val request = pendingWebPermission
                pendingWebPermission = null
                if (request != null) {
                    val allGranted = pendingWebRuntimePerms.isNotEmpty() &&
                        pendingWebRuntimePerms.all {
                            checkSelfPermission(it) == PackageManager.PERMISSION_GRANTED
                        }
                    if (allGranted) {
                        request.grant(pendingWebResources)
                    } else {
                        request.deny()
                    }
                }
                pendingWebResources = emptyArray()
                pendingWebRuntimePerms = emptyArray()
            }
            REQ_GEOLOCATION -> {
                val pending = pendingGeo
                pendingGeo = null
                if (pending != null) {
                    pending.second.invoke(pending.first, hasLocationPermission(), true)
                }
            }
        }
    }

    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode == REQ_FILE_CHOOSER) {
            val callback = pendingFileCallback
            pendingFileCallback = null
            val result = WebChromeClient.FileChooserParams.parseResult(resultCode, data)
            callback?.onReceiveValue(result)
        }
    }

    // ------------------------------------------------------------------
    // Loading / lifecycle
    // ------------------------------------------------------------------
    private fun loadStartIfNeeded() {
        if (loadedOnce) return
        loadedOnce = true
        val url = if (cfg.isUrlMode) {
            cfg.startUrl
        } else {
            AppConfig.ASSET_BASE_URL + cfg.entry
        }
        webView.loadUrl(url)
    }

    private fun resumeWebIfNeeded() {
        if (!locked && webPaused) {
            webView.onResume()
            webPaused = false
        }
    }

    override fun onResume() {
        super.onResume()
        if (!locked) resumeWebIfNeeded()
        if (::updater.isInitialized) updater.onResume()
    }

    override fun onPause() {
        if (::webView.isInitialized && !webPaused) {
            webView.onPause()
            webPaused = true
        }
        super.onPause()
    }

    override fun onStop() {
        super.onStop()
        if (cfg.pinCode.isNotEmpty() && !isChangingConfigurations) {
            locked = true
            pinLockView.showFor(cfg.pinCode) {
                locked = false
                resumeWebIfNeeded()
                loadStartIfNeeded()
            }
        }
    }

    override fun onDestroy() {
        if (::updater.isInitialized) updater.close()
        if (::webView.isInitialized) {
            webView.stopLoading()
            webView.loadUrl("about:blank")
            webView.destroy()
        }
        super.onDestroy()
    }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() {
        if (locked) {
            moveTaskToBack(true)
            return
        }
        if (::webView.isInitialized && webView.canGoBack()) {
            webView.goBack()
        } else {
            @Suppress("DEPRECATION")
            super.onBackPressed()
        }
    }

    private fun safeColor(value: String, fallback: Int): Int =
        try {
            Color.parseColor(value)
        } catch (_: Exception) {
            fallback
        }
}

/**
 * Отдаёт файлы из `assets/www/` через WebViewAssetLoader.
 *
 * Штатный `AssetsPathHandler` умеет смотреть только в корень `assets/`, а
 * раннер хранит страницу в `assets/www/`, поэтому путь дополняется префиксом.
 * Один и тот же хендлер обслуживает:
 *   • `/assets/www/...` (основной адрес из [AppConfig.ASSET_BASE_URL]);
 *   • `/...` (корневые пути вида `/app.js`, которые встречаются в экспортах
 *     Google AI Studio).
 */
private class WwwAssetsPathHandler(context: Context) : WebViewAssetLoader.PathHandler {
    private val assets = context.applicationContext.assets

    override fun handle(path: String): WebResourceResponse? {
        val clean = path.trimStart('/')
        if (clean.isEmpty() || clean.contains("..")) return null
        val assetPath = "www/$clean"
        return try {
            val stream = assets.open(assetPath)
            val ext = assetPath.substringAfterLast('.', "").lowercase()
            val mime = when (ext) {
                "html", "htm" -> "text/html"
                "js", "mjs" -> "text/javascript"
                "css" -> "text/css"
                "json" -> "application/json"
                "svg" -> "image/svg+xml"
                "wasm" -> "application/wasm"
                else -> MimeTypeMap.getSingleton()
                    .getMimeTypeFromExtension(ext) ?: "application/octet-stream"
            }
            val encoding = if (
                mime.startsWith("text/") ||
                mime == "application/json" ||
                mime == "image/svg+xml"
            ) "utf-8" else null
            WebResourceResponse(mime, encoding, stream)
        } catch (_: IOException) {
            null
        } catch (_: Exception) {
            null
        }
    }
}
