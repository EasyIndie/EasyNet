package com.easynet.android

import com.google.zxing.BarcodeFormat
import com.google.zxing.BinaryBitmap
import com.google.zxing.DecodeHintType
import com.google.zxing.MultiFormatReader
import com.google.zxing.PlanarYUVLuminanceSource
import com.google.zxing.common.HybridBinarizer

/** Pure-JVM QR decoding helper for camera preview frames (ZXing core). */
object QrDecoder {
    fun decode(data: ByteArray, width: Int, height: Int): String? {
        if (width <= 0 || height <= 0 || data.size < width * height) return null
        val hints = mapOf(
            DecodeHintType.POSSIBLE_FORMATS to listOf(BarcodeFormat.QR_CODE),
            DecodeHintType.TRY_HARDER to true,
        )
        val source = PlanarYUVLuminanceSource(data, width, height, 0, 0, width, height, false)
        decodeSource(source, hints)?.let { return it }
        // Camera preview frames are landscape; ZXing's PlanarYUVLuminanceSource
        // does not rotate in place, so rotate the Y plane explicitly.
        val rotated = ByteArray(width * height)
        for (y in 0 until height) {
            for (x in 0 until width) {
                rotated[(width - 1 - x) * height + y] = data[y * width + x]
            }
        }
        val turned = PlanarYUVLuminanceSource(rotated, height, width, 0, 0, height, width, false)
        return decodeSource(turned, hints)
    }

    private fun decodeSource(
        source: PlanarYUVLuminanceSource,
        hints: Map<DecodeHintType, Any>,
    ): String? {
        val reader = MultiFormatReader()
        reader.setHints(hints)
        return try {
            val result = reader.decodeWithState(BinaryBitmap(HybridBinarizer(source)))
            result.text?.trim()?.takeIf { it.isNotEmpty() }
        } catch (_: Throwable) {
            null
        } finally {
            reader.reset()
        }
    }
}
