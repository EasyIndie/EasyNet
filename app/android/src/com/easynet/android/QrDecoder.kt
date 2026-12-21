package com.easynet.android

import android.graphics.BitmapFactory
import com.google.zxing.BarcodeFormat
import com.google.zxing.BinaryBitmap
import com.google.zxing.DecodeHintType
import com.google.zxing.LuminanceSource
import com.google.zxing.MultiFormatReader
import com.google.zxing.PlanarYUVLuminanceSource
import com.google.zxing.RGBLuminanceSource
import com.google.zxing.common.HybridBinarizer
import kotlin.math.max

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

    fun decodeImage(bytes: ByteArray): String? {
        if (bytes.isEmpty()) return null
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
        if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return null
        var sample = 1
        val maxDimension = max(bounds.outWidth, bounds.outHeight)
        while (maxDimension / sample > 1600) sample *= 2
        val options = BitmapFactory.Options().apply { inSampleSize = sample }
        val bitmap = BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options) ?: return null
        val width = bitmap.width
        val height = bitmap.height
        if (width <= 0 || height <= 0) return null
        var pixels = IntArray(width * height)
        bitmap.getPixels(pixels, 0, width, 0, 0, width, height)
        bitmap.recycle()
        val hints = mapOf(
            DecodeHintType.POSSIBLE_FORMATS to listOf(BarcodeFormat.QR_CODE),
            DecodeHintType.TRY_HARDER to true,
        )
        var w = width
        var h = height
        for (rotation in 0 until 4) {
            val source = RGBLuminanceSource(w, h, pixels)
            decodeSource(source, hints)?.let { return it }
            if (rotation == 3) break
            val rotated = IntArray(pixels.size)
            for (y in 0 until h) {
                for (x in 0 until w) {
                    rotated[(w - 1 - x) * h + y] = pixels[y * w + x]
                }
            }
            pixels = rotated
            val next = w
            w = h
            h = next
        }
        return null
    }

    private fun decodeSource(
        source: LuminanceSource,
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
