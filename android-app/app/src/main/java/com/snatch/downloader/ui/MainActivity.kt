package com.snatch.downloader.ui

import android.content.Intent
import android.os.Bundle
import android.os.Environment
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import com.snatch.downloader.bridge.SnatchCoreClient
import com.snatch.downloader.service.SnatchForegroundService
import com.snatch.downloader.ui.navigation.SnatchAdaptiveScaffold
import dagger.hilt.android.AndroidEntryPoint
import java.io.File
import javax.inject.Inject

@AndroidEntryPoint
class MainActivity : ComponentActivity() {
    @Inject lateinit var coreClient: SnatchCoreClient

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()

        setContent {
            MaterialTheme {
                val downloadsMap by coreClient.downloads.collectAsState()
                SnatchAdaptiveScaffold(
                    items = downloadsMap.values.toList(),
                    onStartTestDownload = { url ->
                        startForegroundService(Intent(this, SnatchForegroundService::class.java))
                        val filename = url.substringAfterLast('/').ifBlank { "snatch_file.bin" }
                        val category = coreClient.suggestCategory(filename)
                        val dir = File(
                            Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS),
                            "Snatch/$category"
                        )
                        coreClient.startDownload(url, filename, File(dir, filename).absolutePath)
                    },
                    onPause = { id -> coreClient.pauseDownload(id) }
                )
            }
        }
    }
}