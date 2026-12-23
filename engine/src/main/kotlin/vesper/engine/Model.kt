package vesper.engine

import java.io.File
import java.nio.charset.StandardCharsets

/** Vesper Engine — project, scene, and AI data model (Kotlin desktop Studio). */

const val ENGINE_VERSION = "0.1.0"

data class Project(
    var name: String = "Vesper Project",
    var version: String = "0.1.0",
    var entry: String = "main.vsp",
    var path: String = "",
    var dir: String = "",
    var winW: Int = 1280,
    var winH: Int = 720,
    val scripts: MutableList<String> = mutableListOf()
)

fun normalizeSlashes(p: String): String = p.replace('\\', '/')

fun stripQuotes(raw: String): String {
    val t = raw.trim()
    if (t.length >= 2) {
        val f = t.first()
        val l = t.last()
        if ((f == '"' && l == '"') || (f == '\'' && l == '\'')) return t.substring(1, t.length - 1)
    }
    return t
}

/** A relative path is safe when it stays inside the project folder. */
fun safeRelPath(rel: String): Boolean {
    val t = rel.trim()
    if (t.isEmpty()) return false
    if (t.startsWith("/") || t.startsWith("\\")) return false
    if (t.contains("..") || t.contains(":")) return false
    return true
}

fun pkgFromName(name: String): String {
    val n = name.lowercase()
    val clean = buildString {
        for (c in n) if (c in 'a'..'z' || c in '0'..'9') append(c)
    }.ifEmpty { "app" }
    val safe = if (clean.first() in '0'..'9') "app$clean" else clean
    return "com.vesper.$safe"
}

fun addScriptIfNew(p: Project, name0: String): Boolean {
    val name = normalizeSlashes(name0)
    if (name.isNotEmpty() && !p.scripts.contains(name)) {
        p.scripts.add(name)
        return true
    }
    return false
}

fun refreshScripts(p: Project) {
    if (p.entry.isNotEmpty()) addScriptIfNew(p, p.entry)
    val dir = File(p.dir)
    val root = dir.listFiles() ?: emptyArray()
    for (f in root.sortedBy { it.name.lowercase() }) {
        if (f.isFile && f.name.lowercase().endsWith(".vsp")) addScriptIfNew(p, f.name)
    }
    val src = File(dir, "src")
    val srcFiles = src.listFiles() ?: emptyArray()
    for (f in srcFiles.sortedBy { it.name.lowercase() }) {
        if (f.isFile && f.name.lowercase().endsWith(".vsp")) addScriptIfNew(p, "src/" + f.name)
    }
}

fun loadProject(projectFile: String?, cwd: String): Project {
    val p = Project()
    val path = (projectFile ?: "").trim()
    if (path.isEmpty()) {
        p.dir = normalizeSlashes(File(cwd).absolutePath)
        refreshScripts(p)
        if (p.scripts.isEmpty()) p.scripts.add(p.entry)
        return p
    }
    val abs = normalizeSlashes(File(path).absolutePath)
    p.path = abs
    p.dir = normalizeSlashes(File(abs).parentFile?.absolutePath ?: File(cwd).absolutePath)
    val text = try { File(abs).readText(StandardCharsets.UTF_8) } catch (e: Exception) { "" }
    if (text.isEmpty()) {
        refreshScripts(p)
        return p
    }
    var section = ""
    var sawEntry = false
    for (rawLine in text.split("\n")) {
        val line = rawLine.trim()
        if (line.isEmpty() || line.startsWith("#") || line.startsWith("//")) continue
        if (line.startsWith("[") && line.endsWith("]")) {
            section = line.substring(1, line.length - 1).trim().lowercase()
            continue
        }
        val eq = line.indexOf('=')
        if (eq <= 0) continue
        val key = line.substring(0, eq).trim().lowercase()
        val value = line.substring(eq + 1).trim()
        if (section == "project") {
            when (key) {
                "name" -> stripQuotes(value).let { if (it.isNotEmpty()) p.name = it }
                "entry" -> stripQuotes(value).let { if (it.isNotEmpty()) { p.entry = normalizeSlashes(it); sawEntry = true } }
                "version" -> stripQuotes(value).let { if (it.isNotEmpty()) p.version = it }
                "scripts" -> {
                    var inner = value
                    if (inner.startsWith("[") && inner.endsWith("]")) inner = inner.substring(1, inner.length - 1)
                    for (item in inner.split(",")) {
                        val nm = normalizeSlashes(stripQuotes(item))
                        if (nm.isNotEmpty()) addScriptIfNew(p, nm)
                    }
                }
            }
        }
        if (section == "window") {
            when (key) {
                "width" -> value.trim().toIntOrNull()?.let { if (it > 0) p.winW = it }
                "height" -> value.trim().toIntOrNull()?.let { if (it > 0) p.winH = it }
            }
        }
    }
    if (!sawEntry) {
        if (File(p.dir, "src/main.vsp").isFile) p.entry = "src/main.vsp"
        else if (File(p.dir, "main.vsp").isFile) p.entry = "main.vsp"
    }
    refreshScripts(p)
    if (p.scripts.isEmpty()) p.scripts.add(p.entry)
    return p
}

fun saveProject(p: Project): String? {
    if (p.path.isEmpty()) p.path = normalizeSlashes(File(p.dir, "project.vspep").absolutePath)
    val lines = buildString {
        append("# Vesper Engine project — edit in Studio or with a text editor.\n")
        append("[project]\n")
        append("name = ").append(p.name).append('\n')
        append("entry = ").append(p.entry).append('\n')
        append("version = ").append(p.version).append('\n')
        append("scripts = ").append(p.scripts.joinToString(", ")).append('\n')
        append("\n[window]\n")
        append("width = ").append(p.winW).append('\n')
        append("height = ").append(p.winH).append('\n')
    }
    return try {
        val f = File(p.path)
        f.parentFile?.mkdirs()
        f.writeText(lines, StandardCharsets.UTF_8)
        null
    } catch (e: Exception) {
        "Could not save project file ${p.path}: ${e.message}"
    }
}

/* ---------------- AI settings ---------------- */

data class AiConfig(
    var baseUrl: String = "https://api.openai.com/v1",
    var apiKey: String = "",
    var model: String = "gpt-4o-mini",
    var protocol: String = "auto",
    var reasoning: String = "medium"
)

object AiConfigStore {
    private val file = File(System.getProperty("user.home") ?: ".", ".vesper/engine-ai.properties")

    fun load(): AiConfig {
        val c = AiConfig()
        try {
            if (file.isFile) {
                val props = java.util.Properties()
                file.inputStream().use { props.load(it) }
                props.getProperty("base_url")?.let { if (it.isNotBlank()) c.baseUrl = it }
                props.getProperty("api_key")?.let { c.apiKey = it }
                props.getProperty("model")?.let { if (it.isNotBlank()) c.model = it }
                props.getProperty("protocol")?.let { if (it.isNotBlank()) c.protocol = it }
                props.getProperty("reasoning")?.let { if (it.isNotBlank()) c.reasoning = it }
            }
        } catch (_: Exception) { }
        return c
    }

    fun save(c: AiConfig) {
        try {
            file.parentFile?.mkdirs()
            val props = java.util.Properties()
            props.setProperty("base_url", c.baseUrl)
            props.setProperty("api_key", c.apiKey)
            props.setProperty("model", c.model)
            props.setProperty("protocol", c.protocol)
            props.setProperty("reasoning", c.reasoning)
            file.outputStream().use { props.store(it, "Vesper Engine Studio AI settings (local machine only)") }
        } catch (_: Exception) { }
    }
}

/* ---------------- scene preview objects ---------------- */

data class SceneObject(
    val id: String,
    var name: String,
    val kind: String,
    val glyph: String,
    var color: String,
    var pos: DoubleArray,
    val detail: String,
    var hidden: Boolean = false
)

fun defaultSceneObjects(): List<SceneObject> = listOf(
    SceneObject("ground", "World", "World", "W", "#334155", doubleArrayOf(0.0, -0.8, 0.0), "Ground plane · grid 0.5 m"),
    SceneObject("island", "Voxel Island", "Mesh", "▣", "#22c55e", doubleArrayOf(0.0, 0.0, 0.0), "48 voxels · grass top, dirt and stone base"),
    SceneObject("spawn", "Spawn Point", "Marker", "◆", "#38bdf8", doubleArrayOf(2.1, 1.1, 0.7), "Player start · crystal marker"),
    SceneObject("player", "Player", "Character", "●", "#f59e0b", doubleArrayOf(0.9, 1.0, 1.5), "Capsule placeholder · team any"),
    SceneObject("tree", "Golden Tree", "Mesh", "♣", "#f97316", doubleArrayOf(-2.2, 1.0, -1.2), "Voxel tree · autumn leaves"),
    SceneObject("sun", "Sun", "Light", "☀", "#fde68a", doubleArrayOf(3.4, 3.0, -2.6), "Directional light · warm golden hour"),
    SceneObject("camera", "Camera", "Camera", "◉", "#a78bfa", doubleArrayOf(4.4, 3.2, 4.4), "Perspective 45° · orbit controls")
)
