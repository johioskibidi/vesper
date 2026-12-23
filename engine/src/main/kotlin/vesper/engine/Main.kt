package vesper.engine

import java.awt.image.BufferedImage
import java.io.File
import javax.imageio.ImageIO
import javax.swing.SwingUtilities
import kotlin.system.exitProcess

/**
 * Vesper Engine entry point — Kotlin desktop Studio.
 * Starts a native desktop window (Kotlin/JVM + Swing). There is no HTTP server and no browser UI.
 */
fun main(args: Array<String>) {
    var projectArg: String? = null
    var mode = "production"
    var screenshotPath: String? = null
    var width = 1600
    var height = 1000
    var showHelp = false
    var i = 0
    while (i < args.size) {
        when (val a = args[i]) {
            "--project", "-p" -> {
                i++
                if (i < args.size) projectArg = args[i]
            }
            "--dev" -> mode = "development"
            "--no-open" -> { /* desktop window only; kept for command compatibility */ }
            "--port" -> { i++ /* ignored: the Engine is a desktop app, not a server */ }
            "--screenshot" -> {
                i++
                if (i < args.size) screenshotPath = args[i]
            }
            "--size" -> {
                i++
                val s = args.getOrNull(i) ?: ""
                val parts = s.lowercase().split("x")
                if (parts.size == 2) {
                    parts[0].toIntOrNull()?.let { if (it >= 640) width = it }
                    parts[1].toIntOrNull()?.let { if (it >= 480) height = it }
                }
            }
            "--help", "-h" -> showHelp = true
            else -> if (!a.startsWith("--") && projectArg == null) projectArg = a
        }
        i++
    }
    if (showHelp) {
        printHelp()
        return
    }

    val cwd = System.getProperty("user.dir") ?: "."
    val projectFile = resolveProjectFile(projectArg, cwd)
    if (projectFile == null) {
        System.err.println("vesper-engine: no project found.")
        System.err.println("  Pass a .vspep file or folder, or run inside a folder that has project.vspep.")
        exitProcess(1)
    }
    val project = loadProject(projectFile, cwd)
    val vesperExe = VesperRunner.findVesper()
    setupTheme()

    val shot = screenshotPath
    SwingUtilities.invokeLater {
        val frame = StudioFrame(project, mode, vesperExe)
        if (shot != null) {
            // Render the real Studio window to a PNG (used for tests and documentation).
            frame.isUndecorated = true
            frame.setSize(width, height)
            frame.setLocationRelativeTo(null)
            frame.isVisible = true
            frame.validate()
            val timer = javax.swing.Timer(1400) {
                try {
                    frame.validate()
                    val img = BufferedImage(width, height, BufferedImage.TYPE_INT_RGB)
                    val g = img.createGraphics()
                    frame.rootPane.paint(g)
                    g.dispose()
                    val out = File(shot)
                    out.parentFile?.mkdirs()
                    ImageIO.write(img, "png", out)
                    println("[vesper-engine] screenshot written: ${out.absolutePath}")
                } catch (e: Exception) {
                    System.err.println("[vesper-engine] screenshot failed: ${e.message}")
                    exitProcess(1)
                }
                frame.dispose()
                exitProcess(0)
            }
            timer.isRepeats = false
            timer.start()
        } else {
            frame.isVisible = true
        }
    }
}

private fun printHelp() {
    println("Vesper Engine $ENGINE_VERSION — Kotlin desktop Studio")
    println("Usage: vesper-engine [project.vspep|folder] [--project PATH] [--dev]")
    println()
    println("Opens a native desktop window (Kotlin/JVM + Swing). No local web server, no browser.")
    println("  --project, -p PATH   Project file or folder (default: ./project.vspep, else the starter project)")
    println("  --dev                Development mode badge")
    println("  --screenshot FILE    Render the Studio window to a PNG file and exit (testing)")
    println("  --size WxH           Screenshot size (default 1600x1000)")
    println("  --help, -h           Show this help")
    println()
    println("Compatibility flags --port and --no-open are accepted but have no effect (no server).")
}

private fun jarDir(): File? = try {
    File(MainMarker::class.java.protectionDomain.codeSource.location.toURI()).parentFile
} catch (_: Exception) {
    null
}

private object MainMarker

/** Locates the .vspep file: explicit path, ./project.vspep, or a writable copy of the bundled starter. */
fun resolveProjectFile(explicit: String?, cwd: String): String? {
    if (!explicit.isNullOrBlank()) {
        var f = File(explicit)
        if (!f.isAbsolute) f = File(cwd, explicit)
        if (f.isDirectory) f = File(f, "project.vspep")
        return if (f.isFile) f.absolutePath else null
    }
    val cwdFile = File(cwd)
    val local = File(cwdFile, "project.vspep")
    if (local.isFile) return local.absolutePath

    val roots = mutableListOf<File>()
    jarDir()?.let { jd ->
        roots.add(jd)
        jd.parentFile?.let { roots.add(it) }
    }
    roots.add(cwdFile)
    roots.add(cwdFile.parentFile ?: cwdFile)

    for (root in roots) {
        for (sub in listOf("starter", "engine/starter")) {
            val starter = File(root, sub)
            if (!File(starter, "project.vspep").isFile) continue
            val home = File(System.getProperty("user.home") ?: ".", ".vesper/projects/starter")
            if (!File(home, "project.vspep").isFile) {
                try { copyDir(starter, home) } catch (_: Exception) { }
            }
            val userProj = File(home, "project.vspep")
            return if (userProj.isFile) userProj.absolutePath else File(starter, "project.vspep").absolutePath
        }
    }
    return null
}

private fun copyDir(src: File, dst: File) {
    dst.mkdirs()
    val entries = src.listFiles() ?: return
    for (e in entries) {
        val to = File(dst, e.name)
        if (e.isDirectory) copyDir(e, to) else {
            to.parentFile?.mkdirs()
            e.copyTo(to, overwrite = true)
        }
    }
}
