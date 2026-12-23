package vesper.engine

import com.formdev.flatlaf.FlatDarkLaf
import java.awt.BasicStroke
import java.awt.BorderLayout
import java.awt.Color
import java.awt.Cursor
import java.awt.Dimension
import java.awt.Font
import java.awt.GradientPaint
import java.awt.Graphics
import java.awt.Graphics2D
import java.awt.GraphicsEnvironment
import java.awt.RenderingHints
import java.awt.event.MouseAdapter
import java.awt.event.MouseEvent
import java.awt.geom.RoundRectangle2D
import javax.swing.BorderFactory
import javax.swing.JButton
import javax.swing.JComponent
import javax.swing.JLabel
import javax.swing.JPanel
import javax.swing.UIManager
import javax.swing.border.EmptyBorder

/** Vesper Engine — dark theme and shared Swing components. */
object Palette {
    val bg = Color(0x070b16)
    val bg2 = Color(0x0b1120)
    val panel = Color(0x0e1628)
    val panel2 = Color(0x111b31)
    val panel3 = Color(0x0a1222)
    val line = Color(0x1b2942)
    val line2 = Color(0x243553)
    val text = Color(0xe6edf9)
    val muted = Color(0x8ea1c2)
    val dim = Color(0x5f7396)
    val blue = Color(0x3b82f6)
    val sky = Color(0x38bdf8)
    val violet = Color(0x8b5cf6)
    val green = Color(0x34d399)
    val amber = Color(0xf59e0b)
    val red = Color(0xf87171)

    fun hex(s: String, fallback: Color = Color.GRAY): Color = try {
        Color.decode(s.trim())
    } catch (_: Exception) {
        fallback
    }

    fun rgba(r: Int, g: Int, b: Int, a: Double): Color =
        Color(r.coerceIn(0, 255), g.coerceIn(0, 255), b.coerceIn(0, 255), (a * 255).toInt().coerceIn(0, 255))

    fun withAlpha(c: Color, a: Double): Color = Color(c.red, c.green, c.blue, (a * 255).toInt().coerceIn(0, 255))
}

private var uiFamily: String? = null
private var monoFamily: String? = null

private fun pickFamily(candidates: List<String>, fallback: String): String {
    return try {
        val available = GraphicsEnvironment.getLocalGraphicsEnvironment().availableFontFamilyNames.toSet()
        candidates.firstOrNull { available.contains(it) } ?: fallback
    } catch (_: Exception) {
        fallback
    }
}

fun uiFont(size: Int, bold: Boolean = false): Font {
    val fam = uiFamily ?: pickFamily(listOf("Segoe UI", "Inter", "Noto Sans", "DejaVu Sans", "SansSerif"), Font.SANS_SERIF).also { uiFamily = it }
    return Font(fam, if (bold) Font.BOLD else Font.PLAIN, size)
}

fun monoFont(size: Int, bold: Boolean = false): Font {
    val fam = monoFamily ?: pickFamily(listOf("Cascadia Code", "JetBrains Mono", "Consolas", "DejaVu Sans Mono", "Monospaced"), Font.MONOSPACED).also { monoFamily = it }
    return Font(fam, if (bold) Font.BOLD else Font.PLAIN, size)
}

/** Font for small UI symbols (scene object glyphs). */
fun symbolFont(size: Int, bold: Boolean = false): Font {
    val fam = pickFamily(listOf("Segoe UI Symbol", "Segoe UI Emoji", "DejaVu Sans", "Dialog" ), Font.DIALOG)
    return Font(fam, if (bold) Font.BOLD else Font.PLAIN, size)
}

fun setupTheme() {
    FlatDarkLaf.setup()
    UIManager.put("Component.arc", 8)
    UIManager.put("Button.arc", 8)
    UIManager.put("TextComponent.arc", 8)
    UIManager.put("Component.focusWidth", 0)
    UIManager.put("Component.innerFocusWidth", 1)
    UIManager.put("Component.borderColor", Palette.line2)
    UIManager.put("Component.disabledBorderColor", Palette.line)
    UIManager.put("Component.focusedBorderColor", Palette.blue)
    UIManager.put("Panel.background", Palette.bg)
    UIManager.put("Viewport.background", Palette.bg)
    UIManager.put("Label.foreground", Palette.text)
    UIManager.put("Label.disabledForeground", Palette.dim)
    UIManager.put("Button.foreground", Palette.text)
    UIManager.put("Button.background", Color(0x0f1a30))
    UIManager.put("Button.disabledText", Palette.dim)
    UIManager.put("Button.disabledBackground", Color(0x0d1526))
    UIManager.put("TextField.background", Color(0x0a1325))
    UIManager.put("TextField.foreground", Palette.text)
    UIManager.put("TextField.caretForeground", Palette.text)
    UIManager.put("TextField.placeholderForeground", Palette.dim)
    UIManager.put("TextField.borderColor", Palette.line2)
    UIManager.put("PasswordField.background", Color(0x0a1325))
    UIManager.put("PasswordField.foreground", Palette.text)
    UIManager.put("PasswordField.caretForeground", Palette.text)
    UIManager.put("TextArea.background", Color(0x0a1325))
    UIManager.put("TextArea.foreground", Palette.text)
    UIManager.put("TextArea.caretForeground", Palette.text)
    UIManager.put("TextArea.inactiveBackground", Color(0x0a1325))
    UIManager.put("TextPane.background", Palette.panel)
    UIManager.put("TextPane.foreground", Palette.text)
    UIManager.put("TextPane.caretForeground", Palette.text)
    UIManager.put("EditorPane.background", Palette.panel)
    UIManager.put("EditorPane.foreground", Palette.text)
    UIManager.put("ComboBox.background", Color(0x0a1325))
    UIManager.put("ComboBox.foreground", Palette.text)
    UIManager.put("ComboBox.buttonBackground", Color(0x0a1325))
    UIManager.put("ComboBox.buttonArrowColor", Palette.muted)
    UIManager.put("ComboBox.selectionBackground", Color(0x1a2b4d))
    UIManager.put("ComboBox.selectionForeground", Color.WHITE)
    UIManager.put("PopupMenu.background", Color(0x0e1830))
    UIManager.put("PopupMenu.foreground", Palette.text)
    UIManager.put("PopupMenu.borderColor", Palette.line2)
    UIManager.put("MenuItem.background", Color(0x0e1830))
    UIManager.put("MenuItem.foreground", Color(0xd5e1f5))
    UIManager.put("MenuItem.selectionBackground", Color(0x1a2b4d))
    UIManager.put("MenuItem.selectionForeground", Color.WHITE)
    UIManager.put("MenuBar.background", Color(0x0b1324))
    UIManager.put("MenuBar.foreground", Color(0xb9c9e4))
    UIManager.put("MenuBar.borderColor", Palette.line)
    UIManager.put("Menu.background", Color(0x0b1324))
    UIManager.put("Menu.foreground", Color(0xb9c9e4))
    UIManager.put("Menu.selectionBackground", Color(0x172443))
    UIManager.put("Menu.selectionForeground", Color.WHITE)
    UIManager.put("MenuBar.selectionBackground", Color(0x172443))
    UIManager.put("CheckBox.background", Palette.panel)
    UIManager.put("CheckBox.foreground", Palette.text)
    UIManager.put("CheckBox.icon.background", Color(0x0a1325))
    UIManager.put("CheckBox.icon.borderColor", Palette.line2)
    UIManager.put("CheckBox.icon.selectedBackground", Palette.blue)
    UIManager.put("CheckBox.icon.selectedBorderColor", Palette.blue)
    UIManager.put("CheckBox.icon.checkmarkColor", Color.WHITE)
    UIManager.put("ScrollBar.width", 10)
    UIManager.put("ScrollBar.thumbArc", 999)
    UIManager.put("ScrollBar.thumbInsets", java.awt.Insets(2, 2, 2, 2))
    UIManager.put("ScrollBar.track", Palette.withAlpha(Palette.panel3, 0.0))
    UIManager.put("ScrollBar.thumb", Color(0x22324f))
    UIManager.put("ScrollBar.hoverThumbColor", Color(0x2f4468))
    UIManager.put("ScrollBar.pressedThumbColor", Color(0x3b557f))
    UIManager.put("ScrollPane.background", Palette.bg)
    UIManager.put("OptionPane.background", Palette.panel)
    UIManager.put("OptionPane.messageForeground", Palette.text)
    UIManager.put("ToolTip.background", Palette.panel2)
    UIManager.put("ToolTip.foreground", Palette.text)
    UIManager.put("ToolTip.borderColor", Palette.line2)
    UIManager.put("Separator.foreground", Palette.line)
    UIManager.put("List.background", Palette.bg)
    UIManager.put("List.foreground", Palette.text)
    UIManager.put("FileChooser.background", Palette.panel)
    UIManager.put("Label.accordionForeground", Palette.text)
}

/** A JButton with a rounded custom background, hover state, and optional toggle state. */
open class PillButton(
    text: String = "",
    var fill: Color? = Color(0x0f1a30),
    var hoverFill: Color? = Color(0x15233f),
    var fg: Color = Color(0xdbe6f8),
    var stroke: Color? = Palette.line2,
    var radius: Int = 8,
    padX: Int = 12,
    padY: Int = 6,
    font: Font = uiFont(12, true),
    var selectedFill: Color? = Color(0x1c3a6b),
    var selectedStroke: Color? = Palette.blue
) : JButton(text) {
    var toggled: Boolean = false
        set(v) { field = v; repaint() }
    private var hover = false

    init {
        isContentAreaFilled = false
        isOpaque = false
        isBorderPainted = false
        isFocusPainted = false
        isRolloverEnabled = true
        foreground = fg
        this.font = font
        cursor = Cursor.getPredefinedCursor(Cursor.HAND_CURSOR)
        border = EmptyBorder(padY, padX, padY, padX)
        addMouseListener(object : MouseAdapter() {
            override fun mouseEntered(e: MouseEvent) { hover = true; repaint() }
            override fun mouseExited(e: MouseEvent) { hover = false; repaint() }
        })
    }

    override fun paintComponent(g: Graphics) {
        val g2 = g.create() as Graphics2D
        g2.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON)
        val w = width.toFloat()
        val h = height.toFloat()
        val shape = RoundRectangle2D.Float(0.5f, 0.5f, w - 1f, h - 1f, radius * 2f, radius * 2f)
        val bg = when {
            !isEnabled -> fill?.darker() ?: selectedFill?.darker()
            toggled -> selectedFill ?: fill
            hover -> hoverFill ?: fill
            else -> fill
        }
        if (bg != null) {
            g2.color = bg
            g2.fill(shape)
        }
        val sc = when {
            !isEnabled -> stroke?.darker()
            toggled -> selectedStroke
            hover -> stroke?.brighter()
            else -> stroke
        }
        if (sc != null) {
            g2.color = sc
            g2.stroke = BasicStroke(1f)
            g2.draw(shape)
        }
        g2.dispose()
        super.paintComponent(g)
    }
}

/** Small uppercase tag (e.g. STUDIO PREVIEW, HIERARCHY). */
class Chip(text: String, fg: Color = Color(0x7dd3fc), bg: Color = Palette.rgba(56, 189, 248, 0.10), border: Color = Palette.rgba(56, 189, 248, 0.28)) : JLabel(text) {
    private val bgColor = bg
    private val borderColor = border

    init {
        isOpaque = false
        foreground = fg
        font = uiFont(9, true)
        this.border = EmptyBorder(2, 7, 2, 7)
    }

    override fun paintComponent(g: Graphics) {
        val g2 = g.create() as Graphics2D
        g2.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON)
        g2.color = bgColor
        g2.fill(RoundRectangle2D.Float(0f, 0f, width.toFloat(), height.toFloat(), height.toFloat(), height.toFloat()))
        g2.color = borderColor
        g2.draw(RoundRectangle2D.Float(0.5f, 0.5f, width - 1f, height - 1f, height.toFloat(), height.toFloat()))
        g2.dispose()
        super.paintComponent(g)
    }
}

/** Rounded dark card. */
open class RoundedPanel(var fill: Color, var radius: Int = 10, var stroke: Color? = null, pad: Int = 0) : JPanel() {
    init {
        isOpaque = false
        if (pad > 0) border = EmptyBorder(pad, pad, pad, pad)
    }

    override fun paintComponent(g: Graphics) {
        val g2 = g.create() as Graphics2D
        g2.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON)
        val shape = RoundRectangle2D.Float(0.5f, 0.5f, width - 1f, height - 1f, radius * 2f, radius * 2f)
        g2.color = fill
        g2.fill(shape)
        if (stroke != null) {
            g2.color = stroke
            g2.stroke = BasicStroke(1f)
            g2.draw(shape)
        }
        g2.dispose()
        super.paintComponent(g)
    }
}

/** Small text-only button used in pane headers. */
fun textButton(text: String, tooltip: String = "", onClick: () -> Unit): PillButton {
    val b = PillButton(text, fill = null, hoverFill = Color(0x182746), fg = Color(0x91a7ca), stroke = null,
        radius = 6, padX = 6, padY = 2, font = uiFont(10, true))
    if (tooltip.isNotEmpty()) b.toolTipText = tooltip
    b.addActionListener { onClick() }
    return b
}

/** Icon-only small button. */
fun iconButton(glyph: String, tooltip: String, onClick: () -> Unit): PillButton {
    val b = PillButton(glyph, fill = null, hoverFill = Color(0x182746), fg = Color(0x91a7ca), stroke = null,
        radius = 6, padX = 6, padY = 2, font = uiFont(11, false))
    b.toolTipText = tooltip
    b.addActionListener { onClick() }
    return b
}

/** Pane header: title, optional chip, optional right-side action components. */
fun paneHeader(title: String, chipText: String? = null, chip: Chip? = null, actions: List<JComponent> = emptyList()): JPanel {
    val header = object : JPanel(BorderLayout()) {
        override fun paintComponent(g: Graphics) {
            val g2 = g.create() as Graphics2D
            g2.paint = GradientPaint(0f, 0f, Color(0x101a30), 0f, height.toFloat(), Color(0x0d162a))
            g2.fillRect(0, 0, width, height)
            g2.color = Palette.line
            g2.fillRect(0, height - 1, width, 1)
            g2.dispose()
            super.paintComponent(g)
        }
    }
    header.isOpaque = false
    header.preferredSize = Dimension(10, 34)
    val left = JPanel().apply {
        isOpaque = false
        layout = javax.swing.BoxLayout(this, javax.swing.BoxLayout.X_AXIS)
        border = EmptyBorder(0, 11, 0, 0)
        add(JLabel(title.uppercase()).apply {
            foreground = Color(0x93a9cc)
            font = uiFont(10, true)
        })
        val c = chip ?: chipText?.let { Chip(it) }
        if (c != null) {
            add(javax.swing.Box.createHorizontalStrut(7))
            add(c)
        }
    }
    header.add(left, BorderLayout.WEST)
    if (actions.isNotEmpty()) {
        val right = JPanel().apply {
            isOpaque = false
            layout = javax.swing.BoxLayout(this, javax.swing.BoxLayout.X_AXIS)
            border = EmptyBorder(0, 0, 0, 7)
            for (a in actions) {
                add(a)
                add(javax.swing.Box.createHorizontalStrut(2))
            }
        }
        header.add(right, BorderLayout.EAST)
    }
    return header
}

fun label(text: String, size: Int = 12, color: Color = Palette.text, bold: Boolean = false): JLabel =
    JLabel(text).apply { foreground = color; font = uiFont(size, bold) }

fun monoLabel(text: String, size: Int = 11, color: Color = Palette.muted): JLabel =
    JLabel(text).apply { foreground = color; font = monoFont(size) }

fun disabledField(text: String): javax.swing.JTextField = javax.swing.JTextField(text).apply {
    isEnabled = false
    isEditable = false
    font = uiFont(11)
    foreground = Color(0xa9bde0)
    disabledTextColor = Color(0xa9bde0)
    background = Color(0x0a1325)
    border = BorderFactory.createCompoundBorder(
        BorderFactory.createLineBorder(Palette.line),
        EmptyBorder(4, 7, 4, 7)
    )
}

fun styleField(field: javax.swing.text.JTextComponent, mono: Boolean = false, size: Int = 11) {
    field.font = if (mono) monoFont(size) else uiFont(size)
    field.foreground = Palette.text
    field.background = Color(0x0a1325)
    field.caretColor = Palette.text
    field.border = BorderFactory.createCompoundBorder(
        BorderFactory.createLineBorder(Palette.line2),
        EmptyBorder(4, 7, 4, 7)
    )
}
