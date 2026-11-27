package com.snatch.downloader.ui.navigation

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.*
import androidx.compose.material3.adaptive.ExperimentalMaterial3AdaptiveApi
import androidx.compose.material3.adaptive.layout.AnimatedPane
import androidx.compose.material3.adaptive.layout.ListDetailPaneScaffold
import androidx.compose.material3.adaptive.layout.ListDetailPaneScaffoldRole
import androidx.compose.material3.adaptive.navigation.rememberListDetailPaneScaffoldNavigator
import androidx.compose.material3.adaptive.navigationsuite.NavigationSuiteScaffold
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.snatch.downloader.bridge.UiDownloadItem
import kotlinx.coroutines.launch

enum class SnatchTab(val label: String) {
    Downloads("Downloads"),
    Add("Add URL"),
    Torrents("Torrents"),
    Settings("Settings")
}

@OptIn(ExperimentalMaterial3AdaptiveApi::class)
@Composable
fun SnatchAdaptiveScaffold(
    items: List<UiDownloadItem>,
    onStartTestDownload: (String) -> Unit,
    onPause: (String) -> Unit
) {
    var currentTab by remember { mutableStateOf(SnatchTab.Downloads) }
    val navigator = rememberListDetailPaneScaffoldNavigator<String>()
    val scope = rememberCoroutineScope()
    var urlInput by remember { mutableStateOf("") }

    NavigationSuiteScaffold(
        navigationSuiteItems = {
            SnatchTab.entries.forEach { tab ->
                item(
                    selected = currentTab == tab,
                    onClick = { currentTab = tab },
                    icon = { Text(tab.label.take(1)) },
                    label = { Text(tab.label) }
                )
            }
        }
    ) {
        when (currentTab) {
            SnatchTab.Downloads -> {
                ListDetailPaneScaffold(
                    directive = navigator.scaffoldDirective,
                    value = navigator.scaffoldValue,
                    listPane = {
                        AnimatedPane {
                            LazyColumn(
                                modifier = Modifier.fillMaxSize().padding(16.dp),
                                verticalArrangement = Arrangement.spacedBy(10.dp)
                            ) {
                                items(items, key = { it.id }) { item ->
                                    ElevatedCard(
                                        modifier = Modifier.fillMaxWidth().clickable {
                                            scope.launch {
                                                navigator.navigateTo(ListDetailPaneScaffoldRole.Detail, item.id)
                                            }
                                        }
                                    ) {
                                        Column(Modifier.padding(16.dp)) {
                                            Text(item.title, style = MaterialTheme.typography.titleMedium)
                                            Spacer(Modifier.height(6.dp))
                                            val progress = if (item.totalBytes > 0)
                                                item.downloadedBytes.toFloat() / item.totalBytes else 0f
                                            LinearProgressIndicator(progress = { progress }, modifier = Modifier.fillMaxWidth())
                                            Spacer(Modifier.height(4.dp))
                                            Text("${item.status} • ${item.speedBps / 1024} KB/s • ${item.activeWorkers} threads")
                                        }
                                    }
                                }
                            }
                        }
                    },
                    detailPane = {
                        AnimatedPane {
                            val selectedId = navigator.currentDestination?.contentKey
                            val item = items.firstOrNull { it.id == selectedId }
                            Column(Modifier.fillMaxSize().padding(24.dp)) {
                                if (item == null) {
                                    Text("Select a download to inspect real-time chunks & speed ⚡")
                                } else {
                                    Text(item.title, style = MaterialTheme.typography.headlineSmall)
                                    Text("Path: ${item.savePath}")
                                    Text("Speed: ${item.speedBps / 1024} KB/s")
                                    Spacer(Modifier.height(12.dp))
                                    Button(onClick = { onPause(item.id) }) { Text("Pause") }
                                }
                            }
                        }
                    }
                )
            }
            SnatchTab.Add -> {
                Column(Modifier.fillMaxSize().padding(20.dp)) {
                    Text("Add New Download", style = MaterialTheme.typography.headlineSmall)
                    Spacer(Modifier.height(12.dp))
                    OutlinedTextField(
                        value = urlInput,
                        onValueChange = { urlInput = it },
                        label = { Text("Paste direct URL or video link") },
                        modifier = Modifier.fillMaxWidth()
                    )
                    Spacer(Modifier.height(12.dp))
                    Button(onClick = {
                        if (urlInput.isNotBlank()) {
                            onStartTestDownload(urlInput.trim())
                            urlInput = ""
                            currentTab = SnatchTab.Downloads
                        }
                    }) { Text("Start Multi-Thread Download 🚀") }
                }
            }
            else -> Box(Modifier.fillMaxSize().padding(24.dp)) {
                Text("${currentTab.label} — Phase 2 module ready to wire up!")
            }
        }
    }
}