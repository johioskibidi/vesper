package vesper.engine

import com.formdev.flatlaf.FlatClientProperties
import org.fife.ui.rsyntaxtextarea.RSyntaxTextArea
import org.fife.ui.rtextarea.RTextScrollPane
import java.awt.BasicStroke
import java.awt.BorderLayout
import java.awt.CardLayout
import java.awt.Color
import java.awt.Component
import java.awt.Cursor
import java.awt.Dimension
import java.awt.FlowLayout
import java.awt.Font
import java.awt.GradientPaint
import java.awt.Graphics
import java.awt.Graphics2D
import java.awt.GridLayout
import java.awt.Insets
import java.awt.RenderingHints
import java.awt.Toolkit
import java.awt.event.ActionEvent
import java.awt.event.InputEvent
import java.awt.event.KeyAdapter
import java.awt.event.KeyEvent
import java.awt.event.MouseAdapter
import java.awt.event.MouseEvent
import java.awt.geom.Path2D
import java.awt.geom.RoundRectangle2D
import java.awt.image.BufferedImage
import java.io.File
import java.nio.charset.StandardCharsets
import java.util.Base64
import javax.swing.BorderFactory
import javax.swing.Box
import javax.swing.BoxLayout
import javax.swing.JCheckBox
import javax.swing.JColorChooser
import javax.swing.JComboBox
import javax.swing.JComponent
import javax.swing.JFileChooser
import javax.swing.JFrame
import javax.swing.JLabel
import javax.swing.JMenu
import javax.swing.JMenuBar
import javax.swing.JMenuItem
import javax.swing.JOptionPane
import javax.swing.JPanel
import javax.swing.JPasswordField
import javax.swing.JScrollPane
import javax.swing.JTextArea
import javax.swing.JTextField
import javax.swing.JTextPane
import javax.swing.KeyStroke
import javax.swing.SwingUtilities
import javax.swing.border.EmptyBorder
import javax.swing.filechooser.FileNameExtensionFilter
import javax.swing.text.SimpleAttributeSet
import javax.swing.text.StyleConstants
import javax.swing.text.StyledDocument

/** Vesper Engine — main Studio window (Kotlin desktop app). No local web server, no browser. */
class StudioFrame(
    var project: Project,
    val mode: String,
    val vesperExe: String
) : JFrame() {
    private data class FileState(var content: String, var saved: String, var shownDirty: Boolean = false)
    private data class Bubble(val role: String, val text: String, val meta: String = "")

    private val objects: List<SceneObject> = defaultSceneObjects()
    private var selectedId = "island"

    private val files = mutableMapOf<String, FileState>()
    private val openTabs = mutableListOf<String>()
    private var activeFile: String? = null
    private var loadingEditor = false

    private var ai = AiConfigStore.load()
    private val chatHistory = mutableListOf<ChatTurn>()
    private val bubbles = mutableListOf<Bubble>()
    private val aiFiles = mutableListOf<AiFile>()
    private val aiImages = mutableListOf<AiImage>()
    private var aiBusy = false
    private var runBusy = false
    private var buildBusy = false

    // UI state
    private lateinit var editor: RSyntaxTextArea
    private lateinit var editorScroll: RTextScrollPane
    private lateinit var editorCards: JPanel
    private lateinit var tabsRow: JPanel
    private lateinit var fileRowsPanel: JPanel
    private lateinit var sceneRowsPanel: JPanel
    private lateinit var inspectorBody: JPanel
    private lateinit var viewport: ViewportCanvas
    private lateinit var terminal: JTextPane
    private lateinit var statusFile: JLabel
    private lateinit var statusPos: JLabel
    private lateinit var statusEngine: JLabel
    private lateinit var projectNameTop: JLabel
    private lateinit var modeBadge: Chip
    private lateinit var runBtn: PillButton
    private lateinit var buildBtn: PillButton
    private lateinit var aiToggleBtn: PillButton
    private lateinit var aiPanel: JPanel
    private lateinit var chatPane: JTextPane
    private lateinit var chatScroll: JScrollPane
    private lateinit var attachBar: JPanel
    private lateinit var baseField: JTextField
    private lateinit var keyField: JPasswordField
    private lateinit var modelField: JTextField
    private lateinit var protocolCombo: JComboBox<String>
    private lateinit var reasoningCombo: JComboBox<String>
    private lateinit var aiStatus: JTextArea
    private lateinit var aiHint: JLabel
    private lateinit var sendBtn: PillButton
    private lateinit var promptArea: JTextArea
    private lateinit var sendActiveFile: JCheckBox
    private lateinit var fetchModelsBtn: PillButton
    private lateinit var keyToggleBtn: PillButton
    private lateinit var clearChatBtn: PillButton
    private var fetchedModels: List<String> = emptyList()

    init {
        title = "${project.name} — Vesper Engine Studio"
        defaultCloseOperation = DISPOSE_ON_CLOSE
        minimumSize = Dimension(1100, 700)
        setSize(1600, 1000)
        setLocationRelativeTo(null)
        iconImages = listOf(appIcon(16), appIcon(32), appIcon(64), appIcon(128))
        setupUi()
        loadInitialFiles()
        refreshAll()
        addTerminalBootLines()
        welcomeAiMessages()
        SwingUtilities.invokeLater {
            if (width < 1250) setAiVisible(false)
        }
    }

    /* ======================= layout ======================= */

    private fun setupUi() {
        val root = JPanel(BorderLayout())
        root.background = Palette.bg
        contentPane = root

        jMenuBar = buildMenuBar()
        root.add(buildTopBar(), BorderLayout.NORTH)
        root.add(buildWorkspace(), BorderLayout.CENTER)
        root.add(buildStatusBar(), BorderLayout.SOUTH)
    }

    private fun buildTopBar(): JComponent {
        val bar = object : JPanel(BorderLayout()) {
            override fun paintComponent(g: Graphics) {
                val g2 = g.create() as Graphics2D
                g2.paint = GradientPaint(0f, 0f, Color(0x101b32), 0f, height.toFloat(), Color(0x0b1324))
                g2.fillRect(0, 0, width, height)
                g2.color = Palette.line
                g2.fillRect(0, height - 1, width, 1)
                g2.dispose()
            }
        }
        bar.isOpaque = false
        bar.preferredSize = Dimension(10, 56)
        bar.border = EmptyBorder(0, 14, 0, 14)

        // Brand
        val brand = JPanel()
        brand.isOpaque = false
        brand.layout = BoxLayout(brand, BoxLayout.X_AXIS)
        val logo = object : JComponent() {
            init { preferredSize = Dimension(34, 34); maximumSize = Dimension(34, 34); alignmentY = Component.CENTER_ALIGNMENT }
            override fun paintComponent(g: Graphics) {
                val g2 = g.create() as Graphics2D
                g2.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON)
                g2.paint = GradientPaint(0f, 0f, Color(0x67e8f9), width.toFloat(), height.toFloat(), Color(0x8b5cf6))
                g2.fill(RoundRectangle2D.Float(0f, 0f, width.toFloat(), height.toFloat(), 20f, 20f))
                g2.color = Color(255, 255, 255, 70)
                g2.stroke = BasicStroke(1f)
                g2.draw(RoundRectangle2D.Float(0.5f, 0.5f, width - 1f, height - 1f, 20f, 20f))
                g2.color = Color(0x04121f)
                g2.font = uiFont(18, true)
                val fm = g2.fontMetrics
                g2.drawString("V", (width - fm.stringWidth("V")) / 2, (height + fm.ascent - fm.descent) / 2)
                g2.dispose()
            }
        }
        brand.add(logo)
        brand.add(Box.createHorizontalStrut(10))
        val brandText = JPanel()
        brandText.isOpaque = false
        brandText.layout = BoxLayout(brandText, BoxLayout.Y_AXIS)
        brandText.alignmentY = Component.CENTER_ALIGNMENT
        val titleRow = JPanel(FlowLayout(FlowLayout.LEFT, 6, 0))
        titleRow.isOpaque = false
        titleRow.add(label("Vesper Engine", 15, Palette.text, true))
        titleRow.add(Chip("v$ENGINE_VERSION", fg = Color(0x7dd3fc)))
        brandText.add(titleRow)
        brandText.add(label("NATIVE AOT GAME & APP STUDIO · KOTLIN", 9, Palette.dim, false))
        brand.add(brandText)
        bar.add(brand, BorderLayout.WEST)

        // Center: project chip
        val center = JPanel(FlowLayout(FlowLayout.LEFT, 14, 0))
        center.isOpaque = false
        center.border = EmptyBorder(12, 12, 12, 0)
        val chip = RoundedPanel(Color(0x0a1325), 9, Palette.line)
        chip.layout = BoxLayout(chip, BoxLayout.X_AXIS)
        chip.border = EmptyBorder(7, 12, 7, 12)
        chip.add(object : JComponent() {
            init { preferredSize = Dimension(8, 8); maximumSize = Dimension(8, 8); alignmentY = Component.CENTER_ALIGNMENT }
            override fun paintComponent(g: Graphics) {
                val g2 = g.create() as Graphics2D
                g2.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON)
                g2.color = Palette.green
                g2.fillOval(0, 0, 8, 8)
                g2.dispose()
            }
        })
        chip.add(Box.createHorizontalStrut(8))
        projectNameTop = label(project.name, 13, Palette.text, true)
        projectNameTop.alignmentY = Component.CENTER_ALIGNMENT
        chip.add(projectNameTop)
        chip.add(Box.createHorizontalStrut(9))
        modeBadge = if (mode == "development") {
            Chip("DEVELOPMENT", fg = Color(0xfcd34d), bg = Palette.rgba(245, 158, 11, 0.12), border = Palette.rgba(245, 158, 11, 0.4))
        } else {
            Chip("PRODUCTION", fg = Color(0xc4b5fd), bg = Palette.rgba(139, 92, 246, 0.14), border = Palette.rgba(139, 92, 246, 0.35))
        }
        modeBadge.alignmentY = Component.CENTER_ALIGNMENT
        chip.add(modeBadge)
        center.add(chip)
        bar.add(center, BorderLayout.CENTER)

        // Toolbar
        val toolbar = JPanel(FlowLayout(FlowLayout.RIGHT, 7, 0))
        toolbar.isOpaque = false
        toolbar.border = EmptyBorder(11, 0, 11, 0)
        val saveBtn = PillButton("Save", padX = 12, padY = 8)
        saveBtn.toolTipText = "Save active file (Ctrl+S)"
        saveBtn.addActionListener { saveActiveFile() }
        runBtn = PillButton("▶ Run", fill = Color(0x2563eb), hoverFill = Color(0x3b82f6), fg = Color.WHITE, stroke = Color(0x3b82f6), padX = 13, padY = 8)
        runBtn.toolTipText = "Run the project headless and show output (F5)"
        runBtn.addActionListener { runProject() }
        buildBtn = PillButton("Build", fill = Color(0x5b2bd6), hoverFill = Color(0x6d3ee8), fg = Color.WHITE, stroke = Palette.violet, padX = 13, padY = 8)
        buildBtn.toolTipText = "Build APK + Windows installer + macOS DMG + Linux tar.gz (Ctrl+B)"
        buildBtn.addActionListener { buildProject() }
        val newBtn = PillButton("+ File", padX = 12, padY = 8)
        newBtn.toolTipText = "Create a new .vsp file (Ctrl+N)"
        newBtn.addActionListener { newFileFlow() }
        aiToggleBtn = PillButton("AI", padX = 12, padY = 8)
        aiToggleBtn.toolTipText = "Show or hide the AI panel"
        aiToggleBtn.toggled = true
        aiToggleBtn.addActionListener { setAiVisible(!aiPanel.isVisible) }
        toolbar.add(saveBtn)
        toolbar.add(runBtn)
        toolbar.add(buildBtn)
        toolbar.add(newBtn)
        toolbar.add(aiToggleBtn)
        bar.add(toolbar, BorderLayout.EAST)
        return bar
    }

    private fun buildMenuBar(): JMenuBar {
        val bar = JMenuBar()
        bar.background = Color(0x0b1324)
        bar.border = BorderFactory.createCompoundBorder(
            BorderFactory.createMatteBorder(0, 0, 1, 0, Palette.line),
            EmptyBorder(0, 6, 0, 0)
        )
        fun item(menu: JMenu, text: String, accel: String? = null, action: () -> Unit) {
            val it = JMenuItem(text)
            it.font = uiFont(12)
            if (accel != null) it.accelerator = KeyStroke.getKeyStroke(accel)
            it.addActionListener { action() }
            menu.add(it)
        }
        val fileMenu = JMenu("File").apply { font = uiFont(12) }
        item(fileMenu, "New file…", "ctrl N") { newFileFlow() }
        item(fileMenu, "Save file", "ctrl S") { saveActiveFile() }
        item(fileMenu, "Save project") { saveProjectAction() }
        fileMenu.addSeparator()
        item(fileMenu, "Rename project…") { renameProject() }
        item(fileMenu, "Reload project from disk") { reloadFromDisk() }
        bar.add(fileMenu)

        val editMenu = JMenu("Edit").apply { font = uiFont(12) }
        item(editMenu, "Trim trailing spaces in file") { trimTrailingSpaces() }
        item(editMenu, "Save file", "ctrl S") { saveActiveFile() }
        bar.add(editMenu)

        val viewMenu = JMenu("View").apply { font = uiFont(12) }
        item(viewMenu, "Toggle AI panel") { setAiVisible(!aiPanel.isVisible) }
        item(viewMenu, "Reset preview camera") { viewport.resetCamera() }
        item(viewMenu, "Fit preview to window") { viewport.fitCamera() }
        item(viewMenu, "Toggle auto-rotate") { viewport.orbitBtn.doClick() }
        item(viewMenu, "Toggle ground grid") { viewport.gridBtn.doClick() }
        item(viewMenu, "Toggle shading") { viewport.shadeBtn.doClick() }
        bar.add(viewMenu)

        val runMenu = JMenu("Run").apply { font = uiFont(12) }
        item(runMenu, "Run headless", "F5") { runProject() }
        item(runMenu, "Build installers", "ctrl B") { buildProject() }
        bar.add(runMenu)

        val helpMenu = JMenu("Help").apply { font = uiFont(12) }
        item(helpMenu, "About Vesper Engine") { showAbout() }
        item(helpMenu, "Keyboard shortcuts") { showShortcuts() }
        item(helpMenu, "What is previewed vs real") { showLimits() }
        bar.add(helpMenu)

        return bar
    }

    private fun buildWorkspace(): JComponent {
        val workspace = JPanel(BorderLayout())
        workspace.background = Palette.bg
        workspace.add(buildExplorer(), BorderLayout.WEST)
        workspace.add(buildCenter(), BorderLayout.CENTER)
        workspace.add(buildEast(), BorderLayout.EAST)
        return workspace
    }

    /* ---------------- explorer ---------------- */

    private fun buildExplorer(): JComponent {
        val explorer = JPanel(BorderLayout())
        explorer.background = Palette.panel3
        explorer.preferredSize = Dimension(228, 10)
        explorer.border = BorderFactory.createMatteBorder(0, 0, 0, 1, Palette.line)
        val top = JPanel(BorderLayout())
        top.background = Palette.panel3
        val rootRow = JLabel("▾  ${project.name.uppercase()}")
        rootRow.font = uiFont(11, true)
        rootRow.foreground = Color(0xcfe0fb)
        rootRow.border = EmptyBorder(9, 11, 5, 11)
        top.add(rootRow, BorderLayout.CENTER)
        val north = JPanel(BorderLayout())
        north.background = Palette.panel3
        north.add(paneHeader("Explorer", actions = listOf(textButton("Reload", "Reload project") { reloadFromDisk() })), BorderLayout.NORTH)
        north.add(top, BorderLayout.SOUTH)
        explorer.add(north, BorderLayout.NORTH)

        fileRowsPanel = JPanel()
        fileRowsPanel.background = Palette.panel3
        fileRowsPanel.layout = BoxLayout(fileRowsPanel, BoxLayout.Y_AXIS)
        fileRowsPanel.border = EmptyBorder(2, 6, 8, 6)
        val treeScroll = JScrollPane(fileRowsPanel)
        treeScroll.border = null
        treeScroll.viewport.background = Palette.panel3
        treeScroll.horizontalScrollBarPolicy = JScrollPane.HORIZONTAL_SCROLLBAR_NEVER
        treeScroll.verticalScrollBar.unitIncrement = 16
        explorer.add(treeScroll, BorderLayout.CENTER)

        val south = JPanel()
        south.background = Palette.panel3
        south.layout = BoxLayout(south, BoxLayout.Y_AXIS)
        val assetsLabel = label("ASSETS", 9, Palette.dim, true)
        assetsLabel.border = EmptyBorder(8, 11, 4, 11)
        assetsLabel.alignmentX = Component.LEFT_ALIGNMENT
        south.add(assetsLabel)
        for ((name, color) in listOf("Grass block" to 0x22c55e, "Autumn leaves" to 0xf97316, "Water plane" to 0x38bdf8, "Sky gradient" to 0xa78bfa)) {
            val row = JPanel(FlowLayout(FlowLayout.LEFT, 7, 2))
            row.isOpaque = false
            row.alignmentX = Component.LEFT_ALIGNMENT
            row.border = EmptyBorder(0, 9, 0, 0)
            row.add(object : JComponent() {
                init { preferredSize = Dimension(11, 11) }
                override fun paintComponent(g: Graphics) {
                    val g2 = g.create() as Graphics2D
                    g2.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON)
                    g2.color = Color(color)
                    g2.fill(RoundRectangle2D.Float(0f, 0f, 11f, 11f, 4f, 4f))
                    g2.dispose()
                }
            })
            row.add(label(name, 11, Palette.muted))
            row.maximumSize = Dimension(Int.MAX_VALUE, 24)
            south.add(row)
        }
        val foot = JPanel(GridLayout(1, 2, 6, 0))
        foot.background = Palette.panel3
        foot.border = EmptyBorder(8, 8, 8, 8)
        foot.alignmentX = Component.LEFT_ALIGNMENT
        foot.maximumSize = Dimension(Int.MAX_VALUE, 44)
        val newBtn = PillButton("+ New file", fill = Color(0x0d1930), hoverFill = Color(0x15233f), fg = Color(0xcfe0fb), font = uiFont(11, true), padX = 6, padY = 6)
        newBtn.addActionListener { newFileFlow() }
        val saveProjBtn = PillButton("Save project", fill = Color(0x0d1930), hoverFill = Color(0x15233f), fg = Color(0xcfe0fb), font = uiFont(11, true), padX = 6, padY = 6)
        saveProjBtn.addActionListener { saveProjectAction() }
        foot.add(newBtn)
        foot.add(saveProjBtn)
        south.add(foot)
        explorer.add(south, BorderLayout.SOUTH)
        return explorer
    }

    private fun refreshExplorer() {
        fileRowsPanel.removeAll()
        val groups = LinkedHashMap<String, MutableList<String>>()
        for (f in project.scripts) {
            val idx = f.lastIndexOf('/')
            val dir = if (idx >= 0) f.substring(0, idx) else ""
            groups.getOrPut(dir) { mutableListOf() }.add(f)
        }
        val dirs = groups.keys.sortedWith(compareBy({ it.isNotEmpty() }, { it }))
        for (dir in dirs) {
            if (dir.isNotEmpty()) fileRowsPanel.add(folderRow(dir))
            for (path in groups[dir] ?: emptyList()) fileRowsPanel.add(fileRow(path))
        }
        if (project.scripts.isEmpty()) {
            val empty = label("No .vsp files yet. Click New file.", 11, Palette.dim)
            empty.border = EmptyBorder(10, 8, 10, 8)
            empty.alignmentX = Component.LEFT_ALIGNMENT
            fileRowsPanel.add(empty)
        }
        fileRowsPanel.add(Box.createVerticalGlue())
        fileRowsPanel.revalidate()
        fileRowsPanel.repaint()
    }

    private fun folderRow(dir: String): JComponent {
        val row = JPanel(FlowLayout(FlowLayout.LEFT, 5, 4))
        row.isOpaque = false
        row.alignmentX = Component.LEFT_ALIGNMENT
        row.maximumSize = Dimension(Int.MAX_VALUE, 26)
        row.border = EmptyBorder(0, 5, 0, 3)
        row.add(label("▾", 10, Palette.dim))
        row.add(label(dir, 12, Color(0xb7c8e4), true))
        return row
    }

    private fun fileRow(path: String): JComponent {
        val active = path == activeFile
        val dirty = files[path]?.let { it.content != it.saved } == true
        val row = object : JPanel(BorderLayout()) {
            var hover = false
            init {
                isOpaque = false
                border = EmptyBorder(5, 7, 5, 7)
                alignmentX = Component.LEFT_ALIGNMENT
                maximumSize = Dimension(Int.MAX_VALUE, 30)
                cursor = Cursor.getPredefinedCursor(Cursor.HAND_CURSOR)
                addMouseListener(object : MouseAdapter() {
                    override fun mouseEntered(e: MouseEvent) { hover = true; repaint() }
                    override fun mouseExited(e: MouseEvent) { hover = false; repaint() }
                    override fun mouseClicked(e: MouseEvent) { openFile(path) }
                })
                toolTipText = path
            }
            override fun paintComponent(g: Graphics) {
                if (active || hover) {
                    val g2 = g.create() as Graphics2D
                    g2.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON)
                    g2.color = if (active) Color(0x14233f) else Color(0x101a2f)
                    g2.fill(RoundRectangle2D.Float(0f, 0f, width.toFloat(), height.toFloat(), 10f, 10f))
                    if (active) {
                        g2.color = Color(0x2b4a7a)
                        g2.stroke = BasicStroke(1f)
                        g2.draw(RoundRectangle2D.Float(0.5f, 0.5f, width - 1f, height - 1f, 10f, 10f))
                    }
                    g2.dispose()
                }
                super.paintComponent(g)
            }
        }
        val left = JPanel(FlowLayout(FlowLayout.LEFT, 7, 0))
        left.isOpaque = false
        val tag = JLabel("VSP")
        tag.font = monoFont(8, true)
        tag.foreground = Color(0x7dd3fc)
        tag.border = BorderFactory.createCompoundBorder(
            BorderFactory.createLineBorder(Color(0x24446b), 1),
            EmptyBorder(1, 4, 1, 4)
        )
        val base = path.substringAfterLast('/')
        left.add(tag)
        left.add(label(base, 12, if (active) Color.WHITE else Color(0xcbd8ee)))
        row.add(left, BorderLayout.CENTER)
        if (dirty) {
            val dot = JLabel("●")
            dot.foreground = Palette.amber
            dot.font = uiFont(9)
            dot.border = EmptyBorder(0, 0, 0, 2)
            row.add(dot, BorderLayout.EAST)
        }
        return row
    }

    /* ---------------- center column ---------------- */

    private fun buildCenter(): JComponent {
        val center = JPanel(BorderLayout())
        center.background = Palette.bg

        // scene preview
        val previewPane = JPanel(BorderLayout())
        previewPane.background = Palette.panel
        previewPane.preferredSize = Dimension(10, 314)
        previewPane.add(paneHeader("Scene Preview", chip = Chip("STUDIO PREVIEW"), actions = listOf(
            textButton("Reset", "Reset camera") { viewport.resetCamera() },
            textButton("Fit", "Fit island") { viewport.fitCamera() }
        )), BorderLayout.NORTH)
        viewport = ViewportCanvas(objects)
        viewport.selectedName = objects.first { it.id == selectedId }.name
        val vpWrap = JPanel(BorderLayout())
        vpWrap.background = Palette.panel
        vpWrap.border = EmptyBorder(6, 10, 9, 10)
        vpWrap.add(viewport, BorderLayout.CENTER)
        previewPane.add(vpWrap, BorderLayout.CENTER)
        center.add(previewPane, BorderLayout.NORTH)

        // hide the viewport buttons order works because doLayout measures heights
        // editor pane
        val editorPane = JPanel(BorderLayout())
        editorPane.background = Palette.bg
        tabsRow = JPanel(FlowLayout(FlowLayout.LEFT, 0, 0))
        tabsRow.background = Color(0x0b1324)
        tabsRow.border = BorderFactory.createMatteBorder(0, 0, 1, 0, Palette.line)
        tabsRow.preferredSize = Dimension(10, 33)
        editorPane.add(tabsRow, BorderLayout.NORTH)

        val created = CodeEditorFactory.create()
        editor = created.first
        editorScroll = created.second
        editorScroll.viewport.background = Color(0x0c1526)
        editor.addCaretListener { updatePosition() }
        editor.document.addDocumentListener(object : javax.swing.event.DocumentListener {
            override fun insertUpdate(e: javax.swing.event.DocumentEvent?) = onEditorChanged()
            override fun removeUpdate(e: javax.swing.event.DocumentEvent?) = onEditorChanged()
            override fun changedUpdate(e: javax.swing.event.DocumentEvent?) = onEditorChanged()
        })
        val placeholder = JPanel(BorderLayout())
        placeholder.background = Color(0x0c1526)
        val ph = label("Open a .vsp file from the Explorer.", 12, Palette.dim)
        ph.horizontalAlignment = JLabel.CENTER
        placeholder.add(ph, BorderLayout.CENTER)
        editorCards = JPanel(CardLayout())
        editorCards.add(editorScroll, "editor")
        editorCards.add(placeholder, "empty")
        editorPane.add(editorCards, BorderLayout.CENTER)
        center.add(editorPane, BorderLayout.CENTER)

        // terminal
        val terminalPane = JPanel(BorderLayout())
        terminalPane.background = Color(0x080e1b)
        terminalPane.preferredSize = Dimension(10, 188)
        val clearBtn = PillButton("Clear", fill = null, hoverFill = Color(0x14233f), fg = Color(0x93a9cc), stroke = null, font = uiFont(10, true), padX = 8, padY = 3)
        clearBtn.addActionListener { terminal.text = "" }
        terminalPane.add(paneHeader("Terminal", chip = Chip("OUTPUT", fg = Color(0x86efac), bg = Palette.rgba(52, 211, 153, 0.10), border = Palette.rgba(52, 211, 153, 0.25)), actions = listOf(clearBtn)), BorderLayout.NORTH)
        terminal = JTextPane()
        terminal.isEditable = false
        terminal.background = Color(0x080e1b)
        terminal.border = EmptyBorder(7, 11, 7, 11)
        terminal.font = monoFont(11)
        val termScroll = JScrollPane(terminal)
        termScroll.border = null
        termScroll.viewport.background = Color(0x080e1b)
        termScroll.verticalScrollBar.unitIncrement = 16
        terminalPane.add(termScroll, BorderLayout.CENTER)
        terminalPane.border = BorderFactory.createMatteBorder(1, 0, 0, 0, Palette.line)
        center.add(terminalPane, BorderLayout.SOUTH)
        return center
    }

    /* ---------------- right column + AI ---------------- */

    private fun buildEast(): JComponent {
        val east = JPanel()
        east.background = Palette.bg
        east.layout = BoxLayout(east, BoxLayout.X_AXIS)
        east.add(buildRightColumn())
        east.add(buildAiPanel())
        return east
    }

    private fun buildRightColumn(): JComponent {
        val col = JPanel(BorderLayout())
        col.background = Palette.bg
        col.preferredSize = Dimension(272, 10)
        col.maximumSize = Dimension(272, Int.MAX_VALUE)
        col.border = BorderFactory.createMatteBorder(0, 1, 0, 0, Palette.line)

        val scenePane = JPanel(BorderLayout())
        scenePane.background = Palette.bg
        scenePane.add(paneHeader("Scene", chip = Chip("HIERARCHY")), BorderLayout.NORTH)
        sceneRowsPanel = JPanel()
        sceneRowsPanel.background = Palette.bg
        sceneRowsPanel.layout = BoxLayout(sceneRowsPanel, BoxLayout.Y_AXIS)
        sceneRowsPanel.border = EmptyBorder(6, 8, 8, 8)
        scenePane.add(sceneRowsPanel, BorderLayout.CENTER)
        col.add(scenePane, BorderLayout.NORTH)

        val inspectorPane = JPanel(BorderLayout())
        inspectorPane.background = Palette.bg
        inspectorPane.border = BorderFactory.createMatteBorder(1, 0, 0, 0, Palette.line)
        inspectorPane.add(paneHeader("Inspector"), BorderLayout.NORTH)
        inspectorBody = JPanel()
        inspectorBody.background = Palette.bg
        inspectorBody.layout = BoxLayout(inspectorBody, BoxLayout.Y_AXIS)
        inspectorBody.border = EmptyBorder(10, 12, 12, 12)
        val inspScroll = JScrollPane(inspectorBody)
        inspScroll.border = null
        inspScroll.viewport.background = Palette.bg
        inspScroll.horizontalScrollBarPolicy = JScrollPane.HORIZONTAL_SCROLLBAR_NEVER
        inspectorPane.add(inspScroll, BorderLayout.CENTER)
        col.add(inspectorPane, BorderLayout.CENTER)
        return col
    }

    private fun buildAiPanel(): JComponent {
        aiPanel = JPanel(BorderLayout())
        aiPanel.background = Palette.bg2
        aiPanel.preferredSize = Dimension(352, 10)
        aiPanel.maximumSize = Dimension(352, Int.MAX_VALUE)
        aiPanel.border = BorderFactory.createMatteBorder(0, 1, 0, 0, Palette.line)

        // header
        val head = object : JPanel(BorderLayout()) {
            override fun paintComponent(g: Graphics) {
                val g2 = g.create() as Graphics2D
                g2.paint = GradientPaint(0f, 0f, Color(0x131c38), 0f, height.toFloat(), Color(0x0d1529))
                g2.fillRect(0, 0, width, height)
                g2.color = Palette.line
                g2.fillRect(0, height - 1, width, 1)
                g2.dispose()
            }
        }
        head.isOpaque = false
        head.preferredSize = Dimension(10, 58)
        head.border = EmptyBorder(0, 12, 0, 8)
        val headLeft = JPanel(FlowLayout(FlowLayout.LEFT, 9, 0))
        headLeft.isOpaque = false
        headLeft.add(object : JComponent() {
            init { preferredSize = Dimension(30, 30) }
            override fun paintComponent(g: Graphics) {
                val g2 = g.create() as Graphics2D
                g2.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON)
                g2.paint = GradientPaint(0f, 0f, Color(0x60a5fa), width.toFloat(), height.toFloat(), Color(0x8b5cf6))
                g2.fillOval(0, 0, width, height)
                g2.color = Color(255, 255, 255)
                val cx = width / 2.0
                val cy = height / 2.0
                val star = Path2D.Double()
                for (i in 0 until 8) {
                    val ang = -Math.PI / 2 + i * Math.PI / 4
                    val rr = if (i % 2 == 0) width * 0.30 else width * 0.11
                    val px = cx + kotlin.math.cos(ang) * rr
                    val py = cy + kotlin.math.sin(ang) * rr
                    if (i == 0) star.moveTo(px, py) else star.lineTo(px, py)
                }
                star.closePath()
                g2.fill(star)
                g2.dispose()
            }
        })
        val headTitles = JPanel()
        headTitles.isOpaque = false
        headTitles.layout = BoxLayout(headTitles, BoxLayout.Y_AXIS)
        headTitles.add(label("Vesper AI Agent", 13, Palette.text, true))
        headTitles.add(label("OPENAI & ANTHROPIC COMPATIBLE · DIRECT CLIENT", 8, Palette.dim, true))
        headLeft.add(headTitles)
        head.add(headLeft, BorderLayout.WEST)
        val headRight = JPanel(FlowLayout(FlowLayout.RIGHT, 2, 12))
        headRight.isOpaque = false
        clearChatBtn = textButton("Clear", "Clear conversation") { clearChat() }
        val collapseBtn = textButton("Hide", "Hide AI panel") { setAiVisible(false) }
        headRight.add(clearChatBtn)
        headRight.add(collapseBtn)
        head.add(headRight, BorderLayout.EAST)
        // connection + info
        val conn = JPanel()
        conn.background = Palette.bg2
        conn.layout = BoxLayout(conn, BoxLayout.Y_AXIS)
        conn.border = EmptyBorder(8, 12, 6, 12)
        fun smallLabel(t: String): JLabel = label(t, 9, Palette.dim, true).apply {
            alignmentX = Component.LEFT_ALIGNMENT
            border = EmptyBorder(4, 1, 2, 0)
        }
        val sectionTitle = label("CONNECTION & MODEL", 10, Color(0x93a9cc), true)
        sectionTitle.alignmentX = Component.LEFT_ALIGNMENT
        sectionTitle.border = EmptyBorder(0, 1, 2, 0)
        conn.add(sectionTitle)

        conn.add(smallLabel("BASE URL"))
        baseField = JTextField(ai.baseUrl)
        styleField(baseField, mono = true, size = 11)
        baseField.alignmentX = Component.LEFT_ALIGNMENT
        baseField.maximumSize = Dimension(Int.MAX_VALUE, 28)
        baseField.putClientProperty(FlatClientProperties.PLACEHOLDER_TEXT, "https://api.openai.com/v1")
        baseField.addActionListener { syncAiConfig() }
        baseField.addFocusListener(object : java.awt.event.FocusAdapter() {
            override fun focusLost(e: java.awt.event.FocusEvent?) = syncAiConfig()
        })
        conn.add(baseField)

        conn.add(smallLabel("API KEY  (optional for local models)"))
        val keyRow = JPanel(BorderLayout(6, 0))
        keyRow.isOpaque = false
        keyRow.alignmentX = Component.LEFT_ALIGNMENT
        keyRow.maximumSize = Dimension(Int.MAX_VALUE, 28)
        keyField = JPasswordField(ai.apiKey)
        styleField(keyField, mono = true, size = 11)
        keyField.echoChar = '•'
        keyField.putClientProperty(FlatClientProperties.PLACEHOLDER_TEXT, "sk-… (or leave blank for local)")
        keyField.addActionListener { syncAiConfig() }
        keyField.addFocusListener(object : java.awt.event.FocusAdapter() {
            override fun focusLost(e: java.awt.event.FocusEvent?) = syncAiConfig()
        })
        keyToggleBtn = PillButton("Show", fill = Color(0x0d1930), hoverFill = Color(0x15233f), fg = Color(0x9eb4d6), font = uiFont(10, true), padX = 8, padY = 4)
        keyToggleBtn.addActionListener {
            val show = keyField.echoChar == '•'
            keyField.echoChar = if (show) '\u0000' else '•'
            keyToggleBtn.text = if (show) "Hide" else "Show"
        }
        keyRow.add(keyField, BorderLayout.CENTER)
        keyRow.add(keyToggleBtn, BorderLayout.EAST)
        conn.add(keyRow)

        val comboRow = JPanel(GridLayout(1, 2, 8, 0))
        comboRow.isOpaque = false
        comboRow.alignmentX = Component.LEFT_ALIGNMENT
        comboRow.maximumSize = Dimension(Int.MAX_VALUE, 48)
        val protoCol = JPanel()
        protoCol.isOpaque = false
        protoCol.layout = BoxLayout(protoCol, BoxLayout.Y_AXIS)
        protoCol.add(smallLabel("PROTOCOL"))
        protocolCombo = JComboBox(arrayOf("Auto-detect", "OpenAI-compatible", "Anthropic-compatible"))
        protocolCombo.font = uiFont(11)
        protocolCombo.selectedIndex = when (ai.protocol) { "openai" -> 1; "anthropic" -> 2; else -> 0 }
        protocolCombo.maximumSize = Dimension(Int.MAX_VALUE, 28)
        protocolCombo.addActionListener { syncAiConfig() }
        protoCol.add(protocolCombo)
        val reasonCol = JPanel()
        reasonCol.isOpaque = false
        reasonCol.layout = BoxLayout(reasonCol, BoxLayout.Y_AXIS)
        reasonCol.add(smallLabel("REASONING"))
        reasoningCombo = JComboBox(arrayOf("Low", "Medium", "High", "Deep"))
        reasoningCombo.font = uiFont(11)
        reasoningCombo.selectedIndex = when (ai.reasoning) { "low" -> 0; "high" -> 2; "deep" -> 3; else -> 1 }
        reasoningCombo.maximumSize = Dimension(Int.MAX_VALUE, 28)
        reasoningCombo.addActionListener { syncAiConfig() }
        reasonCol.add(reasoningCombo)
        comboRow.add(protoCol)
        comboRow.add(reasonCol)
        conn.add(comboRow)

        conn.add(smallLabel("MODEL"))
        val modelRow = JPanel(BorderLayout(6, 0))
        modelRow.isOpaque = false
        modelRow.alignmentX = Component.LEFT_ALIGNMENT
        modelRow.maximumSize = Dimension(Int.MAX_VALUE, 28)
        modelField = JTextField(ai.model)
        styleField(modelField, mono = true, size = 11)
        modelField.putClientProperty(FlatClientProperties.PLACEHOLDER_TEXT, "gpt-4o-mini")
        modelField.addActionListener { syncAiConfig() }
        modelField.addFocusListener(object : java.awt.event.FocusAdapter() {
            override fun focusLost(e: java.awt.event.FocusEvent?) = syncAiConfig()
        })
        fetchModelsBtn = PillButton("Fetch Models", fill = Color(0x0d1930), hoverFill = Color(0x15233f), fg = Color(0xcfe0fb), font = uiFont(10, true), padX = 8, padY = 5)
        fetchModelsBtn.addActionListener { fetchModels() }
        modelRow.add(modelField, BorderLayout.CENTER)
        modelRow.add(fetchModelsBtn, BorderLayout.EAST)
        conn.add(modelRow)

        aiStatus = JTextArea("Set an endpoint, then click Fetch Models. Reasoning level is sent to the provider and added to the system prompt.")
        aiStatus.isEditable = false
        aiStatus.isOpaque = false
        aiStatus.lineWrap = true
        aiStatus.wrapStyleWord = true
        aiStatus.font = uiFont(10)
        aiStatus.foreground = Palette.muted
        aiStatus.alignmentX = Component.LEFT_ALIGNMENT
        aiStatus.border = EmptyBorder(5, 1, 2, 1)
        aiStatus.maximumSize = Dimension(Int.MAX_VALUE, 40)
        conn.add(aiStatus)

        val info = RoundedPanel(Palette.panel2, 8, Palette.line2, pad = 8)
        info.alignmentX = Component.LEFT_ALIGNMENT
        info.layout = BoxLayout(info, BoxLayout.Y_AXIS)
        info.maximumSize = Dimension(Int.MAX_VALUE, 54)
        info.add(label("INFO", 8, Palette.dim, true).apply { alignmentX = Component.LEFT_ALIGNMENT })
        val infoText = JTextArea("Vesper AI Agent is ready. Configure a model above, attach files or images, and ask for code.")
        infoText.isEditable = false
        infoText.isOpaque = false
        infoText.lineWrap = true
        infoText.wrapStyleWord = true
        infoText.font = uiFont(10)
        infoText.foreground = Palette.muted
        infoText.alignmentX = Component.LEFT_ALIGNMENT
        info.add(infoText)
        conn.add(info)
        val aiTop = JPanel(BorderLayout())
        aiTop.background = Palette.bg2
        aiTop.add(head, BorderLayout.NORTH)
        aiTop.add(conn, BorderLayout.CENTER)
        aiPanel.add(aiTop, BorderLayout.NORTH)

        // chat
        chatPane = JTextPane()
        chatPane.contentType = "text/html"
        chatPane.isEditable = false
        chatPane.background = Palette.bg2
        chatPane.border = EmptyBorder(8, 8, 8, 8)
        chatPane.font = uiFont(12)
        chatScroll = JScrollPane(chatPane)
        chatScroll.border = BorderFactory.createMatteBorder(1, 0, 1, 0, Palette.line)
        chatScroll.viewport.background = Palette.bg2
        chatScroll.verticalScrollBar.unitIncrement = 16
        aiPanel.add(chatScroll, BorderLayout.CENTER)

        // bottom controls
        val bottom = JPanel()
        bottom.background = Palette.bg2
        bottom.layout = BoxLayout(bottom, BoxLayout.Y_AXIS)

        attachBar = JPanel(FlowLayout(FlowLayout.LEFT, 5, 4))
        attachBar.background = Palette.bg2
        attachBar.alignmentX = Component.LEFT_ALIGNMENT
        attachBar.isVisible = false
        bottom.add(attachBar)

        val attachRow = JPanel(GridLayout(1, 2, 6, 0))
        attachRow.background = Palette.bg2
        attachRow.border = EmptyBorder(6, 12, 4, 12)
        attachRow.alignmentX = Component.LEFT_ALIGNMENT
        attachRow.maximumSize = Dimension(Int.MAX_VALUE, 34)
        val attachFileBtn = PillButton("+ Attach file", fill = Color(0x0b152a), hoverFill = Color(0x122240), fg = Color(0x9eb4d6), stroke = Color(0x2e4168), font = uiFont(10, true), padX = 6, padY = 5)
        attachFileBtn.toolTipText = "Attach up to 8 text files (2 MB each)"
        attachFileBtn.addActionListener { attachFiles() }
        val attachImageBtn = PillButton("+ Attach image", fill = Color(0x0b152a), hoverFill = Color(0x122240), fg = Color(0x9eb4d6), stroke = Color(0x2e4168), font = uiFont(10, true), padX = 6, padY = 5)
        attachImageBtn.toolTipText = "Attach up to 4 images (8 MB each, PNG/JPEG/GIF/WebP)"
        attachImageBtn.addActionListener { attachImages() }
        attachRow.add(attachFileBtn)
        attachRow.add(attachImageBtn)
        bottom.add(attachRow)

        val promptWrap = JPanel(BorderLayout())
        promptWrap.background = Palette.bg2
        promptWrap.border = EmptyBorder(2, 12, 4, 12)
        promptWrap.alignmentX = Component.LEFT_ALIGNMENT
        promptWrap.maximumSize = Dimension(Int.MAX_VALUE, 72)
        promptArea = JTextArea(3, 20)
        promptArea.lineWrap = true
        promptArea.wrapStyleWord = true
        promptArea.font = uiFont(12)
        promptArea.foreground = Palette.text
        promptArea.caretColor = Palette.text
        promptArea.background = Color(0x0a1325)
        promptArea.border = EmptyBorder(6, 8, 6, 8)
        promptArea.putClientProperty(FlatClientProperties.PLACEHOLDER_TEXT, "Ask Vesper AI to write, fix, or explain code… (Ctrl+Enter to send)")
        promptArea.addKeyListener(object : KeyAdapter() {
            override fun keyPressed(e: KeyEvent) {
                if (e.keyCode == KeyEvent.VK_ENTER && (e.isControlDown || e.isMetaDown)) {
                    e.consume()
                    sendAi()
                }
            }
        })
        val promptScroll = JScrollPane(promptArea)
        promptScroll.border = BorderFactory.createLineBorder(Palette.line2)
        promptScroll.viewport.background = Color(0x0a1325)
        promptWrap.add(promptScroll, BorderLayout.CENTER)
        bottom.add(promptWrap)

        val sendRow = JPanel(BorderLayout())
        sendRow.background = Palette.bg2
        sendRow.border = EmptyBorder(2, 12, 2, 12)
        sendRow.alignmentX = Component.LEFT_ALIGNMENT
        sendRow.maximumSize = Dimension(Int.MAX_VALUE, 38)
        aiHint = label("Ready", 10, Palette.muted)
        sendRow.add(aiHint, BorderLayout.WEST)
        sendBtn = PillButton("Send", fill = Color(0x6d28d9), hoverFill = Color(0x7c3aed), fg = Color.WHITE, stroke = Palette.violet, font = uiFont(11, true), padX = 16, padY = 7)
        sendBtn.addActionListener { sendAi() }
        sendRow.add(sendBtn, BorderLayout.EAST)
        bottom.add(sendRow)

        val footer = JPanel(BorderLayout())
        footer.background = Palette.bg2
        footer.border = EmptyBorder(4, 12, 8, 12)
        footer.alignmentX = Component.LEFT_ALIGNMENT
        footer.maximumSize = Dimension(Int.MAX_VALUE, 30)
        footer.add(label("Keys stay on this computer only.", 9, Palette.dim), BorderLayout.WEST)
        sendActiveFile = JCheckBox("Send active file", true)
        sendActiveFile.isOpaque = false
        sendActiveFile.font = uiFont(10)
        sendActiveFile.foreground = Palette.muted
        sendActiveFile.background = Palette.bg2
        sendActiveFile.toolTipText = "Send the active editor file content as context"
        footer.add(sendActiveFile, BorderLayout.EAST)
        bottom.add(footer)

        aiPanel.add(bottom, BorderLayout.SOUTH)
        return aiPanel
    }

    private fun buildStatusBar(): JComponent {
        val bar = object : JPanel(BorderLayout()) {
            override fun paintComponent(g: Graphics) {
                val g2 = g.create() as Graphics2D
                g2.color = Color(0x081020)
                g2.fillRect(0, 0, width, height)
                g2.color = Palette.line
                g2.fillRect(0, 0, width, 1)
                g2.dispose()
            }
        }
        bar.isOpaque = false
        bar.preferredSize = Dimension(10, 26)
        bar.border = EmptyBorder(0, 10, 0, 12)
        val left = JPanel(FlowLayout(FlowLayout.LEFT, 10, 4))
        left.isOpaque = false
        left.add(label("●  AOT native · Kotlin Engine", 10, Color(0x86efac)))
        statusFile = label("no file", 10, Palette.muted)
        statusFile.font = monoFont(10)
        left.add(statusFile)
        statusPos = label("Ln 1, Col 1", 10, Palette.dim)
        statusPos.font = monoFont(10)
        left.add(statusPos)
        bar.add(left, BorderLayout.WEST)
        statusEngine = label("", 10, Palette.dim)
        statusEngine.font = monoFont(10)
        bar.add(statusEngine, BorderLayout.EAST)
        updateEngineStatus()
        return bar
    }

    private fun updateEngineStatus() {
        statusEngine.text = "vesper-engine $ENGINE_VERSION · $mode · Kotlin/JVM desktop"
    }

    /* ======================= project / files ======================= */

    private fun loadInitialFiles() {
        for (s in project.scripts.toList()) readFileIntoState(s)
        val preferred = if (project.scripts.contains(project.entry)) project.entry else project.scripts.firstOrNull()
        if (preferred != null) openFile(preferred)
    }

    private fun readFileIntoState(rel: String): Boolean {
        if (!safeRelPath(rel)) return false
        return try {
            val text = File(project.dir, rel).readText(StandardCharsets.UTF_8)
            files[rel] = FileState(text, text)
            true
        } catch (_: Exception) {
            false
        }
    }

    private fun openFile(path: String) {
        if (!files.containsKey(path)) {
            if (!readFileIntoState(path)) {
                termAppend("[error] Could not open $path", Palette.red)
                return
            }
        }
        if (!openTabs.contains(path)) openTabs.add(path)
        activeFile = path
        showEditor()
        refreshTabs()
        refreshExplorer()
        updateFileStatus()
    }

    private fun showEditor() {
        val info = activeFile?.let { files[it] }
        if (info == null) {
            (editorCards.layout as CardLayout).show(editorCards, "empty")
            return
        }
        (editorCards.layout as CardLayout).show(editorCards, "editor")
        loadingEditor = true
        editor.text = info.content
        editor.caretPosition = 0
        editor.discardAllEdits()
        loadingEditor = false
        SwingUtilities.invokeLater { editor.requestFocusInWindow() }
        updatePosition()
    }

    private fun onEditorChanged() {
        if (loadingEditor) return
        val path = activeFile ?: return
        val info = files[path] ?: return
        info.content = editor.text
        val dirty = info.content != info.saved
        if (dirty != info.shownDirty) {
            info.shownDirty = dirty
            refreshTabs()
            refreshExplorer()
        }
        updatePosition()
    }

    private fun updatePosition() {
        if (!::editor.isInitialized) return
        val offset = editor.caretPosition.coerceAtLeast(0)
        val text = editor.text
        val before = text.substring(0, offset.coerceAtMost(text.length))
        val line = before.count { it == '\n' } + 1
        val col = offset - (before.lastIndexOf('\n') + 1) + 1
        statusPos.text = "Ln $line, Col $col"
    }

    private fun updateFileStatus() {
        statusFile.text = activeFile ?: "no file"
    }

    private fun refreshTabs() {
        tabsRow.removeAll()
        for (path in openTabs.toList()) {
            val info = files[path]
            val dirty = info != null && info.content != info.saved
            val active = path == activeFile
            val base = path.substringAfterLast('/')
            val tab = object : JPanel(BorderLayout()) {
                init {
                    isOpaque = false
                    border = EmptyBorder(7, 10, 7, 8)
                    cursor = Cursor.getPredefinedCursor(Cursor.HAND_CURSOR)
                    addMouseListener(object : MouseAdapter() {
                        override fun mouseClicked(e: MouseEvent) {
                            if (SwingUtilities.isLeftMouseButton(e)) openFile(path)
                        }
                    })
                }
                override fun paintComponent(g: Graphics) {
                    val g2 = g.create() as Graphics2D
                    g2.color = if (active) Palette.panel else Color(0x0b1324)
                    g2.fillRect(0, 0, width, height)
                    g2.color = Palette.line
                    g2.fillRect(width - 1, 0, 1, height)
                    if (active) {
                        g2.color = Palette.blue
                        g2.fillRect(0, height - 2, width, 2)
                    }
                    g2.dispose()
                    super.paintComponent(g)
                }
            }
            tab.add(Box.createHorizontalStrut(1))
            val tag = JLabel(".vsp")
            tag.font = monoFont(9, true)
            tag.foreground = Color(0x9bb4d8)
            tag.border = BorderFactory.createCompoundBorder(BorderFactory.createLineBorder(Color(0x2a3c5e), 1), EmptyBorder(0, 3, 0, 3))
            tab.add(tag, BorderLayout.WEST)
            val nameLbl = JLabel("  $base")
            nameLbl.font = uiFont(11, active)
            nameLbl.foreground = if (active) Palette.text else Palette.muted
            tab.add(nameLbl, BorderLayout.CENTER)
            val right = JPanel(FlowLayout(FlowLayout.RIGHT, 2, 0))
            right.isOpaque = false
            if (dirty) right.add(label("●", 8, Palette.amber))
            val close = PillButton("×", fill = null, hoverFill = Color(0x22345a), fg = Color(0x7f95b8), stroke = null, font = uiFont(10), padX = 4, padY = 0)
            close.toolTipText = "Close tab"
            close.addActionListener { closeTab(path) }
            right.add(close)
            tab.add(right, BorderLayout.EAST)
            tabsRow.add(tab)
        }
        if (openTabs.isEmpty()) {
            val lbl = label("No open files", 11, Palette.dim)
            lbl.border = EmptyBorder(8, 11, 0, 0)
            tabsRow.add(lbl)
        }
        tabsRow.revalidate()
        tabsRow.repaint()
    }

    private fun closeTab(path: String) {
        openTabs.remove(path)
        if (activeFile == path) {
            activeFile = openTabs.lastOrNull()
            showEditor()
            updateFileStatus()
        }
        refreshTabs()
        refreshExplorer()
    }

    private fun saveActiveFile() {
        val path = activeFile
        if (path == null) {
            termAppend("[save] No file is open.", Palette.dim)
            return
        }
        if (!safeRelPath(path)) {
            termAppend("[error] Invalid file path: $path", Palette.red)
            return
        }
        val info = files[path] ?: return
        try {
            val f = File(project.dir, path)
            f.parentFile?.mkdirs()
            f.writeText(info.content, StandardCharsets.UTF_8)
            info.saved = info.content
            info.content = editor.text
            info.saved = info.content
            info.shownDirty = false
            termAppend("[save] Saved $path", VectorColors.ok)
            refreshTabs()
            refreshExplorer()
        } catch (e: Exception) {
            termAppend("[error] Could not save $path: ${e.message}", Palette.red)
        }
    }

    private fun saveProjectAction() {
        val err = saveProject(project)
        if (err == null) {
            termAppend("[project] Saved ${project.path}", VectorColors.ok)
            statusFile.text = activeFile ?: "no file"
        } else {
            termAppend("[error] $err", Palette.red)
        }
    }

    private fun newFileFlow() {
        val input = JOptionPane.showInputDialog(this, "File name (relative path, for example src/player.vsp):", "New file", JOptionPane.PLAIN_MESSAGE)
        if (input == null) return
        var rel = normalizeSlashes(input.trim())
        if (rel.isEmpty()) return
        if (!rel.lowercase().endsWith(".vsp")) rel += ".vsp"
        if (!safeRelPath(rel)) {
            JOptionPane.showMessageDialog(this, "Use a relative path inside the project. Do not use '..' or a drive letter.", "New file", JOptionPane.WARNING_MESSAGE)
            return
        }
        val f = File(project.dir, rel)
        if (f.exists()) {
            JOptionPane.showMessageDialog(this, "File already exists: $rel", "New file", JOptionPane.WARNING_MESSAGE)
            addScriptIfNew(project, rel)
            openFile(rel)
            return
        }
        try {
            f.parentFile?.mkdirs()
            f.writeText("// New Vesper file\n", StandardCharsets.UTF_8)
        } catch (e: Exception) {
            termAppend("[error] Could not create $rel: ${e.message}", Palette.red)
            return
        }
        addScriptIfNew(project, rel)
        refreshScripts(project)
        readFileIntoState(rel)
        saveProject(project)
        refreshExplorer()
        openFile(rel)
        termAppend("[file] Created $rel", VectorColors.ok)
    }

    private fun renameProject() {
        val input = JOptionPane.showInputDialog(this, "Project name:", project.name)
        if (input == null) return
        val nm = input.trim()
        if (nm.isEmpty()) return
        project.name = nm
        projectNameTop.text = nm
        title = "$nm — Vesper Engine Studio"
        val err = saveProject(project)
        termAppend(if (err == null) "[project] Renamed to $nm and saved." else "[error] $err", if (err == null) VectorColors.ok else Palette.red)
        refreshExplorerRoot()
    }

    private fun refreshExplorerRoot() {
        // rebuild explorer root label (stored in the north panel)
        val north = (contentPane.getComponent(0) as? JPanel) // not needed; update via tree parent if available
        // Simple: refresh rows; the root label is rebuilt by reloadFromDisk-like full refresh
        // Find explorer: first component of workspace is not easy here, so update title/rows only.
        refreshExplorer()
    }

    private fun reloadFromDisk() {
        val path = project.path.ifEmpty { null }
        val reloaded = loadProject(path, project.dir)
        if (path == null) reloaded.dir = project.dir
        project = reloaded
        files.clear()
        openTabs.clear()
        activeFile = null
        loadInitialFiles()
        refreshAll()
        termAppend("[project] Reloaded from disk.", Palette.dim)
    }

    private fun trimTrailingSpaces() {
        val path = activeFile
        if (path == null) {
            termAppend("[edit] No file is open.", Palette.dim)
            return
        }
        val info = files[path] ?: return
        val fixed = info.content.split("\n").joinToString("\n") { it.replace(Regex("[ \\t]+$"), "") }
        info.content = fixed
        loadingEditor = true
        editor.text = fixed
        loadingEditor = false
        info.content = editor.text
        val dirty = info.content != info.saved
        info.shownDirty = dirty
        refreshTabs()
        refreshExplorer()
        termAppend("[edit] Removed trailing spaces (not saved yet).", Palette.dim)
    }

    /* ======================= scene / inspector ======================= */

    private fun selectedObject(): SceneObject = objects.firstOrNull { it.id == selectedId } ?: objects[1]

    private fun refreshSceneTree() {
        sceneRowsPanel.removeAll()
        for (o in objects) {
            val active = o.id == selectedId
            val row = object : JPanel(BorderLayout()) {
                var hover = false
                init {
                    isOpaque = false
                    border = EmptyBorder(6, 8, 6, 8)
                    alignmentX = Component.LEFT_ALIGNMENT
                    maximumSize = Dimension(Int.MAX_VALUE, 32)
                    cursor = Cursor.getPredefinedCursor(Cursor.HAND_CURSOR)
                    addMouseListener(object : MouseAdapter() {
                        override fun mouseEntered(e: MouseEvent) { hover = true; repaint() }
                        override fun mouseExited(e: MouseEvent) { hover = false; repaint() }
                        override fun mouseClicked(e: MouseEvent) { selectObject(o.id) }
                    })
                }
                override fun paintComponent(g: Graphics) {
                    if (active || hover) {
                        val g2 = g.create() as Graphics2D
                        g2.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON)
                        g2.color = if (active) Color(0x14233f) else Color(0x0e1830)
                        g2.fill(RoundRectangle2D.Float(0f, 0f, width.toFloat(), height.toFloat(), 10f, 10f))
                        if (active) {
                            g2.color = Color(0x2b4a7a)
                            g2.draw(RoundRectangle2D.Float(0.5f, 0.5f, width - 1f, height - 1f, 10f, 10f))
                        }
                        g2.dispose()
                    }
                    super.paintComponent(g)
                }
            }
            val glyph = JLabel(o.glyph)
            glyph.font = symbolFont(12, true)
            glyph.foreground = Palette.hex(o.color)
            glyph.preferredSize = Dimension(22, 18)
            row.add(glyph, BorderLayout.WEST)
            val nm = label(o.name, 12, if (active) Color.WHITE else Color(0xcbd8ee), active)
            row.add(nm, BorderLayout.CENTER)
            val kind = label(o.kind.uppercase(), 8, Palette.dim, true)
            row.add(kind, BorderLayout.EAST)
            sceneRowsPanel.add(row)
        }
        sceneRowsPanel.revalidate()
        sceneRowsPanel.repaint()
    }

    private fun selectObject(id: String) {
        selectedId = id
        val o = selectedObject()
        viewport.selectedName = o.name
        viewport.repaint()
        refreshSceneTree()
        refreshInspector()
    }

    private fun refreshInspector() {
        inspectorBody.removeAll()
        val o = selectedObject()

        fun row(labelText: String, comp: JComponent): JPanel {
            val row = JPanel(BorderLayout(8, 0))
            row.isOpaque = false
            row.alignmentX = Component.LEFT_ALIGNMENT
            row.maximumSize = Dimension(Int.MAX_VALUE, 26)
            row.border = EmptyBorder(0, 0, 5, 0)
            val l = label(labelText, 11, Color(0x93a9cc))
            l.preferredSize = Dimension(62, 22)
            row.add(l, BorderLayout.WEST)
            row.add(comp, BorderLayout.CENTER)
            return row
        }

        val badge = Chip("STUDIO PREVIEW OBJECT", fg = Color(0xb4c6e6), bg = Color(0x141f38), border = Color(0x2b3f63))
        badge.alignmentX = Component.LEFT_ALIGNMENT
        inspectorBody.add(badge)
        inspectorBody.add(Box.createVerticalStrut(10))

        val nameField = JTextField(o.name)
        styleField(nameField, size = 11)
        fun syncName() {
            val v = nameField.text.trim()
            if (v.isNotEmpty()) {
                o.name = v
                viewport.selectedName = v
                viewport.repaint()
                refreshSceneTree()
            }
        }
        nameField.addFocusListener(object : java.awt.event.FocusAdapter() {
            override fun focusLost(e: java.awt.event.FocusEvent?) { syncName() }
        })
        nameField.addActionListener { syncName() }
        inspectorBody.add(row("Name", nameField))

        inspectorBody.add(row("Type", disabledField(o.kind)))

        val vec = JPanel(GridLayout(1, 3, 4, 0))
        vec.isOpaque = false
        val axisFields = mutableListOf<JTextField>()
        for (i in 0..2) {
            val f = JTextField(if (o.pos[i] == Math.floor(o.pos[i])) o.pos[i].toInt().toString() else o.pos[i].toString())
            styleField(f, size = 10)
            f.horizontalAlignment = JTextField.CENTER
            f.toolTipText = listOf("X", "Y", "Z")[i]
            f.addActionListener {
                f.text.trim().toDoubleOrNull()?.let { o.pos[i] = it; viewport.repaint() }
            }
            f.addFocusListener(object : java.awt.event.FocusAdapter() {
                override fun focusLost(e: java.awt.event.FocusEvent?) {
                    f.text.trim().toDoubleOrNull()?.let { o.pos[i] = it; viewport.repaint() }
                }
            })
            axisFields.add(f)
            vec.add(f)
        }
        inspectorBody.add(row("Position", vec))

        val colorRow = JPanel(BorderLayout(8, 0))
        colorRow.isOpaque = false
        val swatch = object : JComponent() {
            init { preferredSize = Dimension(30, 22); maximumSize = Dimension(30, 22); cursor = Cursor.getPredefinedCursor(Cursor.HAND_CURSOR) }
            override fun paintComponent(g: Graphics) {
                val g2 = g.create() as Graphics2D
                g2.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON)
                g2.color = Palette.hex(o.color)
                g2.fill(RoundRectangle2D.Float(0f, 0f, 30f, 22f, 8f, 8f))
                g2.color = Color(255, 255, 255, 70)
                g2.draw(RoundRectangle2D.Float(0.5f, 0.5f, 29f, 21f, 8f, 8f))
                g2.dispose()
            }
        }
        val hexLabel = monoLabel(o.color, 10, Color(0x6f84a8))
        swatch.addMouseListener(object : MouseAdapter() {
            override fun mouseClicked(e: MouseEvent) {
                if (e.clickCount == 1) {
                    val chosen = JColorChooser.showDialog(this@StudioFrame, "Pick object color", Palette.hex(o.color))
                    if (chosen != null) {
                        o.color = String.format("#%06x", chosen.rgb and 0xFFFFFF)
                        hexLabel.text = o.color
                        swatch.repaint()
                        viewport.repaint()
                        refreshSceneTree()
                    }
                }
            }
        })
        fun clickable(c: JComponent) {
            c.addMouseListener(object : MouseAdapter() {
                override fun mouseClicked(e: MouseEvent) {
                    val chosen = JColorChooser.showDialog(this@StudioFrame, "Pick object color", Palette.hex(o.color))
                    if (chosen != null) {
                        o.color = String.format("#%06x", chosen.rgb and 0xFFFFFF)
                        hexLabel.text = o.color
                        swatch.repaint()
                        viewport.repaint()
                        refreshSceneTree()
                    }
                }
            })
        }
        clickable(hexLabel)
        colorRow.add(swatch, BorderLayout.WEST)
        colorRow.add(hexLabel, BorderLayout.CENTER)
        inspectorBody.add(row("Color", colorRow))

        val visRow = JPanel(FlowLayout(FlowLayout.LEFT, 4, 0))
        visRow.isOpaque = false
        val vis = JCheckBox("", !o.hidden)
        vis.isOpaque = false
        vis.background = Palette.bg
        vis.addActionListener { o.hidden = !vis.isSelected; viewport.repaint() }
        visRow.add(vis)
        visRow.add(label("Show in preview", 10, Palette.muted))
        inspectorBody.add(row("Visible", visRow))

        inspectorBody.add(Box.createVerticalStrut(6))
        val note = JTextArea("${o.detail}\nThis panel previews scene editing for the Studio interface. The compiler uses 2D canvas builtins (gfx_*); a full 3D scene runtime is not part of v0.1.")
        note.isEditable = false
        note.isOpaque = false
        note.lineWrap = true
        note.wrapStyleWord = true
        note.font = uiFont(10)
        note.foreground = Color(0x93a9cc)
        note.alignmentX = Component.LEFT_ALIGNMENT
        note.maximumSize = Dimension(Int.MAX_VALUE, 110)
        inspectorBody.add(note)
        inspectorBody.add(Box.createVerticalGlue())
        inspectorBody.revalidate()
        inspectorBody.repaint()
    }

    /* ======================= terminal ======================= */

    private object VectorColors {
        val ok = Color(0x86efac)
        val cmd = Color(0x93c5fd)
    }

    private fun termAppend(text: String, color: Color = Color(0xcfe1fb)) {
        if (!::terminal.isInitialized) return
        val doc: StyledDocument = terminal.styledDocument
        val attr = SimpleAttributeSet()
        StyleConstants.setForeground(attr, color)
        StyleConstants.setFontFamily(attr, monoFont(11).family)
        StyleConstants.setFontSize(attr, 11)
        try {
            if (doc.length > 0) doc.insertString(doc.length, "\n", attr)
            doc.insertString(doc.length, text, attr)
        } catch (_: Exception) { }
        SwingUtilities.invokeLater {
            val bar = (terminal.parent?.parent as? JScrollPane)?.verticalScrollBar
            bar?.value = bar?.maximum ?: 0
        }
    }

    private fun termClear() {
        terminal.text = ""
    }

    private fun addTerminalBootLines() {
        termAppend("Vesper Engine Studio v$ENGINE_VERSION", Palette.dim)
        termAppend("Kotlin desktop Studio (Kotlin/JVM + Swing) · native AOT toolchain · .vsp projects", Palette.dim)
        termAppend("No local web server and no browser: this is a native desktop window.", Palette.dim)
        termAppend("Use Run to execute the project headless, or Build to package APK + Windows + macOS + Linux.", Palette.dim)
        termAppend("", Palette.dim)
        termAppend("[engine] Kotlin Engine ready · project '${project.name}' loaded · entry ${project.entry}", Color(0x86efac))
    }

    /* ======================= run / build ======================= */

    private fun entryForRun(): String = project.entry.ifEmpty { project.scripts.firstOrNull() ?: "" }

    private fun runProject() {
        if (runBusy) return
        val entry = entryForRun()
        if (entry.isEmpty()) {
            termAppend("[error] No entry file. Create a .vsp file first.", Palette.red)
            return
        }
        runBusy = true
        runBtn.isEnabled = false
        termAppend("$ vesper run $entry --headless", VectorColors.cmd)
        termAppend("[run] compiling and running $entry (AOT via Clang) …", Palette.dim)
        val dir = File(project.dir)
        val exe = vesperExe
        Thread {
            val res = VesperRunner.run(dir, entry, exe)
            onEdt {
                if (res.output.isNotEmpty()) termAppend(res.output, if (res.ok) Color(0xcfe1fb) else Palette.red)
                else termAppend(if (res.ok) "(no output)" else "No output.", if (res.ok) Palette.dim else Palette.red)
                if (res.ok) termAppend("[done] headless run finished", VectorColors.ok)
                else termAppend("[done] run reported errors", Palette.red)
                runBusy = false
                runBtn.isEnabled = true
            }
        }.start()
    }

    private fun buildProject() {
        if (buildBusy) return
        val entry = entryForRun()
        if (entry.isEmpty()) {
            termAppend("[error] No entry file. Create a .vsp file first.", Palette.red)
            return
        }
        buildBusy = true
        buildBtn.isEnabled = false
        termAppend("$ vesper compile $entry --out build --no-prompt", VectorColors.cmd)
        termAppend("[build] packaging APK, Windows installer, macOS DMG, and Linux tar.gz …", Palette.dim)
        val dir = File(project.dir)
        val exe = vesperExe
        val name = project.name
        Thread {
            val res = VesperRunner.build(dir, entry, name, exe)
            onEdt {
                if (res.output.isNotEmpty()) termAppend(res.output, if (res.ok) Color(0xcfe1fb) else Palette.red)
                else termAppend(if (res.ok) "(no output)" else "No output.", if (res.ok) Palette.dim else Palette.red)
                if (res.ok) termAppend("[done] builds are in ${project.dir}/build", VectorColors.ok)
                else termAppend("[done] build failed — see output above", Palette.red)
                buildBusy = false
                buildBtn.isEnabled = true
            }
        }.start()
    }

    /* ======================= AI panel ======================= */

    private fun setAiVisible(visible: Boolean) {
        if (!::aiPanel.isInitialized) return
        aiPanel.isVisible = visible
        aiToggleBtn.toggled = visible
        contentPane.revalidate()
        contentPane.repaint()
    }

    private fun syncAiConfig() {
        if (!::baseField.isInitialized) return
        ai.baseUrl = baseField.text.trim().ifEmpty { "https://api.openai.com/v1" }
        ai.apiKey = String(keyField.password)
        ai.model = modelField.text.trim()
        ai.protocol = when (protocolCombo.selectedIndex) { 1 -> "openai"; 2 -> "anthropic"; else -> "auto" }
        ai.reasoning = when (reasoningCombo.selectedIndex) { 0 -> "low"; 2 -> "high"; 3 -> "deep"; else -> "medium" }
        AiConfigStore.save(ai)
    }

    private fun setAiStatus(msg: String, kind: String = "") {
        aiStatus.text = msg
        aiStatus.foreground = when (kind) {
            "err" -> Color(0xfca5a5)
            "ok" -> Color(0x86efac)
            else -> Palette.muted
        }
    }

    private fun fetchModels() {
        syncAiConfig()
        if (fetchModelsBtn.isEnabled.not()) return
        fetchModelsBtn.isEnabled = false
        fetchModelsBtn.text = "Fetching…"
        setAiStatus("Requesting model list from ${ai.baseUrl} …")
        val cfg = ai.copy()
        Thread {
            val res = AiClient.fetchModels(cfg.baseUrl, cfg.apiKey, cfg.model, cfg.protocol)
            onEdt {
                fetchModelsBtn.isEnabled = true
                fetchModelsBtn.text = "Fetch Models"
                if (!res.ok) {
                    setAiStatus(res.error.ifEmpty { "Could not fetch models." }, "err")
                    termAppend("[ai] ${res.error}", Palette.red)
                    return@onEdt
                }
                fetchedModels = res.models
                if (res.models.isNotEmpty() && !res.models.contains(ai.model)) {
                    ai.model = res.models.first()
                    modelField.text = ai.model
                    syncAiConfig()
                }
                val protoName = if (res.protocol == "anthropic") "Anthropic" else "OpenAI"
                setAiStatus("Connected via $protoName protocol · ${res.models.size} models found. Choose one or type a model name.", "ok")
                termAppend("[ai] ${res.models.size} models loaded from ${ai.baseUrl}", VectorColors.ok)
            }
        }.start()
    }

    private fun clearChat() {
        chatHistory.clear()
        bubbles.clear()
        bubbles.add(Bubble("system", "Conversation cleared. Your settings and attachments are kept."))
        renderChat()
    }

    private fun welcomeAiMessages() {
        bubbles.clear()
        bubbles.add(Bubble("system", "Vesper AI Agent is ready. Configure a model above, attach files or images, and ask for code."))
        bubbles.add(Bubble("assistant",
            "Hi — I'm the Vesper coding assistant.\n\nI can:\n- write and fix `.vsp` code\n- explain errors and suggest the smallest fix\n- work with your active editor file (toggle \"Send active file\")\n- read attached code files and images\n\nClick **Fetch Models** to load models from your OpenAI- or Anthropic-compatible endpoint, then tell me what to build."))
        renderChat()
    }

    private fun renderChat() {
        if (!::chatPane.isInitialized) return
        val html = buildString {
            append("<html><body>")
            for (b in bubbles) append(bubbleHtml(b))
            if (aiBusy) {
                append("<table width='90%' cellpadding='8' cellspacing='0'><tr><td bgcolor='#0f1b33'>")
                append("<font face='${uiFont(12).family}' color='#a78bfa' size='3'>Vesper AI is thinking…</font>")
                append("</td></tr></table><br>")
            }
            append("</body></html>")
        }
        try {
            chatPane.text = html
        } catch (_: Exception) { }
        SwingUtilities.invokeLater {
            chatScroll.verticalScrollBar.value = chatScroll.verticalScrollBar.maximum
        }
    }

    private fun escHtml(s: String): String = s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")

    private fun bubbleHtml(b: Bubble): String {
        val ui = uiFont(12).family
        val mono = monoFont(11).family
        val meta = if (b.meta.isEmpty()) "" else " &nbsp;·&nbsp; ${escHtml(b.meta)}"
        return when (b.role) {
            "user" -> {
                val body = escHtml(b.text).replace("\n", "<br>")
                "<table align='right' width='90%' cellpadding='7' cellspacing='0'><tr><td bgcolor='#1d4ed8'>" +
                    "<font face='$ui' color='#bfdbfe' size='1'><b>YOU</b>$meta</font><br>" +
                    "<font face='$ui' color='#ffffff' size='3'>$body</font>" +
                    "</td></tr></table><br>"
            }
            "assistant" -> {
                "<table width='96%' cellpadding='8' cellspacing='0'><tr><td bgcolor='#0f1b33'>" +
                    "<font face='$ui' color='#93a9cc' size='1'><b>VESPER AI</b>$meta</font><br>" +
                    "<font face='$ui' color='#dbe7fa' size='3'>${markdownToHtml(b.text, ui, mono)}</font>" +
                    "</td></tr></table><br>"
            }
            "error" -> {
                val body = escHtml(b.text).replace("\n", "<br>")
                "<table width='96%' cellpadding='8' cellspacing='0'><tr><td bgcolor='#3b1620'>" +
                    "<font face='$ui' color='#fca5a5' size='1'><b>ERROR</b></font><br>" +
                    "<font face='$ui' color='#fecaca' size='3'>$body</font>" +
                    "</td></tr></table><br>"
            }
            else -> {
                "<table align='center' width='96%' cellpadding='5' cellspacing='0'><tr><td>" +
                    "<font face='$ui' color='#8196b8' size='2'>${escHtml(b.text)}</font>" +
                    "</td></tr></table><br>"
            }
        }
    }

    private fun markdownToHtml(text: String, ui: String, mono: String): String {
        val sb = StringBuilder()
        val parts = text.split("```")
        for ((idx, part) in parts.withIndex()) {
            if (idx % 2 == 1) {
                var code = part
                val nl = code.indexOf('\n')
                if (nl >= 0) {
                    val first = code.substring(0, nl).trim()
                    if (first.isNotEmpty() && first.length < 20 && !first.contains(' ')) code = code.substring(nl + 1)
                }
                sb.append("<table width='100%' cellpadding='6' cellspacing='0'><tr><td bgcolor='#060b16'>")
                sb.append("<pre><font face='$mono' size='2' color='#cfe1fb'>").append(escHtml(code.trimEnd('\n'))).append("</font></pre>")
                sb.append("</td></tr></table>")
            } else {
                val lines = part.split("\n")
                for ((li, raw) in lines.withIndex()) {
                    var line = raw.trimEnd()
                    if (li == lines.size - 1 && line.isEmpty()) continue
                    if (line.isEmpty()) {
                        sb.append("<br>")
                        continue
                    }
                    val heading = Regex("^(#{1,4})\\s+(.*)$").find(line)
                    val bullet = Regex("^[-*]\\s+(.*)$").find(line)
                    when {
                        heading != null -> sb.append("<b><font color='#e6edf9'>").append(inlineMd(escHtml(heading.groupValues[2]), mono)).append("</font></b><br>")
                        bullet != null -> sb.append("• ").append(inlineMd(escHtml(bullet.groupValues[1]), mono)).append("<br>")
                        else -> sb.append(inlineMd(escHtml(line), mono)).append("<br>")
                    }
                }
            }
        }
        return sb.toString()
    }

    private fun inlineMd(escaped: String, mono: String): String {
        var s = escaped.replace(Regex("\\*\\*(.+?)\\*\\*"), "<b>$1</b>")
        s = s.replace(Regex("`([^`]+)`"), "<font face='$mono' color='#93c5fd'>$1</font>")
        return s
    }

    private fun refreshAttachments() {
        attachBar.removeAll()
        for ((i, f) in aiFiles.withIndex()) {
            attachBar.add(attachmentChip(f.name, false) { aiFiles.removeAt(i); refreshAttachments() })
        }
        for ((i, im) in aiImages.withIndex()) {
            attachBar.add(attachmentChip(im.name, true) { aiImages.removeAt(i); refreshAttachments() })
        }
        attachBar.isVisible = aiFiles.isNotEmpty() || aiImages.isNotEmpty()
        attachBar.revalidate()
        attachBar.repaint()
        aiPanel.revalidate()
    }

    private fun attachmentChip(name: String, image: Boolean, remove: () -> Unit): JComponent {
        val chip = RoundedPanel(if (image) Color(0x0f2438) else Color(0x101d36), 7,
            if (image) Palette.rgba(56, 189, 248, 0.35) else Palette.line2, pad = 3)
        chip.layout = BoxLayout(chip, BoxLayout.X_AXIS)
        chip.border = EmptyBorder(3, 7, 3, 3)
        chip.add(label(name, 10, if (image) Color(0xa5e3fb) else Color(0xbcd0ef)))
        chip.add(Box.createHorizontalStrut(4))
        val x = PillButton("×", fill = null, hoverFill = Color(0x22345a), fg = Color(0x7f95b8), stroke = null, font = uiFont(10), padX = 3, padY = 0)
        x.addActionListener { remove() }
        chip.add(x)
        return chip
    }

    private fun attachFiles() {
        val chooser = JFileChooser()
        chooser.isMultiSelectionEnabled = true
        chooser.dialogTitle = "Attach text files"
        chooser.fileFilter = FileNameExtensionFilter("Text and Vesper files", "vsp", "vspep", "txt", "md", "json", "xml", "html", "css", "js", "c", "h")
        if (chooser.showOpenDialog(this) != JFileChooser.APPROVE_OPTION) return
        for (f in chooser.selectedFiles) {
            if (aiFiles.size >= 8) {
                termAppend("[ai] Up to 8 text files per message.", Palette.amber)
                break
            }
            if (f.length() > 2L * 1024 * 1024) {
                termAppend("[ai] ${f.name} is larger than 2 MB — skipped.", Palette.amber)
                continue
            }
            try {
                aiFiles.add(AiFile(f.name, f.readText(StandardCharsets.UTF_8)))
            } catch (e: Exception) {
                termAppend("[ai] Could not read ${f.name}: ${e.message}", Palette.red)
            }
        }
        refreshAttachments()
    }

    private fun attachImages() {
        val chooser = JFileChooser()
        chooser.isMultiSelectionEnabled = true
        chooser.dialogTitle = "Attach images"
        chooser.fileFilter = FileNameExtensionFilter("Images (PNG, JPEG, GIF, WebP)", "png", "jpg", "jpeg", "gif", "webp")
        if (chooser.showOpenDialog(this) != JFileChooser.APPROVE_OPTION) return
        for (f in chooser.selectedFiles) {
            if (aiImages.size >= 4) {
                termAppend("[ai] Up to 4 images per message.", Palette.amber)
                break
            }
            val ext = f.extension.lowercase()
            val mime = when (ext) {
                "png" -> "image/png"
                "jpg", "jpeg" -> "image/jpeg"
                "gif" -> "image/gif"
                "webp" -> "image/webp"
                else -> null
            }
            if (mime == null) {
                termAppend("[ai] ${f.name}: use PNG, JPEG, GIF, or WebP.", Palette.amber)
                continue
            }
            if (f.length() > 8L * 1024 * 1024) {
                termAppend("[ai] ${f.name} is larger than 8 MB — skipped.", Palette.amber)
                continue
            }
            try {
                val data = Base64.getEncoder().encodeToString(f.readBytes())
                aiImages.add(AiImage(f.name, mime, data))
            } catch (e: Exception) {
                termAppend("[ai] Could not read ${f.name}: ${e.message}", Palette.red)
            }
        }
        refreshAttachments()
    }

    private val String.extension: String
        get() = substringAfterLast('.', "")

    private fun sendAi() {
        if (aiBusy) return
        syncAiConfig()
        val prompt = promptArea.text.trim()
        if (prompt.isEmpty() && aiFiles.isEmpty() && aiImages.isEmpty()) {
            aiHint.text = "Write a prompt or attach a file or image."
            aiHint.foreground = Palette.amber
            return
        }
        if (ai.model.isBlank()) {
            aiHint.text = "Set a model name (or click Fetch Models)."
            aiHint.foreground = Palette.amber
            modelField.requestFocusInWindow()
            return
        }
        aiBusy = true
        sendBtn.isEnabled = false
        aiHint.text = "Thinking…"
        aiHint.foreground = Color(0xa78bfa)

        val filesNow = aiFiles.toList()
        val imagesNow = aiImages.toList()
        val historyNow = chatHistory.takeLast(16).toList()
        val note = buildList {
            for (f in filesNow) add("file: ${f.name}")
            for (im in imagesNow) add("image: ${im.name}")
        }.joinToString(", ")
        bubbles.add(Bubble("user", prompt.ifEmpty { "(see attachments)" }, note))
        aiFiles.clear()
        aiImages.clear()
        refreshAttachments()
        promptArea.text = ""
        renderChat()

        val useContext = sendActiveFile.isSelected && activeFile != null && files[activeFile] != null
        val activePath = if (useContext) activeFile ?: "" else ""
        val activeContent = if (useContext) files[activeFile]?.content ?: "" else ""
        val req = AiChatRequest(
            baseUrl = ai.baseUrl, apiKey = ai.apiKey, model = ai.model, protocol = ai.protocol,
            reasoning = ai.reasoning, prompt = prompt, files = filesNow, images = imagesNow,
            history = historyNow, activePath = activePath, activeContent = activeContent
        )
        Thread {
            val res = AiClient.chat(req)
            onEdt {
                aiBusy = false
                sendBtn.isEnabled = true
                aiHint.text = "Ready"
                aiHint.foreground = Palette.muted
                when (res) {
                    is AiResult.Ok -> {
                        bubbles.add(Bubble("assistant", res.text, ai.reasoning))
                        var userHist = prompt.ifEmpty { "(attachments)" }
                        if (note.isNotEmpty()) userHist += "\n[$note]"
                        chatHistory.add(ChatTurn("user", userHist))
                        chatHistory.add(ChatTurn("assistant", res.text))
                        while (chatHistory.size > 24) chatHistory.removeAt(0)
                    }
                    is AiResult.Err -> {
                        bubbles.add(Bubble("error", res.error + "\n\nCheck the Base URL, API key, and model. This Studio app must be able to reach the provider."))
                        setAiStatus(res.error, "err")
                        termAppend("[ai] ${res.error}", Palette.red)
                    }
                }
                renderChat()
            }
        }.start()
    }

    /* ======================= help dialogs ======================= */

    private fun dialog(title: String, text: String) {
        val area = JTextArea(text, 16, 56)
        area.isEditable = false
        area.isOpaque = false
        area.lineWrap = true
        area.wrapStyleWord = true
        area.font = uiFont(12)
        area.foreground = Palette.text
        area.background = Palette.panel
        area.border = EmptyBorder(8, 8, 8, 8)
        JOptionPane.showMessageDialog(this, area, title, JOptionPane.PLAIN_MESSAGE)
    }

    private fun showAbout() {
        dialog("Vesper Engine v$ENGINE_VERSION",
            "Kotlin desktop Studio (Kotlin/JVM + Swing). No local web server and no browser.\n\n" +
            "• Project: ${project.name}\n" +
            "• Entry: ${entryForRun()}\n" +
            "• Engine: Vesper Engine $ENGINE_VERSION ($mode) · Kotlin desktop app\n" +
            "• Compiler: Vesper AOT toolchain (vesper run / vesper compile)\n" +
            "• Scene Preview is an interactive Studio demo canvas, not the Vesper runtime.\n" +
            "• AI requests go directly from this app to your Base URL.")
    }

    private fun showShortcuts() {
        dialog("Keyboard shortcuts",
            "Ctrl+S — save active file\n" +
            "Ctrl+B — build installers\n" +
            "Ctrl+N — new .vsp file\n" +
            "F5 — run headless\n" +
            "Ctrl+Enter — send AI prompt\n" +
            "Tab — insert two spaces in editor\n" +
            "Esc — close dialogs and menus")
    }

    private fun showLimits() {
        dialog("Preview vs. real runtime",
            "Real in this build:\n" +
            "• AOT compiler and native runtime\n" +
            "• Project loading, file editing/saving, headless run, installer build\n" +
            "• Kotlin desktop Studio + direct AI client (OpenAI / Anthropic compatible)\n" +
            "• 2D game canvas in Vesper apps (gfx_* builtins)\n\n" +
            "Studio demo only:\n" +
            "• The voxel Scene Preview and Scene/Inspector panel are an interactive interface preview. They are not a 3D engine and do not drive the compiled runtime.\n\n" +
            "Limits:\n" +
            "• Android APK is a signed WebView preview shell.\n" +
            "• Linux/macOS native UI uses a console fallback.\n" +
            "• Studio Run is headless only; the game window does not open inside Studio.")
    }

    private fun refreshAll() {
        title = "${project.name} — Vesper Engine Studio"
        projectNameTop.text = project.name
        refreshExplorer()
        refreshTabs()
        refreshSceneTree()
        refreshInspector()
        refreshAttachments()
        updateFileStatus()
        updateEngineStatus()
    }
}

/** Generates the app icon (gradient rounded square with a V). */
fun appIcon(size: Int): BufferedImage {
    val img = BufferedImage(size, size, BufferedImage.TYPE_INT_ARGB)
    val g = img.createGraphics()
    g.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON)
    g.setRenderingHint(RenderingHints.KEY_TEXT_ANTIALIASING, RenderingHints.VALUE_TEXT_ANTIALIAS_ON)
    g.paint = GradientPaint(0f, 0f, Color(0x67e8f9), size.toFloat(), size.toFloat(), Color(0x8b5cf6))
    val r = size * 0.28f
    g.fill(RoundRectangle2D.Float(size * 0.05f, size * 0.05f, size * 0.9f, size * 0.9f, r, r))
    g.color = Color(0x04121f)
    g.font = uiFont((size * 0.56).toInt().coerceAtLeast(8), true)
    val fm = g.fontMetrics
    g.drawString("V", (size - fm.stringWidth("V")) / 2, (size + fm.ascent - fm.descent) / 2)
    g.dispose()
    return img
}
