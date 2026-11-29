package app.smartcontrol.tv

import android.content.Context
import android.net.ConnectivityManager
import java.net.Inet4Address

/** The TV's IPv4 address on the active network (Wi-Fi or Ethernet), or null if offline. */
fun localIpv4(context: Context): String? {
    val connectivity = context.getSystemService(ConnectivityManager::class.java) ?: return null
    val network = connectivity.activeNetwork ?: return null
    val properties = connectivity.getLinkProperties(network) ?: return null
    return properties.linkAddresses
        .map { it.address }
        .firstOrNull { it is Inet4Address && !it.isLoopbackAddress }
        ?.hostAddress
}
