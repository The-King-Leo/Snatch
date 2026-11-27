package com.snatch.downloader

import android.app.Application
import android.util.Log
import com.yausername.ffmpeg.FFmpeg
import com.yausername.youtubedl_android.YoutubeDL
import dagger.hilt.android.HiltAndroidApp
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch

@HiltAndroidApp
class SnatchApp : Application() {
    private val appScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    override fun onCreate() {
        super.onCreate()
        // Initialize yt-dlp + FFmpeg off the main thread so startup stays instant!
        appScope.launch {
            runCatching {
                YoutubeDL.getInstance().init(this@SnatchApp)
                FFmpeg.getInstance().init(this@SnatchApp)
            }.onFailure {
                Log.e("SnatchApp", "Media pipeline init failed", it)
            }
        }
    }
}