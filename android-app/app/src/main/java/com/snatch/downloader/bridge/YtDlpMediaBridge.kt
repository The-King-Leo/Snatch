package com.snatch.downloader.bridge

import com.yausername.youtubedl_android.YoutubeDL
import com.yausername.youtubedl_android.YoutubeDLRequest
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

data class ParsedMediaFormat(
    val formatId: String,
    val resolutionBadge: String, // "8K", "4K", "2K", "1080p", etc.
    val fps: Int,
    val isHdr: Boolean,
    val vcodec: String,
    val acodec: String,
    val fileSizeBytes: Long,
    val directUrl: String?,
    val hwSupported: Boolean,
    val recommendedContainer: String, // "mkv" | "mp4" | "webm"
    val isInstantRemux: Boolean
)

class YtDlpMediaBridge {
    suspend fun inspectUrl(url: String): List<ParsedMediaFormat> = withContext(Dispatchers.IO) {
        val hw = HardwareCodecDetector.detect()
        val request = YoutubeDLRequest(url)
        val info = YoutubeDL.getInstance().getInfo(request)

        (info.formats ?: emptyList()).mapNotNull { f ->
            val height = f.height
            if (height <= 0 && f.acodec == "none") return@mapNotNull null

            val badge = when {
                height >= 4320 -> "8K (4320p)"
                height >= 2160 -> "4K (2160p)"
                height >= 1440 -> "2K (1440p)"
                height >= 1080 -> "1080p"
                height > 0 -> "${height}p"
                else -> "Audio Only"
            }

            val vcodec = f.vcodec.orEmpty().lowercase()
            val acodec = f.acodec.orEmpty().lowercase()
            val isHdr = vcodec.contains("vp9.2") || vcodec.contains("av01.0.09") || vcodec.contains("av01.0.12")

            val hwSupported = when {
                vcodec.startsWith("av01") -> hw.av1
                vcodec.startsWith("vp9") -> hw.vp9
                vcodec.startsWith("avc") -> hw.h264
                vcodec.startsWith("hev") || vcodec.startsWith("hvc") -> hw.h265
                else -> true
            }

            val container = when {
                vcodec.startsWith("av01") || vcodec.startsWith("vp9") -> "mkv"
                vcodec.startsWith("avc") -> "mp4"
                else -> "mkv"
            }

            ParsedMediaFormat(
                formatId = f.formatId.orEmpty(),
                resolutionBadge = badge,
                fps = f.fps,
                isHdr = isHdr,
                vcodec = vcodec,
                acodec = acodec,
                fileSizeBytes = f.fileSize,
                directUrl = f.url,
                hwSupported = hwSupported,
                recommendedContainer = container,
                isInstantRemux = true
            )
        }
    }
}