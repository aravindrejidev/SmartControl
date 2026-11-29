package app.smartcontrol.mobile.data

import android.content.Context
import android.os.Build
import java.util.UUID
import uniffi.sc_ffi.Peer

/** Who this phone is, as shown to the TV. The id is generated once and kept. */
object DeviceIdentity {
    private const val PREFS = "smart_control"
    private const val KEY_DEVICE_ID = "device_id"
    const val APP_VERSION = "0.2.0"

    fun peer(context: Context): Peer {
        val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val id = prefs.getString(KEY_DEVICE_ID, null)
            ?: UUID.randomUUID().toString().also {
                prefs.edit().putString(KEY_DEVICE_ID, it).apply()
            }
        return Peer(
            deviceId = id,
            name = "${Build.MANUFACTURER} ${Build.MODEL}".trim(),
            model = Build.MODEL,
            osVersion = Build.VERSION.RELEASE,
            appVersion = APP_VERSION,
        )
    }
}
