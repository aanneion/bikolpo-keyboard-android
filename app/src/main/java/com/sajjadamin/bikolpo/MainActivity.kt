package com.sajjadamin.bikolpo

import android.Manifest
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.provider.Settings
import android.view.inputmethod.InputMethodManager
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.app.ActivityCompat
import com.sajjadamin.bikolpo.ui.settings.SettingsScreen
import com.sajjadamin.bikolpo.ui.settings.SettingsViewModel
import com.sajjadamin.bikolpo.ui.theme.BikolpoTheme

class MainActivity : ComponentActivity() {

    private val viewModel: SettingsViewModel by viewModels()
    private var highlightSection by mutableStateOf<String?>(null)

    private val micPermissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission()
    ) { granted ->
        viewModel.refreshStatus()
        if (!granted) {
            val canAskAgain = ActivityCompat.shouldShowRequestPermissionRationale(
                this,
                Manifest.permission.RECORD_AUDIO
            )
            if (!canAskAgain) {
                openAppPermissionSettings()
            } else {
                Toast.makeText(
                    this,
                    "Microphone access is needed for voice typing.",
                    Toast.LENGTH_SHORT
                ).show()
            }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        highlightSection = intent?.getStringExtra(EXTRA_HIGHLIGHT_SECTION)

        setContent {
            BikolpoTheme {
                SettingsScreen(
                    viewModel = viewModel,
                    highlightSection = highlightSection,
                    onTurnOnBikolpo = {
                        startActivity(Intent(Settings.ACTION_INPUT_METHOD_SETTINGS))
                    },
                    onSelectBikolpo = {
                        val imm = getSystemService(INPUT_METHOD_SERVICE) as? InputMethodManager
                        imm?.showInputMethodPicker()
                    },
                    onRequestMicrophone = {
                        micPermissionLauncher.launch(Manifest.permission.RECORD_AUDIO)
                    },
                    onHighlightConsumed = {
                        highlightSection = null
                    }
                )
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        highlightSection = intent.getStringExtra(EXTRA_HIGHLIGHT_SECTION)
    }

    override fun onResume() {
        super.onResume()
        viewModel.refreshStatus()
        viewModel.refreshVoiceCatalog()
    }

    private fun openAppPermissionSettings() {
        val intent = Intent(
            Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
            Uri.fromParts("package", packageName, null)
        )
        startActivity(intent)
    }

    companion object {
        const val EXTRA_HIGHLIGHT_SECTION = "extra_highlight_section"
        const val SECTION_SETUP = "setup"
        const val SECTION_LANGUAGES = "languages"
    }
}
