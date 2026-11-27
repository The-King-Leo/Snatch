package com.snatch.downloader.bridge

import android.media.MediaCodecList
import android.os.Build

data class HardwareCodecSupport(
    val av1: Boolean,
    val vp9: Boolean,
    val h264: Boolean,
    val h265: Boolean
)

object HardwareCodecDetector {
    fun detect(): HardwareCodecSupport {
        val codecs = MediaCodecList(MediaCodecList.REGULAR_CODECS).codecInfos
        fun hasHwDecoder(mime: String): Boolean = codecs.any { info ->
            !info.isEncoder &&
                info.supportedTypes.any { it.equals(mime, ignoreCase = true) } &&
                (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q && info.isHardwareAccelerated)
        }
        return HardwareCodecSupport(
            av1 = hasHwDecoder("video/av01"),
            vp9 = hasHwDecoder("video/x-vnd.on2.vp9"),
            h264 = hasHwDecoder("video/avc"),
            h265 = hasHwDecoder("video/hevc")
        )
    }
}