package app.smartcontrol.mobile.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

// Small icons drawn with paths, so the app needs no icon library. Each takes the colour to draw in.

@Composable
fun PlayIcon(color: Color, size: Dp = 24.dp) {
    Canvas(Modifier.size(size)) {
        val w = this.size.width
        val h = this.size.height
        val path = Path().apply {
            moveTo(w * 0.28f, h * 0.16f)
            lineTo(w * 0.84f, h * 0.5f)
            lineTo(w * 0.28f, h * 0.84f)
            close()
        }
        drawPath(path, color)
    }
}

@Composable
fun PauseIcon(color: Color, size: Dp = 24.dp) {
    Canvas(Modifier.size(size)) {
        val w = this.size.width
        val h = this.size.height
        val bar = Size(w * 0.2f, h * 0.68f)
        val radius = CornerRadius(w * 0.05f)
        drawRoundRect(color, Offset(w * 0.24f, h * 0.16f), bar, radius)
        drawRoundRect(color, Offset(w * 0.56f, h * 0.16f), bar, radius)
    }
}

@Composable
fun NextIcon(color: Color, size: Dp = 24.dp) {
    Canvas(Modifier.size(size)) {
        val w = this.size.width
        val h = this.size.height
        val path = Path().apply {
            moveTo(w * 0.16f, h * 0.2f)
            lineTo(w * 0.66f, h * 0.5f)
            lineTo(w * 0.16f, h * 0.8f)
            close()
        }
        drawPath(path, color)
        drawRoundRect(color, Offset(w * 0.7f, h * 0.2f), Size(w * 0.14f, h * 0.6f), CornerRadius(w * 0.04f))
    }
}

@Composable
fun PreviousIcon(color: Color, size: Dp = 24.dp) {
    Canvas(Modifier.size(size)) {
        val w = this.size.width
        val h = this.size.height
        val path = Path().apply {
            moveTo(w * 0.84f, h * 0.2f)
            lineTo(w * 0.34f, h * 0.5f)
            lineTo(w * 0.84f, h * 0.8f)
            close()
        }
        drawPath(path, color)
        drawRoundRect(color, Offset(w * 0.16f, h * 0.2f), Size(w * 0.14f, h * 0.6f), CornerRadius(w * 0.04f))
    }
}

@Composable
fun SpeakerIcon(color: Color, size: Dp = 24.dp) {
    Canvas(Modifier.size(size)) {
        val w = this.size.width
        val h = this.size.height
        val body = Path().apply {
            moveTo(w * 0.12f, h * 0.38f)
            lineTo(w * 0.32f, h * 0.38f)
            lineTo(w * 0.54f, h * 0.18f)
            lineTo(w * 0.54f, h * 0.82f)
            lineTo(w * 0.32f, h * 0.62f)
            lineTo(w * 0.12f, h * 0.62f)
            close()
        }
        drawPath(body, color)
        val stroke = Stroke(width = w * 0.08f, cap = StrokeCap.Round)
        drawArc(
            color = color,
            startAngle = -40f,
            sweepAngle = 80f,
            useCenter = false,
            topLeft = Offset(w * 0.46f, h * 0.3f),
            size = Size(w * 0.3f, h * 0.4f),
            style = stroke,
        )
        drawArc(
            color = color,
            startAngle = -45f,
            sweepAngle = 90f,
            useCenter = false,
            topLeft = Offset(w * 0.5f, h * 0.18f),
            size = Size(w * 0.4f, h * 0.64f),
            style = stroke,
        )
    }
}

@Composable
fun TvIcon(color: Color, size: Dp = 28.dp) {
    Canvas(Modifier.size(size)) {
        val w = this.size.width
        val h = this.size.height
        val stroke = Stroke(width = w * 0.08f, cap = StrokeCap.Round)
        drawRoundRect(
            color = color,
            topLeft = Offset(w * 0.1f, h * 0.18f),
            size = Size(w * 0.8f, h * 0.52f),
            cornerRadius = CornerRadius(w * 0.1f),
            style = stroke,
        )
        drawLine(color, Offset(w * 0.34f, h * 0.84f), Offset(w * 0.66f, h * 0.84f), w * 0.08f, StrokeCap.Round)
    }
}

@Composable
fun NowPlayingIcon(color: Color, size: Dp = 28.dp) {
    Canvas(Modifier.size(size)) {
        val w = this.size.width
        val h = this.size.height
        drawCircle(
            color = color,
            radius = w * 0.4f,
            center = Offset(w * 0.5f, h * 0.5f),
            style = Stroke(width = w * 0.08f),
        )
        val triangle = Path().apply {
            moveTo(w * 0.42f, h * 0.34f)
            lineTo(w * 0.68f, h * 0.5f)
            lineTo(w * 0.42f, h * 0.66f)
            close()
        }
        drawPath(triangle, color)
    }
}
