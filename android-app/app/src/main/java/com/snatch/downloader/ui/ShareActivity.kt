package com.snatch.downloader.ui

import android.content.Intent
import android.os.Bundle
import android.os.Environment
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.snatch.downloader.bridge.SnatchCoreClient
import com.snatch.downloader.service.SnatchForegroundService
import dagger.hilt.android.AndroidEntryPoint
import java.io.File
import javax.inject.Inject

@AndroidEntryPoint
class ShareActivity : ComponentActivity() {
    @Inject lateinit var coreClient: SnatchCoreClient

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val sharedUrl = intent?.getStringExtra(Intent.EXTRA_TEXT).orEmpty()

        setContent {
            MaterialTheme {
                val recentFolders = listOf("Videos", "Music", "Docs", "Archives", "Other")
                var selectedFolder by remember { mutableStateOf(recentFolders.first()) }
                var expanded by remember { mutableStateOf(false) }

                Surface(shape = MaterialTheme.shapes.extraLarge, tonalElevation = 8.dp) {
                    Column(Modifier.padding(20.dp).fillMaxWidth()) {
                        Text("Snatch Quick Download ⚡", style = MaterialTheme.typography.titleLarge)
                        Spacer(Modifier.height(8.dp))
                        Text(sharedUrl, maxLines = 2, style = MaterialTheme.typography.bodySmall)
                        Spacer(Modifier.height(12.dp))

                        Box {
                            OutlinedButton(onClick = { expanded = true }) {
                                Text("Folder: Downloads/Snatch/$selectedFolder ▾")
                            }
                            DropdownMenu(expanded = expanded, onDismissRequest = { expanded = false }) {
                                recentFolders.forEach { folder ->
                                    DropdownMenuItem(
                                        text = { Text(folder) },
                                        onClick = { selectedFolder = folder; expanded = false }
                                    )
                                }
                            }
                        }

                        Spacer(Modifier.height(16.dp))
                        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                            TextButton(onClick = { finish() }) { Text("Cancel") }
                            Button(onClick = {
                                if (sharedUrl.isNotBlank()) {
                                    startForegroundService(Intent(this@ShareActivity, SnatchForegroundService::class.java))
                                    val name = sharedUrl.substringAfterLast('/').ifBlank { "shared_download.bin" }
                                    val dir = File(
                                        Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS),
                                        "Snatch/$selectedFolder"
                                    )
                                    coreClient.startDownload(sharedUrl, name, File(dir, name).absolutePath)
                                }
                                finish()
                            }) { Text("Download Now") }
                        }
                    }
                }
            }
        }
    }
}