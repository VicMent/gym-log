package local.gym

import android.content.ContentValues
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.ImageDecoder
import android.health.connect.AggregateRecordsGroupedByPeriodResponse
import android.health.connect.AggregateRecordsRequest
import android.health.connect.HealthConnectException
import android.health.connect.HealthConnectManager
import android.health.connect.HealthPermissions
import android.health.connect.LocalTimeRangeFilter
import android.health.connect.datatypes.StepsRecord
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.FileObserver
import android.os.OutcomeReceiver
import android.provider.MediaStore
import dev.rune.RuneActivity
import java.io.File
import java.time.LocalDate
import java.time.Period
import org.json.JSONObject

/**
 * What only Android can do, for the Rust side. They leave each other files in `files`:
 * steps.json has your steps per day, photo.ask asks for a picture ("camera" or "gallery"),
 * which comes back as photo.jpg, or photo.txt with the reason why not.
 */
class GymActivity : RuneActivity() {
    private var asks: FileObserver? = null

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        @Suppress("DEPRECATION") // The newer one needs Android 10.
        asks = object : FileObserver(filesDir.path, CLOSE_WRITE) {
            override fun onEvent(event: Int, path: String?) {
                if (path == "photo.ask") runOnUiThread { takePhoto(File(filesDir, path).readText()) }
            }
        }.also { it.startWatching() }
    }

    override fun onDestroy() {
        asks?.stopWatching()
        super.onDestroy()
    }

    private fun takePhoto(from: String) {
        try {
            if (from == "camera") {
                // The camera app writes the full picture here. It is deleted again once it's made small.
                val new = ContentValues().apply {
                    put(MediaStore.Images.Media.DISPLAY_NAME, "gym-food-${System.currentTimeMillis()}.jpg")
                    put(MediaStore.Images.Media.MIME_TYPE, "image/jpeg")
                }
                val uri = contentResolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, new) ?: return noPhoto("There is no room for a picture")
                // Android may close Gym while the camera is open.
                getPreferences(MODE_PRIVATE).edit().putString("photo", uri.toString()).commit()
                val camera = Intent(MediaStore.ACTION_IMAGE_CAPTURE).putExtra(MediaStore.EXTRA_OUTPUT, uri)
                startActivityForResult(camera.addFlags(Intent.FLAG_GRANT_WRITE_URI_PERMISSION or Intent.FLAG_GRANT_READ_URI_PERMISSION), CAMERA)
            } else {
                val pick = if (Build.VERSION.SDK_INT >= 33) Intent(MediaStore.ACTION_PICK_IMAGES) else Intent(Intent.ACTION_GET_CONTENT)
                startActivityForResult(pick.setType("image/*"), GALLERY)
            }
        } catch (e: RuntimeException) {
            dropPhoto()
            noPhoto("The ${if (from == "camera") "camera" else "gallery"} can't be opened: ${e.message}")
        }
    }

    @Deprecated("Deprecated in Android 11, but it is what RuneActivity uses too")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        if (requestCode != CAMERA && requestCode != GALLERY) {
            @Suppress("DEPRECATION")
            return super.onActivityResult(requestCode, resultCode, data)
        }
        val uri = if (requestCode == GALLERY) data?.data else getPreferences(MODE_PRIVATE).getString("photo", null)?.let(Uri::parse)
        // Done before the app is back on screen, as that is when the Rust side looks.
        if (resultCode == RESULT_OK && uri != null) shrink(uri)
        if (requestCode == CAMERA) dropPhoto()
    }

    private fun shrink(uri: Uri) {
        if (Build.VERSION.SDK_INT < 28) return noPhoto("Pictures need Android 9 or newer")
        try {
            // Also turns it upright, and reads the formats Samsung uses.
            val small = ImageDecoder.decodeBitmap(ImageDecoder.createSource(contentResolver, uri)) { d, info, _ ->
                val most = maxOf(info.size.width, info.size.height)
                if (most > 768) d.setTargetSize(maxOf(1, info.size.width * 768 / most), maxOf(1, info.size.height * 768 / most))
                d.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
            }
            val new = File(filesDir, "photo.new")
            new.outputStream().use { small.compress(Bitmap.CompressFormat.JPEG, 90, it) }
            new.renameTo(File(filesDir, "photo.jpg"))
        } catch (e: Exception) {
            noPhoto("That picture can't be read: ${e.message}")
        }
    }

    private fun dropPhoto() {
        val kept = getPreferences(MODE_PRIVATE)
        kept.getString("photo", null)?.let {
            try {
                contentResolver.delete(Uri.parse(it), null, null)
            } catch (_: RuntimeException) {
                // Then it just stays in the gallery.
            }
        }
        kept.edit().remove("photo").apply()
    }

    private fun noPhoto(why: String) = File(filesDir, "photo.txt").writeText(why)

    override fun onResume() {
        super.onResume()
        if (Build.VERSION.SDK_INT < 34) return write(JSONObject().put("problem", "Steps need Android 14 or newer"))
        if (checkSelfPermission(HealthPermissions.READ_STEPS) == PackageManager.PERMISSION_GRANTED) return readSteps()
        // Asked once. After a "no", it's only in the phone's settings.
        val asked = getPreferences(MODE_PRIVATE)
        if (asked.getBoolean("steps", false)) {
            write(JSONObject().put("problem", "Gym may not read your steps. Allow it in the phone's settings, under Health Connect"))
        } else {
            asked.edit().putBoolean("steps", true).apply()
            requestPermissions(arrayOf(HealthPermissions.READ_STEPS), 4711)
        }
    }

    private fun readSteps() {
        val health = getSystemService(HealthConnectManager::class.java)
            ?: return write(JSONObject().put("problem", "This phone has no Health Connect"))
        // Health Connect only gives the 30 days before you said yes.
        val from = LocalDate.now().minusDays(29).atStartOfDay()
        val days = LocalTimeRangeFilter.Builder().setStartTime(from).setEndTime(LocalDate.now().plusDays(1).atStartOfDay()).build()
        val total = StepsRecord.STEPS_COUNT_TOTAL
        val done = object : OutcomeReceiver<List<AggregateRecordsGroupedByPeriodResponse<Long>>, HealthConnectException> {
            override fun onResult(found: List<AggregateRecordsGroupedByPeriodResponse<Long>>) {
                val steps = JSONObject()
                for (day in found) day.get(total)?.let { steps.put(day.startTime.toLocalDate().toString(), it) }
                write(JSONObject().put("steps", steps))
            }

            override fun onError(e: HealthConnectException) = write(JSONObject().put("problem", "Health Connect didn't answer: ${e.message}"))
        }
        try {
            health.aggregateGroupByPeriod(AggregateRecordsRequest.Builder<Long>(days).addAggregationType(total).build(), Period.ofDays(1), mainExecutor, done)
        } catch (e: RuntimeException) {
            write(JSONObject().put("problem", "Health Connect didn't answer: ${e.message}"))
        }
    }

    private fun write(what: JSONObject) {
        val new = File(filesDir, "steps.new")
        new.writeText(what.toString())
        new.renameTo(File(filesDir, "steps.json"))
    }
    private companion object {
        const val CAMERA = 4712
        const val GALLERY = 4713
    }
}
