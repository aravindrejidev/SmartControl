package app.smartcontrol.tv

import android.content.Context
import android.service.notification.NotificationListenerService
import androidx.core.app.NotificationManagerCompat

/**
 * Never does anything itself. Android only lets an app read other apps' media sessions if it
 * has a notification listener enabled by the user, and this is that listener.
 */
class MediaListenerService : NotificationListenerService()

/** True once the user has switched on notification access for this app in the TV's settings. */
fun hasNotificationAccess(context: Context): Boolean =
    NotificationManagerCompat.getEnabledListenerPackages(context).contains(context.packageName)
