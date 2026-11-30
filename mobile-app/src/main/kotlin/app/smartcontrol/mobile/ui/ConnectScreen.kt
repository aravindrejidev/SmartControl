package app.smartcontrol.mobile.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.smartcontrol.mobile.MainViewModel
import app.smartcontrol.mobile.R
import app.smartcontrol.mobile.ui.glass.GlassCard
import app.smartcontrol.mobile.ui.glass.GlassScaffold
import app.smartcontrol.mobile.ui.glass.GlassTextField
import app.smartcontrol.mobile.ui.glass.LiquidButton
import com.kyant.shapes.Capsule
import uniffi.sc_ffi.ConnectionState
import uniffi.sc_ffi.DisconnectReason
import uniffi.sc_ffi.engineVersion

private val Green = Color(0xFF2E9E5B)
private val Amber = Color(0xFFE0A100)
private val Grey = Color(0xFF8A8F98)

/** Manual IP connect screen, built on Liquid Glass. */
@Composable
fun ConnectScreen(viewModel: MainViewModel) {
    val isLightTheme = !isSystemInDarkTheme()
    val contentColor = if (isLightTheme) Color.Black else Color.White
    val accentColor = if (isLightTheme) Color(0xFF0088FF) else Color(0xFF0091FF)

    val state by viewModel.connection.collectAsState()
    val tv by viewModel.tv.collectAsState()

    var host by rememberSaveable { mutableStateOf(viewModel.savedHost) }
    var portText by rememberSaveable { mutableStateOf(viewModel.savedPort.toString()) }

    val port = portText.toIntOrNull()
    val canConnect = host.isNotBlank() && port != null && port in 1..65535
    val busy = state is ConnectionState.Connecting ||
        state is ConnectionState.Connected ||
        state is ConnectionState.Reconnecting
    val engine = remember { runCatching { engineVersion() }.getOrElse { "engine unavailable" } }

    GlassScaffold { backdrop ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .safeDrawingPadding()
                .padding(24.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            BasicText(
                text = stringResource(R.string.connect_title),
                style = TextStyle(contentColor, 32.sp, FontWeight.Bold),
            )

            StatusPill(state, contentColor)

            GlassCard(backdrop, Modifier.fillMaxWidth()) {
                Column(
                    modifier = Modifier.padding(20.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    tv?.let { peer ->
                        BasicText(
                            text = stringResource(R.string.tv_info, peer.name, peer.model ?: peer.osVersion),
                            style = TextStyle(contentColor, 16.sp, FontWeight.Medium),
                        )
                    }
                    GlassTextField(
                        value = host,
                        onValueChange = { host = it },
                        label = stringResource(R.string.field_tv_ip),
                        enabled = !busy,
                        keyboardType = KeyboardType.Uri,
                    )
                    GlassTextField(
                        value = portText,
                        onValueChange = { portText = it.filter(Char::isDigit).take(5) },
                        label = stringResource(R.string.field_port),
                        enabled = !busy,
                        keyboardType = KeyboardType.Number,
                    )
                }
            }

            if (busy) {
                LiquidButton(
                    onClick = { viewModel.disconnect() },
                    backdrop = backdrop,
                    modifier = Modifier.fillMaxWidth(),
                    surfaceColor = Color.White.copy(0.3f),
                ) {
                    BasicText(
                        text = stringResource(R.string.action_disconnect),
                        style = TextStyle(contentColor, 16.sp),
                    )
                }
            } else {
                LiquidButton(
                    onClick = { if (canConnect) port?.let { viewModel.connect(host, it) } },
                    backdrop = backdrop,
                    modifier = Modifier
                        .fillMaxWidth()
                        .alpha(if (canConnect) 1f else 0.4f),
                    tint = accentColor,
                ) {
                    BasicText(
                        text = stringResource(R.string.action_connect),
                        style = TextStyle(Color.White, 16.sp),
                    )
                }
            }

            BasicText(
                text = stringResource(R.string.hint_tv_ip),
                style = TextStyle(contentColor.copy(0.68f), 14.sp),
            )

            Spacer(modifier = Modifier.weight(1f))
            BasicText(text = engine, style = TextStyle(contentColor.copy(0.5f), 11.sp))
        }
    }
}

@Composable
private fun StatusPill(state: ConnectionState, contentColor: Color) {
    val (label, color) = describe(state)
    val reason = (state as? ConnectionState.Disconnected)?.let { reasonText(it.reason) }

    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(
            modifier = Modifier
                .clip(Capsule())
                .background(color.copy(alpha = 0.22f))
                .padding(horizontal = 14.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(modifier = Modifier.size(10.dp).background(color, CircleShape))
            Spacer(modifier = Modifier.width(8.dp))
            BasicText(text = label, style = TextStyle(contentColor, 14.sp, FontWeight.Medium))
        }
        if (reason != null) {
            BasicText(text = reason, style = TextStyle(contentColor.copy(0.8f), 14.sp))
        }
    }
}

@Composable
private fun describe(state: ConnectionState): Pair<String, Color> = when (state) {
    is ConnectionState.Connected -> stringResource(R.string.status_connected) to Green
    is ConnectionState.Connecting -> stringResource(R.string.status_connecting) to Amber
    is ConnectionState.Reconnecting -> stringResource(
        R.string.status_reconnecting,
        state.attempt.toInt(),
        ((state.nextInMs.toLong() + 999) / 1000).toInt(),
    ) to Amber
    is ConnectionState.Discovering -> stringResource(R.string.status_discovering) to Amber
    is ConnectionState.Pairing -> stringResource(R.string.status_pairing) to Amber
    is ConnectionState.Authenticating -> stringResource(R.string.status_authenticating) to Amber
    else -> stringResource(R.string.status_disconnected) to Grey
}

@Composable
private fun reasonText(reason: DisconnectReason): String? = when (reason) {
    is DisconnectReason.VersionMismatch -> stringResource(R.string.reason_version_mismatch)
    is DisconnectReason.Revoked -> stringResource(R.string.reason_revoked)
    is DisconnectReason.Busy -> stringResource(R.string.reason_busy)
    is DisconnectReason.ProtocolError -> reason.message
    else -> null
}
