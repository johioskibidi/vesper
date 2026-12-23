package vesper.engine

import java.awt.BasicStroke
import java.awt.Color
import java.awt.Cursor
import java.awt.Dimension
import java.awt.Font
import java.awt.GradientPaint
import java.awt.Graphics
import java.awt.Graphics2D
import java.awt.LinearGradientPaint
import java.awt.RadialGradientPaint
import java.awt.RenderingHints
import java.awt.event.MouseAdapter
import java.awt.event.MouseEvent
import java.awt.event.MouseWheelEvent
import java.awt.geom.Ellipse2D
import java.awt.geom.Path2D
import java.awt.geom.Point2D
import java.awt.geom.RoundRectangle2D
import javax.swing.JComponent
import javax.swing.SwingUtilities
import javax.swing.Timer
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlin.math.sqrt

/**
 * Vesper Engine — Studio Scene Preview.
 * A 2D Java2D isometric preview of the voxel island. It is a Studio preview, not the game runtime
 * and not a 3D engine. Drag to orbit, scroll to zoom.
 */
class ViewportCanvas(
    val objects: List<SceneObject>,
    var selectedName: String = "Voxel Island"
) : JComponent() {
    var yaw = 0.72
    var pitch = 0.56
    var zoom = 34.0
    var autoRotate = true
    var grid = true
    var shade = true

    private var fpsAcc = 60.0
    private var lastFrame = System.nanoTime()
    private var dragging = false
    private var lastX = 0
    private var lastY = 0

    val orbitBtn = vpButton("Orbit")
    val gridBtn = vpButton("Grid")
    val shadeBtn = vpButton("Shade")

    private val timer = Timer(33) { tick() }

    private val cubes: List<Cube> = buildIsland()

    init {
        isOpaque = false
        preferredSize = Dimension(600, 300)
        orbitBtn.toggled = true
        gridBtn.toggled = true
        shadeBtn.toggled = true
        orbitBtn.toolTipText = "Toggle auto-rotate"
        gridBtn.toolTipText = "Toggle ground grid"
        shadeBtn.toolTipText = "Toggle shading"
        add(orbitBtn)
        add(gridBtn)
        add(shadeBtn)
        orbitBtn.addActionListener { autoRotate = !autoRotate; orbitBtn.toggled = autoRotate }
        gridBtn.addActionListener { grid = !grid; gridBtn.toggled = grid; repaint() }
        shadeBtn.addActionListener { shade = !shade; shadeBtn.toggled = shade; repaint() }

        val mouse = object : MouseAdapter() {
            override fun mousePressed(e: MouseEvent) {
                dragging = true
                lastX = e.x
                lastY = e.y
                cursor = Cursor.getPredefinedCursor(Cursor.MOVE_CURSOR)
            }

            override fun mouseReleased(e: MouseEvent) {
                dragging = false
                cursor = Cursor.getDefaultCursor()
            }

            override fun mouseDragged(e: MouseEvent) {
                if (!dragging) return
                val dx = e.x - lastX
                val dy = e.y - lastY
                lastX = e.x
                lastY = e.y
                yaw += dx * 0.008
                pitch = (pitch + dy * 0.006).coerceIn(0.16, 1.25)
                repaint()
            }

            override fun mouseWheelMoved(e: MouseWheelEvent) {
                zoom = (zoom * (if (e.wheelRotation > 0) 0.93 else 1.07)).coerceIn(16.0, 72.0)
                repaint()
            }
        }
        addMouseListener(mouse)
        addMouseMotionListener(mouse)
        addMouseWheelListener(mouse)
    }

    private fun vpButton(text: String): PillButton = PillButton(
        text,
        fill = Color(8, 16, 34, 215),
        hoverFill = Color(16, 30, 58, 235),
        fg = Color(0xbcd0ef),
        stroke = Palette.line2,
        radius = 7,
        padX = 9,
        padY = 4,
        font = uiFont(10, true),
        selectedFill = Color(0x1d4ed8),
        selectedStroke = Color(0x60a5fa)
    )

    override fun addNotify() {
        super.addNotify()
        lastFrame = System.nanoTime()
        timer.start()
    }

    override fun removeNotify() {
        timer.stop()
        super.removeNotify()
    }

    private fun tick() {
        val now = System.nanoTime()
        val dtMs = ((now - lastFrame) / 1_000_000.0).coerceIn(0.0, 50.0)
        lastFrame = now
        if (dtMs > 0.0) fpsAcc = fpsAcc * 0.92 + (1000.0 / dtMs) * 0.08
        if (autoRotate && !dragging) yaw += dtMs * 0.00016
        repaint()
    }

    fun resetCamera() {
        yaw = 0.72
        pitch = 0.56
        zoom = 34.0
        repaint()
    }

    fun fitCamera() {
        val w = if (width > 0) width else 600
        val h = if (height > 0) height else 300
        zoom = (min(w, h) / 9.2).coerceIn(20.0, 52.0)
        repaint()
    }

    override fun doLayout() {
        var x = width - 12
        val y = height - 12
        for (b in listOf(shadeBtn, gridBtn, orbitBtn)) {
            val pref = b.preferredSize
            x -= pref.width
            b.setBounds(x, y - pref.height, pref.width, pref.height)
            x -= 6
        }
    }

    /* ---------------- geometry ---------------- */

    private data class P(val x: Double, val y: Double, val depth: Double)
    private data class Cube(val x: Double, val y: Double, val z: Double, val color: String, val alpha: Double = 1.0)

    private fun project(x: Double, y: Double, z: Double, w: Double, h: Double): P {
        val cy = cos(yaw)
        val sy = sin(yaw)
        val X = x * cy - z * sy
        val Z = x * sy + z * cy
        val cp = cos(pitch)
        val sp = sin(pitch)
        val Y = y * cp - Z * sp
        val depth = y * sp + Z * cp
        return P(w / 2.0 + X * zoom, h * 0.56 - Y * zoom, depth)
    }

    private fun buildIsland(): List<Cube> {
        val out = mutableListOf<Cube>()
        val topColors = listOf("#22c55e", "#16a34a", "#4ade80", "#15803d", "#2dd4bf")
        for (x in -4..4) {
            for (z in -4..4) {
                val d = sqrt((x * x + z * z).toDouble())
                if (d > 4.45) continue
                val h = max(0.0, Math.round(sin(x * 0.9 + 1) * 0.7 + cos(z * 0.8) * 0.7 + 0.9).toDouble()).toInt()
                val pool = abs(x - 2) <= 1 && abs(z - 2) <= 1
                if (pool) {
                    out.add(Cube(x.toDouble(), -0.05, z.toDouble(), "#38bdf8", 0.72))
                    out.add(Cube(x.toDouble(), -1.02, z.toDouble(), "#334155"))
                    continue
                }
                for (y in 0..h) {
                    val isTop = y == h
                    var color = topColors[abs(x * 3 + z * 5 + y) % topColors.size]
                    if (!isTop) color = if (y == h - 1) "#92643a" else "#6b4a2f"
                    out.add(Cube(x.toDouble(), y * 0.98, z.toDouble(), color))
                }
                if (d > 3.25) out.add(Cube(x.toDouble(), -1.02, z.toDouble(), "#475569"))
            }
        }
        // Tree trunk + autumn leaves (static preview accents)
        out.add(Cube(-2.0, 0.95, -1.0, "#7c4a23"))
        out.add(Cube(-2.0, 1.90, -1.0, "#7c4a23"))
        out.add(Cube(-2.0, 2.80, -1.0, "#f97316"))
        out.add(Cube(-3.0, 2.80, -1.0, "#fb923c"))
        out.add(Cube(-1.0, 2.80, -1.0, "#ea580c"))
        out.add(Cube(-2.0, 2.80, -2.0, "#f59e0b"))
        out.add(Cube(-2.0, 2.80, 0.0, "#fb923c"))
        out.add(Cube(-2.0, 3.55, -1.0, "#fbbf24"))
        return out
    }

    private fun shade(c: Color, f: Double, alpha: Double = 1.0): Color {
        val r = (c.red * f).roundToInt().coerceIn(0, 255)
        val g = (c.green * f).roundToInt().coerceIn(0, 255)
        val b = (c.blue * f).roundToInt().coerceIn(0, 255)
        val a = (alpha * 255).roundToInt().coerceIn(0, 255)
        return Color(r, g, b, a)
    }

    private fun rgba(r: Int, g: Int, b: Int, a: Double): Color = Palette.rgba(r, g, b, a)

    /* ---------------- drawing ---------------- */

    override fun paintComponent(g: Graphics) {
        val g2 = g.create() as Graphics2D
        g2.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON)
        g2.setRenderingHint(RenderingHints.KEY_TEXT_ANTIALIASING, RenderingHints.VALUE_TEXT_ANTIALIAS_ON)
        g2.setRenderingHint(RenderingHints.KEY_STROKE_CONTROL, RenderingHints.VALUE_STROKE_PURE)
        val w = width.toDouble()
        val h = height.toDouble()
        if (w < 10 || h < 10) { g2.dispose(); return }

        val oldClip = g2.clip
        g2.clip(RoundRectangle2D.Float(0f, 0f, width.toFloat(), height.toFloat(), 10f, 10f))

        // background
        g2.paint = LinearGradientPaint(
            0f, 0f, 0f, height.toFloat(),
            floatArrayOf(0f, 0.55f, 1f),
            arrayOf(Color(0x0f1a35), Color(0x070d1a), Color(0x05090f))
        )
        g2.fillRect(0, 0, width, height)

        if (grid) drawGrid(g2, w, h)

        val now = System.currentTimeMillis().toDouble()
        val items = mutableListOf<Pair<Double, Any>>()
        for (c in cubes) {
            val p = project(c.x, c.y + 1.35, c.z, w, h)
            items.add(Pair(p.depth, c as Any))
        }
        for (o in objects) {
            if (o.id == "island" || o.id == "ground") continue
            val p = project(o.pos[0], o.pos[1], o.pos[2], w, h)
            items.add(Pair(p.depth + 0.01, o as Any))
        }
        items.sortBy { it.first }

        for ((_, item) in items) {
            if (item is Cube) {
                drawCube(g2, w, h, item.x, item.y + 1.35, item.z, 0.94, item.color, item.alpha,
                    if (shade) rgba(4, 10, 20, 0.18) else null)
            } else if (item is SceneObject) {
                drawMarker(g2, w, h, item, now)
            }
        }

        // soft fog at bottom
        g2.paint = GradientPaint(0f, height - 44f, Color(6, 10, 20, 0), 0f, height.toFloat(), Color(6, 10, 20, 140))
        g2.fillRect(0, height - 44, width, 44)

        // overlays
        g2.font = uiFont(11, true)
        g2.color = Color(0x9fb3d4)
        g2.drawString("Perspective · Grid 0.5 m · $selectedName", 14, 22)

        val fpsText = "${fpsAcc.roundToInt()} FPS"
        val fpsFont = uiFont(10, true)
        g2.font = fpsFont
        val fm = g2.fontMetrics
        val bw = fm.stringWidth(fpsText) + 16
        val bx = width - 14 - bw
        g2.color = Color(7, 17, 32, 190)
        g2.fill(RoundRectangle2D.Float(bx.toFloat(), 10f, bw.toFloat(), 20f, 10f, 10f))
        g2.color = rgba(56, 189, 248, 0.28)
        g2.stroke = BasicStroke(1f)
        g2.draw(RoundRectangle2D.Float(bx + 0.5f, 10.5f, bw - 1f, 19f, 10f, 10f))
        g2.color = Color(0x86efac)
        g2.drawString(fpsText, bx + 8f, 24f)

        g2.font = uiFont(10, false)
        g2.color = Color(0x7389ac)
        g2.drawString("Drag to orbit · Scroll to zoom", 14, height - 16)

        g2.clip = oldClip
        g2.dispose()
    }

    private fun drawGrid(g: Graphics2D, w: Double, h: Double) {
        for (i in -12..12) {
            drawLine3(g, w, h, i.toDouble(), -1.58, -12.0, i.toDouble(), -1.58, 12.0, rgba(96, 165, 250, 0.08), 1f)
            drawLine3(g, w, h, -12.0, -1.58, i.toDouble(), 12.0, -1.58, i.toDouble(), rgba(96, 165, 250, 0.08), 1f)
        }
        var r = 3
        while (r <= 9) {
            val path = Path2D.Double()
            for (a in 0..32) {
                val ang = a / 32.0 * Math.PI * 2
                val p = project(cos(ang) * r, -1.57, sin(ang) * r, w, h)
                if (a == 0) path.moveTo(p.x, p.y) else path.lineTo(p.x, p.y)
            }
            g.color = rgba(56, 189, 248, 0.07)
            g.stroke = BasicStroke(1f)
            g.draw(path)
            r += 3
        }
        drawLine3(g, w, h, 0.0, -1.56, 0.0, 1.6, -1.56, 0.0, rgba(248, 113, 113, 0.5), 1.2f)
        drawLine3(g, w, h, 0.0, -1.56, 0.0, 0.0, -1.56, 1.6, rgba(74, 222, 128, 0.5), 1.2f)
        drawLine3(g, w, h, 0.0, -1.56, 0.0, 0.0, -0.2, 0.0, rgba(96, 165, 250, 0.5), 1.2f)
    }

    private fun drawLine3(g: Graphics2D, w: Double, h: Double, x1: Double, y1: Double, z1: Double, x2: Double, y2: Double, z2: Double, color: Color, width: Float, dash: FloatArray? = null) {
        val p1 = project(x1, y1, z1, w, h)
        val p2 = project(x2, y2, z2, w, h)
        g.color = color
        g.stroke = if (dash != null) BasicStroke(width, BasicStroke.CAP_BUTT, BasicStroke.JOIN_MITER, 10f, dash, 0f) else BasicStroke(width)
        g.draw(java.awt.geom.Line2D.Double(p1.x, p1.y, p2.x, p2.y))
    }

    private fun drawCube(g: Graphics2D, w: Double, h: Double, cx: Double, cy: Double, cz: Double, size: Double, colorHex: String, alpha: Double, stroke: Color?) {
        val s = size / 2.0
        val p = arrayOfNulls<P>(8)
        for (ix in 0..1) for (iy in 0..1) for (iz in 0..1) {
            p[ix * 4 + iy * 2 + iz] = project(cx + if (ix == 1) s else -s, cy + if (iy == 1) s else -s, cz + if (iz == 1) s else -s, w, h)
        }
        val faceIdx = arrayOf(
            intArrayOf(1, 3, 7, 5) to 1.24,
            intArrayOf(2, 3, 7, 6) to 0.82,
            intArrayOf(4, 6, 7, 5) to 0.98,
            intArrayOf(0, 1, 5, 4) to 0.72,
            intArrayOf(0, 2, 6, 4) to 0.64,
            intArrayOf(0, 1, 3, 2) to 0.55
        )
        data class Face(val pts: List<P>, val shade: Double, val depth: Double)
        val visible = mutableListOf<Face>()
        for ((idx, sh) in faceIdx) {
            val pts = idx.map { p[it]!! }
            val a = pts[0]
            val b = pts[1]
            val c = pts[2]
            val cross = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
            if (cross > 0) visible.add(Face(pts, sh, pts.sumOf { it.depth } / 4.0))
        }
        visible.sortBy { it.depth }
        val base = Palette.hex(colorHex)
        for (f in visible) {
            val factor = if (shade) f.shade else 1.0
            val path = Path2D.Double()
            path.moveTo(f.pts[0].x, f.pts[0].y)
            for (i in 1..3) path.lineTo(f.pts[i].x, f.pts[i].y)
            path.closePath()
            g.color = shade(base, factor, alpha)
            g.fill(path)
            if (stroke != null) {
                g.color = stroke
                g.stroke = BasicStroke(1f)
                g.draw(path)
            }
        }
    }

    private fun drawMarker(g: Graphics2D, w: Double, h: Double, obj: SceneObject, t: Double) {
        if (obj.hidden) return
        val x = obj.pos[0]
        val y = obj.pos[1]
        val z = obj.pos[2]
        when (obj.id) {
            "sun" -> {
                val p = project(x, y, z, w, h)
                val c = Point2D.Float(p.x.toFloat(), p.y.toFloat())
                val fr = java.awt.geom.Point2D.Float(p.x.toFloat(), p.y.toFloat())
                g.paint = RadialGradientPaint(fr, 34f, floatArrayOf(0f, 0.35f, 1f),
                    arrayOf(rgba(254, 240, 138, 0.95), rgba(251, 191, 36, 0.45), rgba(251, 191, 36, 0.0)))
                g.fill(Ellipse2D.Double(c.x - 34.0, c.y - 34.0, 68.0, 68.0))
                g.color = Color(0xfef9c3)
                g.fill(Ellipse2D.Double(c.x - 7.0, c.y - 7.0, 14.0, 14.0))
            }
            "camera" -> {
                val p = project(x, y, z, w, h)
                drawLine3(g, w, h, 0.0, 1.2, 0.0, x, y, z, rgba(167, 139, 250, 0.35), 1f, floatArrayOf(4f, 4f))
                val path = Path2D.Double()
                path.moveTo(p.x, p.y - 8.0)
                path.lineTo(p.x + 8.0, p.y + 6.0)
                path.lineTo(p.x - 8.0, p.y + 6.0)
                path.closePath()
                g.color = Palette.hex(obj.color)
                g.fill(path)
                g.color = Color(0xede9fe)
                g.stroke = BasicStroke(1f)
                g.draw(path)
            }
            "ground" -> {
                val corners = arrayOf(
                    doubleArrayOf(-4.7, -1.55, -4.7), doubleArrayOf(4.7, -1.55, -4.7),
                    doubleArrayOf(4.7, -1.55, 4.7), doubleArrayOf(-4.7, -1.55, 4.7)
                )
                for (i in 0..3) {
                    val a = corners[i]
                    val b = corners[(i + 1) % 4]
                    drawLine3(g, w, h, a[0], a[1], a[2], b[0], b[1], b[2], rgba(56, 189, 248, 0.18), 1f)
                }
            }
            "island" -> { }
            "spawn" -> {
                val bob = sin(t / 420.0) * 0.08
                drawCube(g, w, h, x, y + bob, z, 0.34, obj.color, 0.95, rgba(224, 242, 254, 0.75))
                drawCube(g, w, h, x, y + bob + 0.32, z, 0.18, "#a5f3fc", 0.95, rgba(224, 242, 254, 0.55))
                val p = project(x, y + 0.9 + bob, z, w, h)
                g.font = uiFont(10, true)
                val fm = g.fontMetrics
                val tw = fm.stringWidth(obj.name) + 16
                val rx = p.x - tw / 2.0
                val ry = p.y - 26.0
                val shape = RoundRectangle2D.Float(rx.toFloat(), ry.toFloat(), tw.toFloat(), 18f, 12f, 12f)
                g.color = rgba(7, 17, 32, 0.72)
                g.fill(shape)
                g.color = rgba(56, 189, 248, 0.45)
                g.stroke = BasicStroke(1f)
                g.draw(shape)
                g.color = Color(0xbae6fd)
                val tx = p.x - fm.stringWidth(obj.name) / 2.0
                g.drawString(obj.name, tx.toFloat(), (p.y - 13.5).toFloat())
            }
            "player" -> {
                val bob = sin(t / 520.0) * 0.05
                drawCube(g, w, h, x, y + bob, z, 0.46, obj.color, 1.0, rgba(254, 243, 199, 0.45))
                drawCube(g, w, h, x, y + bob + 0.42, z, 0.28, "#fcd34d", 1.0, rgba(254, 243, 199, 0.45))
                drawCube(g, w, h, x, y + bob + 0.68, z, 0.20, "#fde68a", 1.0, rgba(254, 243, 199, 0.45))
            }
            "tree" -> {
                val p = project(x, 2.9, z, w, h)
                val fr = Point2D.Float(p.x.toFloat(), p.y.toFloat())
                g.paint = RadialGradientPaint(fr, 26f, floatArrayOf(0f, 1f),
                    arrayOf(rgba(251, 146, 60, 0.4), rgba(251, 146, 60, 0.0)))
                g.fill(Ellipse2D.Double(p.x - 26.0, p.y - 26.0, 52.0, 52.0))
                drawCube(g, w, h, x, 0.9, z, 0.32, "#f97316", 0.9, rgba(255, 237, 213, 0.35))
            }
        }
    }
}

/** Small helper so Studio can run UI updates on the Swing event thread. */
fun onEdt(block: () -> Unit) {
    if (SwingUtilities.isEventDispatchThread()) block() else SwingUtilities.invokeLater(block)
}
