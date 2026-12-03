package app.smartcontrol.tv

import uniffi.sc_ffi.CommandStatus
import uniffi.sc_ffi.MediaAction
import uniffi.sc_ffi.PlatformHandler
import uniffi.sc_ffi.VolumeAction

/** Connects commands arriving from the phone to the Android APIs. Runs on a worker thread. */
class AndroidPlatformHandler(private val tracker: MediaTracker) : PlatformHandler {

    override fun mediaAction(sessionId: String?, action: MediaAction): CommandStatus =
        tracker.execute(sessionId, action)

    override fun volumeAction(action: VolumeAction): CommandStatus =
        tracker.executeVolume(action)
}
