package app.smartcontrol.mobile.ui

import android.os.SystemClock
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.smartcontrol.mobile.MainViewModel
import app.smartcontrol.mobile.R
import app.smartcontrol.mobile.ui.glass.GlassCard
import app.smartcontrol.mobile.ui.glass.LiquidButton
import app.smartcontrol.mobile.ui.glass.LiquidSlider
import com.kyant.backdrop.Backdrop
import kotlinx.coroutines.delay
import uniffi.sc_ffi.CommandStatus
import uniffi.sc_ffi.ConnectionState
import uniffi.sc_ffi.MediaAction
import uniffi.sc_ffi.MediaActionKind
import uniffi.sc_ffi.MediaSessionInfo
import uniffi.sc_ffi.PlaybackState
import uniffi.sc_ffi.VolumeInfo
import kotlin.math.roundToInt

/** The "Playing" tab: what the TV is playing, with transport and volume controls. */
@Composable
fun NowPlayingContent(viewModel: MainViewModel, backdrop: Backdrop) {
    val isLightTheme = !isSystemInDarkTheme()
    val contentColor = if (isLightTheme) Color.Black else Color.White

    val connection by viewModel.connection.collectAsState()
    val tv by viewModel.tv.collectAsState()
    val notice by viewModel.notice.collectAsState()

    LaunchedEffect(notice) {
        if (notice != null) {
            delay(4_000)
            viewModel.clearNotice()
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .safeDrawingPadding()
            .padding(start = 24.dp, top = 24.dp, end = 24.dp, bottom = 112.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        BasicText(
            text = stringResource(R.string.now_playing_title),
            style = TextStyle(contentColor, 32.sp, FontWeight.Bold),
        )

        val state = tv
        if (connection !is ConnectionState.Connected || state == null) {
            MessageCard(backdrop, stringResource(R.string.np_connect_first), contentColor)
        } else {
            val session = state.sessions.firstOrNull { it.id == state.primary }
                ?: state.sessions.firstOrNull()
            if (session == null) {
                val message = if (state.capabilities.mediaSessions) {
                    stringResource(R.string.np_nothing_playing)
                } else {
                    stringResource(R.string.np_no_access)
                }
                MessageCard(backdrop, message, contentColor)
            } else {
                PlayerCard(session, backdrop, viewModel, contentColor)
            }
            VolumeCard(state.volume, backdrop, viewModel, contentColor)
        }

        notice?.let { status ->
            val text = noticeText(status)
            if (text != null) {
                BasicText(text = text, style = TextStyle(contentColor.copy(0.85f), 14.sp))
            }
        }
    }
}

@Composable
private fun MessageCard(backdrop: Backdrop, message: String, contentColor: Color) {
    GlassCard(backdrop, Modifier.fillMaxWidth()) {
        BasicText(
            text = message,
            modifier = Modifier.padding(20.dp),
            style = TextStyle(contentColor.copy(0.9f), 16.sp),
        )
    }
}

@Composable
private fun PlayerCard(
    session: MediaSessionInfo,
    backdrop: Backdrop,
    viewModel: MainViewModel,
    contentColor: Color,
) {
    val accentColor = if (isSystemInDarkTheme()) Color(0xFF0091FF) else Color(0xFF0088FF)
    val playing = session.playback == PlaybackState.PLAYING
    val durationMs = session.durationMs?.toLong() ?: 0L

    // The TV sends the position once in a while; in between we advance it ourselves.
    val receivedAt = remember(session.id, session.positionMs, session.speed, session.playback) {
        SystemClock.elapsedRealtime()
    }
    var now by remember { mutableLongStateOf(receivedAt) }
    LaunchedEffect(receivedAt, playing) {
        while (playing) {
            now = SystemClock.elapsedRealtime()
            delay(250)
        }
    }
    val elapsed = (now - receivedAt).coerceAtLeast(0L)
    val basePosition = session.positionMs.toLong()
    val position = if (playing) basePosition + (elapsed * session.speed).toLong() else basePosition

    fun supports(kind: MediaActionKind) = session.supported.isEmpty() || kind in session.supported

    GlassCard(backdrop, Modifier.fillMaxWidth()) {
        Column(
            modifier = Modifier.padding(24.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            BasicText(
                text = session.appLabel,
                style = TextStyle(contentColor.copy(0.6f), 13.sp, FontWeight.Medium),
            )
            BasicText(
                text = session.title ?: stringResource(R.string.np_unknown_title),
                style = TextStyle(contentColor, 24.sp, FontWeight.Bold),
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            val subtitle = listOfNotNull(session.artist, session.album).joinToString(" \u2022 ")
            if (subtitle.isNotEmpty()) {
                BasicText(
                    text = subtitle,
                    style = TextStyle(contentColor.copy(0.8f), 16.sp),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            if (session.playback == PlaybackState.BUFFERING) {
                BasicText(
                    text = stringResource(R.string.np_buffering),
                    style = TextStyle(contentColor.copy(0.6f), 13.sp),
                )
            }

            if (durationMs > 0 && supports(MediaActionKind.SEEK)) {
                SeekBar(session, position, durationMs, backdrop, viewModel, contentColor)
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceEvenly,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                val canPrevious = supports(MediaActionKind.PREVIOUS)
                LiquidButton(
                    onClick = { if (canPrevious) viewModel.media(session.id, MediaAction.Previous) },
                    backdrop = backdrop,
                    modifier = Modifier.alpha(if (canPrevious) 1f else 0.4f),
                ) { PreviousIcon(contentColor) }

                val canToggle = if (playing) supports(MediaActionKind.PAUSE) else supports(MediaActionKind.PLAY)
                LiquidButton(
                    onClick = {
                        if (canToggle) {
                            viewModel.media(session.id, if (playing) MediaAction.Pause else MediaAction.Play)
                        }
                    },
                    backdrop = backdrop,
                    modifier = Modifier
                        .width(96.dp)
                        .alpha(if (canToggle) 1f else 0.4f),
                    tint = accentColor,
                ) {
                    if (playing) PauseIcon(Color.White) else PlayIcon(Color.White)
                }

                val canNext = supports(MediaActionKind.NEXT)
                LiquidButton(
                    onClick = { if (canNext) viewModel.media(session.id, MediaAction.Next) },
                    backdrop = backdrop,
                    modifier = Modifier.alpha(if (canNext) 1f else 0.4f),
                ) { NextIcon(contentColor) }
            }
        }
    }
}

@Composable
private fun SeekBar(
    session: MediaSessionInfo,
    position: Long,
    durationMs: Long,
    backdrop: Backdrop,
    viewModel: MainViewModel,
    contentColor: Color,
) {
    // While the user drags, show their value; send the seek once they pause for a moment.
    var pendingValue by remember(session.id) { mutableStateOf<Float?>(null) }
    LaunchedEffect(pendingValue) {
        val target = pendingValue ?: return@LaunchedEffect
        delay(350)
        viewModel.seekTo(session.id, target.toLong())
        delay(1_500)
        if (pendingValue == target) pendingValue = null
    }

    val shown = (pendingValue ?: position.toFloat()).coerceIn(0f, durationMs.toFloat())
    val shownState = rememberUpdatedState(shown)

    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        // The slider fixes its range when created, so make a new one when the track changes.
        key(session.id, durationMs) {
            LiquidSlider(
                value = { shownState.value },
                onValueChange = { pendingValue = it },
                valueRange = 0f..durationMs.toFloat(),
                visibilityThreshold = 1_000f,
                backdrop = backdrop,
                modifier = Modifier.fillMaxWidth(),
            )
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            BasicText(
                text = formatTime(shown.toLong()),
                style = TextStyle(contentColor.copy(0.7f), 13.sp),
            )
            BasicText(
                text = formatTime(durationMs),
                style = TextStyle(contentColor.copy(0.7f), 13.sp),
            )
        }
    }
}

@Composable
private fun VolumeCard(
    volume: VolumeInfo,
    backdrop: Backdrop,
    viewModel: MainViewModel,
    contentColor: Color,
) {
    GlassCard(backdrop, Modifier.fillMaxWidth(), cornerRadius = 28.dp) {
        Row(
            modifier = Modifier.padding(horizontal = 20.dp, vertical = 18.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            SpeakerIcon(contentColor.copy(if (volume.muted) 0.4f else 1f))
            Spacer(Modifier.width(14.dp))
            if (volume.fixed || volume.max.toInt() <= 0) {
                BasicText(
                    text = stringResource(R.string.np_volume_fixed),
                    style = TextStyle(contentColor.copy(0.8f), 14.sp),
                )
            } else {
                VolumeSlider(volume, backdrop, viewModel)
            }
        }
    }
}

@Composable
private fun VolumeSlider(volume: VolumeInfo, backdrop: Backdrop, viewModel: MainViewModel) {
    val max = volume.max.toInt()
    var pendingValue by remember { mutableStateOf<Float?>(null) }
    LaunchedEffect(pendingValue) {
        val target = pendingValue ?: return@LaunchedEffect
        delay(120)
        viewModel.setVolume(target.roundToInt())
        delay(1_200)
        if (pendingValue == target) pendingValue = null
    }
    val shownState = rememberUpdatedState(pendingValue ?: volume.level.toInt().toFloat())

    key(max) {
        LiquidSlider(
            value = { shownState.value },
            onValueChange = { pendingValue = it },
            valueRange = 0f..max.toFloat(),
            visibilityThreshold = 0.01f,
            backdrop = backdrop,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

@Composable
private fun noticeText(status: CommandStatus): String? = when (status) {
    is CommandStatus.PermissionMissing -> stringResource(R.string.notice_permission)
    is CommandStatus.NoActiveSession -> stringResource(R.string.notice_no_session)
    is CommandStatus.Unsupported -> stringResource(R.string.notice_unsupported)
    is CommandStatus.Failed -> stringResource(R.string.notice_failed, status.message)
    else -> null
}

private fun formatTime(ms: Long): String {
    val totalSeconds = (ms / 1000).coerceAtLeast(0)
    val hours = totalSeconds / 3600
    val minutes = (totalSeconds % 3600) / 60
    val seconds = totalSeconds % 60
    return if (hours > 0) {
        "%d:%02d:%02d".format(hours, minutes, seconds)
    } else {
        "%d:%02d".format(minutes, seconds)
    }
}
