package com.easynet.android

import android.Manifest
import android.app.Activity
import android.content.ContentUris
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.os.Handler
import android.os.Looper
import android.provider.MediaStore
import android.util.Log
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.AbsListView
import android.widget.BaseAdapter
import android.widget.Button
import android.widget.FrameLayout
import android.widget.GridView
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.TextView
import java.io.File
import java.io.InputStream
import java.util.Locale
import java.util.concurrent.Executors
import kotlin.math.max

/**
 * In-app QR image picker with a visible Cancel/Refresh toolbar. PICO 4 blocks
 * third-party camera access, and its system DocumentsUI picker is awkward to
 * navigate in VR; this activity lists recent images from MediaStore and common
 * shared folders and returns the selected image URI to MainActivity for ZXing
 * decoding.
 */
class QrImagePickerActivity : Activity() {
    companion object {
        private const val TAG = "QrImagePicker"
        const val EXTRA_URI = "uri"
        const val EXTRA_ERROR = "error"
        private const val REQUEST_STORAGE = 4219
        private const val MAX_ITEMS = 60
    }

    private data class Item(val label: String, val uri: Uri, val thumbnail: Bitmap)

    private val items = mutableListOf<Item>()
    private val mainHandler = Handler(Looper.getMainLooper())
    private val executor = Executors.newSingleThreadExecutor()
    private lateinit var adapter: ImageAdapter
    private lateinit var grid: GridView
    private lateinit var empty: TextView
    private lateinit var loading: ProgressBar
    private val english: Boolean = Locale.getDefault().language.lowercase(Locale.ROOT).startsWith("en")

    private fun tr(zh: String, en: String) = if (english) en else zh

    private fun dp(value: Int): Int =
        TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, value.toFloat(), resources.displayMetrics).toInt()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        buildViews()
        val permission = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            Manifest.permission.READ_MEDIA_IMAGES
        } else {
            Manifest.permission.READ_EXTERNAL_STORAGE
        }
        if (checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED) {
            loadImages()
        } else {
            requestPermissions(arrayOf(permission), REQUEST_STORAGE)
        }
    }

    private fun buildViews() {
        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Color.WHITE)
        }
        val top = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(8), dp(6), dp(8), dp(6))
            setBackgroundColor(Color.WHITE)
        }
        val cancel = Button(this).apply {
            text = tr("取消", "Cancel")
            contentDescription = tr("取消选择二维码图片", "Cancel QR image selection")
            setOnClickListener { finishError(tr("已取消选择二维码图片", "QR image selection cancelled")) }
        }
        val title = TextView(this).apply {
            text = tr("选择二维码图片", "Choose QR image")
            textSize = 18f
            setTextColor(Color.parseColor("#111827"))
            gravity = Gravity.CENTER
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        }
        val refresh = Button(this).apply {
            text = tr("刷新", "Refresh")
            contentDescription = tr("刷新图片列表", "Refresh image list")
            setOnClickListener { loadImages() }
        }
        top.addView(cancel)
        top.addView(title)
        top.addView(refresh)
        root.addView(top, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))

        val content = FrameLayout(this)
        grid = GridView(this).apply {
            numColumns = 3
            stretchMode = GridView.STRETCH_COLUMN_WIDTH
            horizontalSpacing = dp(4)
            verticalSpacing = dp(4)
            setPadding(dp(8), dp(4), dp(8), dp(8))
            setBackgroundColor(Color.WHITE)
            visibility = View.GONE
        }
        adapter = ImageAdapter()
        grid.adapter = adapter
        grid.setOnItemClickListener { _, _, position, _ ->
            val item = items.getOrNull(position) ?: return@setOnItemClickListener
            setResult(RESULT_OK, Intent().putExtra(EXTRA_URI, item.uri.toString()))
            finish()
        }
        content.addView(grid, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        loading = ProgressBar(this).apply {
            visibility = View.GONE
            layoutParams = FrameLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.CENTER)
        }
        content.addView(loading)
        empty = TextView(this).apply {
            text = tr(
                "未找到图片。请先把二维码图片放到设备的 Download 或 Pictures 目录，再点击右上角“刷新”。",
                "No images found. Put the QR image in the device Download or Pictures folder, then tap Refresh.",
            )
            textSize = 16f
            gravity = Gravity.CENTER
            setPadding(dp(24), dp(24), dp(24), dp(24))
            setTextColor(Color.parseColor("#374151"))
            visibility = View.GONE
            layoutParams = FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.CENTER)
        }
        content.addView(empty)
        root.addView(content, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        setContentView(root)
    }

    private fun finishError(message: String) {
        setResult(RESULT_CANCELED, Intent().putExtra(EXTRA_ERROR, message))
        finish()
    }

    override fun onBackPressed() {
        finishError(tr("已取消选择二维码图片", "QR image selection cancelled"))
    }

    override fun onDestroy() {
        mainHandler.removeCallbacksAndMessages(null)
        executor.shutdownNow()
        for (item in items) {
            if (!item.thumbnail.isRecycled) item.thumbnail.recycle()
        }
        items.clear()
        super.onDestroy()
    }

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray,
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode != REQUEST_STORAGE) return
        if (grantResults.firstOrNull() == PackageManager.PERMISSION_GRANTED) {
            loadImages()
        } else {
            finishError(tr("需要允许访问图片才能选择二维码图片，请改用订阅链接导入", "Image access is required to choose a QR image. Import a subscription URL instead."))
        }
    }

    private fun openStream(uri: Uri): InputStream? =
        if (uri.scheme == "file") uri.path?.let { File(it).inputStream() } else contentResolver.openInputStream(uri)

    private fun collectImages(): List<Pair<String, Uri>> {
        val entries = LinkedHashMap<String, Pair<String, Uri>>()
        val seenNames = HashSet<String>()
        val files = mutableListOf<File>()
        val base = Environment.getExternalStorageDirectory()
        for (dir in listOf(
            File(base, "Download"),
            File(base, "Pictures"),
            File(base, "Pictures/Screenshots"),
            File(base, "DCIM"),
            File(base, "Documents"),
        )) {
            scanDirectory(dir, files, 0)
        }
        files.sortByDescending { it.lastModified() }
        Log.i(TAG, "filesystem images=${files.size}")
        for (file in files.take(MAX_ITEMS * 2)) {
            val path = runCatching { file.canonicalPath }.getOrDefault(file.absolutePath)
            entries["file:$path"] = Pair(file.name, Uri.fromFile(file))
            seenNames.add(file.name.lowercase(Locale.ROOT))
        }
        try {
            // DATA is deprecated and rejected by MediaProvider on newer Android
            // versions; only query portable columns and de-duplicate by name.
            val projection = arrayOf(
                MediaStore.Images.Media._ID,
                MediaStore.Images.Media.DISPLAY_NAME,
            )
            contentResolver.query(
                MediaStore.Images.Media.EXTERNAL_CONTENT_URI,
                projection,
                null,
                null,
                "${MediaStore.Images.Media.DATE_ADDED} DESC",
            )?.use { cursor ->
                val idCol = cursor.getColumnIndex(MediaStore.Images.Media._ID)
                val nameCol = cursor.getColumnIndex(MediaStore.Images.Media.DISPLAY_NAME)
                var count = 0
                while (cursor.moveToNext() && count < MAX_ITEMS * 2) {
                    val id = if (idCol >= 0) cursor.getLong(idCol) else continue
                    val name = (if (nameCol >= 0) cursor.getString(nameCol) else null) ?: "image"
                    if (name.lowercase(Locale.ROOT) in seenNames) continue
                    seenNames.add(name.lowercase(Locale.ROOT))
                    val uri = ContentUris.withAppendedId(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, id)
                    entries["media:$id"] = Pair(name, uri)
                    count += 1
                }
            }
        } catch (error: Throwable) {
            Log.w(TAG, "MediaStore query failed: ${error.message}")
        }
        Log.i(TAG, "collected images=${entries.size}")
        return entries.values.take(MAX_ITEMS)
    }

    private fun scanDirectory(dir: File, out: MutableList<File>, depth: Int) {
        if (depth > 2) return
        val children = try {
            dir.listFiles()
        } catch (_: Throwable) {
            null
        } ?: return
        for (file in children) {
            if (file.name.startsWith(".")) continue
            if (file.isDirectory) {
                if (depth < 2) scanDirectory(file, out, depth + 1)
            } else {
                val lower = file.name.lowercase(Locale.ROOT)
                if (lower.endsWith(".png") || lower.endsWith(".jpg") || lower.endsWith(".jpeg") ||
                    lower.endsWith(".webp") || lower.endsWith(".bmp")
                ) {
                    out.add(file)
                }
            }
        }
    }

    private fun loadThumbnail(uri: Uri): Bitmap? {
        return try {
            val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            val boundsStream = openStream(uri) ?: return null
            boundsStream.use { BitmapFactory.decodeStream(it, null, bounds) }
            if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return null
            var sample = 1
            val dim = max(bounds.outWidth, bounds.outHeight)
            while (dim / sample > 360) sample *= 2
            val options = BitmapFactory.Options().apply { inSampleSize = sample }
            openStream(uri)?.use { BitmapFactory.decodeStream(it, null, options) }
        } catch (error: Throwable) {
            Log.w(TAG, "thumbnail failed for $uri: ${error.message}")
            null
        }
    }

    private fun loadImages() {
        loading.visibility = View.VISIBLE
        grid.visibility = View.GONE
        empty.visibility = View.GONE
        executor.execute {
            val found = collectImages()
            val loaded = mutableListOf<Item>()
            for ((label, uri) in found) {
                val thumb = loadThumbnail(uri) ?: continue
                loaded.add(Item(label, uri, thumb))
                if (loaded.size >= MAX_ITEMS) break
            }
            mainHandler.post {
                if (isFinishing || isDestroyed) return@post
                for (item in items) {
                    if (!item.thumbnail.isRecycled) item.thumbnail.recycle()
                }
                items.clear()
                items.addAll(loaded)
                adapter.notifyDataSetChanged()
                loading.visibility = View.GONE
                if (items.isEmpty()) {
                    empty.visibility = View.VISIBLE
                } else {
                    grid.visibility = View.VISIBLE
                }
            }
        }
    }

    private inner class ImageAdapter : BaseAdapter() {
        override fun getCount(): Int = items.size
        override fun getItem(position: Int): Any = items[position]
        override fun getItemId(position: Int): Long = position.toLong()

        override fun getView(position: Int, convertView: View?, parent: ViewGroup?): View {
            val item = items[position]
            val root = LinearLayout(this@QrImagePickerActivity).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER_HORIZONTAL
                setPadding(dp(4), dp(4), dp(4), dp(4))
                layoutParams = AbsListView.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT,
                    dp(178),
                )
            }
            val image = ImageView(this@QrImagePickerActivity).apply {
                setImageBitmap(item.thumbnail)
                scaleType = ImageView.ScaleType.CENTER_CROP
                setBackgroundColor(Color.parseColor("#F3F4F6"))
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT,
                    dp(140),
                )
            }
            val label = TextView(this@QrImagePickerActivity).apply {
                text = item.label
                textSize = 12f
                maxLines = 2
                ellipsize = android.text.TextUtils.TruncateAt.END
                gravity = Gravity.CENTER
                setTextColor(Color.parseColor("#374151"))
                setPadding(0, dp(3), 0, 0)
            }
            root.addView(image)
            root.addView(label, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
            return root
        }
    }
}
