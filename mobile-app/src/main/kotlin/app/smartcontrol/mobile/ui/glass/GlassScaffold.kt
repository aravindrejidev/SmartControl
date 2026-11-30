package app.smartcontrol.mobile.ui.glass

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import com.kyant.backdrop.backdrops.LayerBackdrop
import com.kyant.backdrop.backdrops.layerBackdrop
import com.kyant.backdrop.backdrops.rememberLayerBackdrop

/**
 * Screen container for Liquid Glass UI.
 *
 * Glass only looks like glass when there is something colourful behind it, so this draws a soft
 * coloured background and records it as a [LayerBackdrop]. Every glass component on the screen
 * refracts and blurs that backdrop.
 */
@Composable
fun GlassScaffold(
    modifier: Modifier = Modifier,
    content: @Composable BoxScope.(backdrop: LayerBackdrop) -> Unit,
) {
    val isLightTheme = !isSystemInDarkTheme()
    val backdrop = rememberLayerBackdrop()

    Box(modifier.fillMaxSize()) {
        Box(
            Modifier
                .layerBackdrop(backdrop)
                .fillMaxSize()
                .drawBehind { drawGlassBackground(isLightTheme) }
        )
        content(backdrop)
    }
}

private fun androidx.compose.ui.graphics.drawscope.DrawScope.drawGlassBackground(isLightTheme: Boolean) {
    val top = if (isLightTheme) Color(0xFFDCE8FF) else Color(0xFF0B1220)
    val bottom = if (isLightTheme) Color(0xFFFFE6F1) else Color(0xFF1A1346)
    drawRect(Brush.verticalGradient(listOf(top, bottom)))

    val radius = size.minDimension * 0.8f
    val blobs = listOf(
        Triple(Offset(size.width * 0.12f, size.height * 0.18f), Color(0xFF3D8BFF), 0.55f),
        Triple(Offset(size.width * 0.92f, size.height * 0.42f), Color(0xFFB45CFF), 0.45f),
        Triple(Offset(size.width * 0.25f, size.height * 0.88f), Color(0xFF2ED3A8), 0.40f),
    )
    for ((center, color, alpha) in blobs) {
        val strength = if (isLightTheme) alpha * 0.55f else alpha
        drawCircle(
            brush = Brush.radialGradient(
                colors = listOf(color.copy(alpha = strength), Color.Transparent),
                center = center,
                radius = radius,
            ),
            radius = radius,
            center = center,
        )
    }
}
