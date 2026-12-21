package com.easynet.android

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.hardware.Camera
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.util.TypedValue
import android.view.Gravity
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.ViewGroup
import android.widget.Button
import android.widget.FrameLayout
import android.widget.TextView
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Minimal camera QR scanner for subscription URLs. Uses the platform camera2-era
 * Camera API directly (no AndroidX/CameraX dependency) and ZXing core for
 * decoding, so it adds no Google Play Services dependency.
 */
class QRScannerActivity : Activity(), SurfaceHolder.Callback, Camera.PreviewCallback {
    companion object {
        private const val TAG = "QRScanner"
        const val EXTRA_TEXT = "text"
        const val EXTRA_ERROR = "error"
        private const val REQUEST_CAMERA = 4217
    }

    private var camera: Camera? = null
    private var previewSize: Camera.Size? = null
    private var surfaceView: SurfaceView? = null
    private var decoding = AtomicBoolean(false)
    private val decoder = Executors.newSingleThreadExecutor()
    private val mainHandler = Handler(Looper.getMainLooper())
    @Volatile
    private var finished = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(arrayOf(Manifest.permission.CAMERA), REQUEST_CAMERA)
            return
        }
        if (runCatching { Camera.getNumberOfCameras() }.getOrDefault(0) == 0) {
            finishError("当前设备未向应用开放摄像头，请改用订阅链接导入，或选择包含二维码的图片")
            return
        }
        setupViews()
    }

    private fun dp(value: Int): Int =
        TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, value.toFloat(), resources.displayMetrics).toInt()

    private fun setupViews() {
        val root = FrameLayout(this)
        root.setBackgroundColor(Color.BLACK)
        val surface = SurfaceView(this)
        surface.holder.addCallback(this)
        root.addView(
            surface,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT,
            ),
        )
        surfaceView = surface

        val hint = TextView(this).apply {
            text = "将订阅二维码放入取景框内"
            setTextColor(Color.WHITE)
            setBackgroundColor(Color.argb(150, 0, 0, 0))
            gravity = Gravity.CENTER
            setPadding(dp(16), dp(12), dp(16), dp(12))
            textSize = 16f
        }
        root.addView(
            hint,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
                Gravity.TOP,
            ),
        )

        val cancel = Button(this).apply {
            text = "取消"
            contentDescription = "取消扫描二维码"
            setOnClickListener { finishError("已取消扫描二维码") }
        }
        root.addView(
            cancel,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                dp(52),
                Gravity.BOTTOM,
            ).apply {
                leftMargin = dp(24)
                rightMargin = dp(24)
                bottomMargin = dp(28)
            },
        )
        setContentView(root)
    }

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray,
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode != REQUEST_CAMERA) return
        if (grantResults.firstOrNull() == PackageManager.PERMISSION_GRANTED) {
            setupViews()
        } else {
            finishError("需要相机权限才能扫描二维码，请在系统设置中允许 EasyNet 使用相机")
        }
    }

    override fun surfaceCreated(holder: SurfaceHolder) {
        openCamera(holder)
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {}

    override fun surfaceDestroyed(holder: SurfaceHolder) {
        releaseCamera()
    }

    private fun openCamera(holder: SurfaceHolder) {
        val count = try {
            Camera.getNumberOfCameras()
        } catch (_: Throwable) {
            0
        }
        var opened: Camera? = null
        var lastError: Throwable? = null
        try {
            opened = Camera.open()
        } catch (error: Throwable) {
            lastError = error
        }
        if (opened == null) {
            for (id in 0 until count) {
                try {
                    val candidate = Camera.open(id)
                    if (candidate != null) {
                        opened = candidate
                        break
                    }
                } catch (error: Throwable) {
                    lastError = error
                }
            }
        }
        if (opened == null) {
            Log.w(TAG, "no camera available: count=$count error=${lastError?.message}")
            finishError("当前设备未向应用开放摄像头，请改用订阅链接导入，或选择包含二维码的图片")
            return
        }
        camera = opened
        try {
            val params = opened.parameters
            val size = params.supportedPreviewSizes
                ?.filter { it.width <= 1280 && it.height <= 720 }
                ?.maxByOrNull { it.width * it.height }
                ?: params.supportedPreviewSizes?.firstOrNull()
            if (size != null) {
                previewSize = size
                params.setPreviewSize(size.width, size.height)
            }
            if (params.supportedFocusModes?.contains(Camera.Parameters.FOCUS_MODE_CONTINUOUS_VIDEO) == true) {
                params.focusMode = Camera.Parameters.FOCUS_MODE_CONTINUOUS_VIDEO
            }
            opened.parameters = params
            opened.setDisplayOrientation(90)
            opened.setPreviewDisplay(holder)
            val buffer = ByteArray((size?.width ?: 640) * (size?.height ?: 480) * 3 / 2)
            opened.addCallbackBuffer(buffer)
            opened.setPreviewCallbackWithBuffer(this)
            opened.startPreview()
        } catch (error: Throwable) {
            releaseCamera()
            finishError("无法启动摄像头预览：${error.message ?: "未知错误"}")
        }
    }

    override fun onPreviewFrame(data: ByteArray, camera: Camera) {
        val size = previewSize
        if (finished || size == null || data.isEmpty()) {
            camera.addCallbackBuffer(data)
            return
        }
        if (!decoding.compareAndSet(false, true)) {
            camera.addCallbackBuffer(data)
            return
        }
        val copy = data.copyOf(data.size)
        camera.addCallbackBuffer(data)
        val width = size.width
        val height = size.height
        decoder.execute {
            val text = try {
                QrDecoder.decode(copy, width, height)
            } catch (_: Throwable) {
                null
            }
            decoding.set(false)
            if (text != null) {
                mainHandler.post { finishSuccess(text) }
            }
        }
    }

    private fun finishSuccess(text: String) {
        if (finished) return
        finished = true
        releaseCamera()
        setResult(RESULT_OK, Intent().putExtra(EXTRA_TEXT, text))
        finish()
    }

    private fun finishError(message: String) {
        if (finished) return
        finished = true
        releaseCamera()
        setResult(RESULT_CANCELED, Intent().putExtra(EXTRA_ERROR, message))
        finish()
    }

    @Deprecated("Deprecated in Android API 35; platform API without AndroidX")
    override fun onBackPressed() {
        finishError("已取消扫描二维码")
    }

    private fun releaseCamera() {
        val active = camera ?: return
        camera = null
        try {
            active.setPreviewCallbackWithBuffer(null)
            active.stopPreview()
        } catch (_: Throwable) {
        }
        try {
            active.release()
        } catch (_: Throwable) {
        }
    }

    override fun onDestroy() {
        finished = true
        releaseCamera()
        decoder.shutdownNow()
        super.onDestroy()
    }
}
