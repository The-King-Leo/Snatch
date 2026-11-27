package com.snatch.downloader.bridge

import android.content.Context
import com.snatch.downloader.core.*
import dagger.hilt.android.qualifiers.ApplicationContext
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import java.io.File
import javax.inject.Inject
import javax.inject.Singleton

data class UiDownloadItem(
    val id: String,
    val title: String,
    val url: String,
    val savePath: String,
    val downloadedBytes: Long = 0,
    val totalBytes: Long = 0,
    val speedBps: Long = 0,
    val activeWorkers: Int = 0,
    val status: String = "queued",
    val error: String? = null
)

@Singleton
class SnatchCoreClient @Inject constructor(
    @ApplicationContext context: Context
) {
    private val dbFile = File(context.filesDir, "snatch_state.db").absolutePath

    private val engine: SnatchEngine = SnatchEngine(
        EngineConfig(
            dbPath = dbFile,
            maxConnectionsPerFile = 16u,
            globalSpeedLimitBps = 0uL,
            proxy = ProxyConfig(url = null, username = null, password = null)
        )
    )

    private val _downloads = MutableStateFlow(emptyMap<String, UiDownloadItem>())
    val downloads: StateFlow<Map<String, UiDownloadItem>> = _downloads

    fun setSpeedPreset(preset: SpeedPreset) = engine.setGlobalSpeedPreset(preset)

    fun suggestCategory(filename: String): String = engine.suggestCategory(filename)

    fun startDownload(url: String, title: String, savePath: String): String {
        val listener = object : SnatchEventListener {
            override fun onProgress(event: ProgressEvent) {
                _downloads.update { map ->
                    val cur = map[event.downloadId] ?: return@update map
                    map + (event.downloadId to cur.copy(
                        downloadedBytes = event.downloadedBytes.toLong(),
                        totalBytes = event.totalBytes.toLong(),
                        speedBps = event.speedBps.toLong(),
                        activeWorkers = event.activeWorkers.toInt(),
                        status = "downloading"
                    ))
                }
            }

            override fun onStateChanged(downloadId: String, status: String, errorMsg: String?) {
                _downloads.update { map ->
                    val cur = map[downloadId] ?: return@update map
                    map + (downloadId to cur.copy(status = status, error = errorMsg))
                }
            }
        }

        val id = engine.startDownload(
            url = url,
            savePath = savePath,
            existingId = null,
            perTaskLimitBps = 0uL,
            listener = listener
        )

        _downloads.update { it + (id to UiDownloadItem(id, title, url, savePath)) }
        return id
    }

    fun pauseDownload(id: String) = engine.pauseDownload(id)
}