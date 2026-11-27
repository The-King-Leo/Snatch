package com.snatch.downloader.service

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import androidx.core.app.NotificationCompat
import com.snatch.downloader.bridge.SnatchCoreClient
import dagger.hilt.android.AndroidEntryPoint
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.collectLatest
import javax.inject.Inject

@AndroidEntryPoint
class SnatchForegroundService : Service() {

    @Inject lateinit var coreClient: SnatchCoreClient
    private val serviceScope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    override fun onCreate() {
        super.onCreate()
        val channel = NotificationChannel(
            CHANNEL_ID, "Active Downloads", NotificationManager.IMPORTANCE_LOW
        )
        getSystemService(NotificationManager::class.java).createNotificationChannel(channel)

        val notif = NotificationCompat.Builder(this, CHANNEL_ID)
            .setContentTitle("Snatch Engine Active")
            .setContentText("Preparing high-speed downloads...")
            .setSmallIcon(android.R.drawable.stat_sys_download)
            .setOngoing(true)
            .build()

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(NOTIF_ID, notif, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC)
        } else {
            startForeground(NOTIF_ID, notif)
        }

        serviceScope.launch {
            coreClient.downloads.collectLatest { map ->
                val active = map.values.filter { it.status == "downloading" }
                val totalSpeed = active.sumOf { it.speedBps } / 1024
                val updated = NotificationCompat.Builder(this@SnatchForegroundService, CHANNEL_ID)
                    .setContentTitle("Snatch (${active.size} active)")
                    .setContentText("Speed: $totalSpeed KB/s")
                    .setSmallIcon(android.R.drawable.stat_sys_download)
                    .setOngoing(active.isNotEmpty())
                    .build()
                getSystemService(NotificationManager::class.java).notify(NOTIF_ID, updated)
            }
        }
    }

    override fun onDestroy() {
        serviceScope.cancel()
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    companion object {
        const val CHANNEL_ID = "snatch_downloads"
        const val NOTIF_ID = 1001
    }
}