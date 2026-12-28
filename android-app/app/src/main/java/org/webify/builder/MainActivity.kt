package org.webify.builder

import android.content.Context
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels

class MainActivity : ComponentActivity() {

    private val viewModel: WebifyViewModel by viewModels()

    override fun attachBaseContext(newBase: Context) {
        super.attachBaseContext(AppLocale.wrap(newBase))
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        AppThemeRuntime.selectedId = AppThemeStore.selectedId(this)
        AppThemeStore.syncLauncherAlias(this)
        enableEdgeToEdge()
        setContent {
            WebifyTheme {
                WebifyApp(viewModel)
            }
        }
    }
}
