package vesper.engine

import java.io.File
import java.nio.charset.StandardCharsets
import java.util.concurrent.TimeUnit

/** Runs the Vesper AOT toolchain (vesper run / vesper compile) for the Studio. */
object VesperRunner {
    data class Result(val ok: Boolean, val output: String, val command: String)

    fun findVesper(): String {
        val env = System.getenv("VSP_VESPER_EXE")?.trim().orEmpty()
        if (env.isNotEmpty() && File(env).isFile) return env
        val exeNames = if (isWindows()) listOf("vesper.exe") else listOf("vesper")
        val cands = mutableListOf<File>()
        try {
            val jar = File(VesperRunner::class.java.protectionDomain.codeSource.location.toURI())
            val jarDir = jar.parentFile ?: File(".")
            for (n in exeNames) {
                cands.add(File(jarDir, n))
                cands.add(File(jarDir.parentFile, n))
                cands.add(File(jarDir.parentFile?.parentFile, n))
            }
            // repo checkouts: engine/vesper-engine.jar -> ../compiler/target/.../vesper
            val parent = jarDir.parentFile
            val grand = parent?.parentFile
            // repo checkouts: engine/vesper-engine.jar -> ../compiler/target/.../vesper
            for (root in listOf(jarDir, parent, grand)) {
                if (root == null) continue
                cands.add(File(root, "compiler/target/x86_64-pc-windows-gnu/release/vesper.exe"))
                cands.add(File(root, "compiler/target/release/vesper.exe"))
                cands.add(File(root, "compiler/target/x86_64-unknown-linux-musl/release/vesper"))
                cands.add(File(root, "compiler/target/release/vesper"))
            }
        } catch (_: Exception) { }
        val cwd = File(".").absoluteFile
        for (n in exeNames) {
            cands.add(File(cwd, n))
            cands.add(File(cwd, "compiler/target/x86_64-pc-windows-gnu/release/$n"))
            cands.add(File(cwd, "compiler/target/x86_64-unknown-linux-musl/release/$n"))
            cands.add(File(cwd, "compiler/target/release/$n"))
        }
        for (c in cands) if (c.isFile) return c.absolutePath
        return if (isWindows()) "vesper.exe" else "vesper"
    }

    fun isWindows(): Boolean = System.getProperty("os.name").lowercase().contains("win")

    private fun execute(command: List<String>, projectDir: File): Pair<Int, String> {
        return try {
            val pb = ProcessBuilder(command)
            pb.directory(projectDir)
            pb.redirectErrorStream(true)
            val proc = pb.start()
            val out = proc.inputStream.readBytes().toString(StandardCharsets.UTF_8)
            proc.waitFor(10, TimeUnit.MINUTES)
            Pair(proc.exitValue(), out)
        } catch (e: Exception) {
            Pair(-1, "Could not start ${command.firstOrNull() ?: "vesper"}: ${e.message}")
        }
    }

    fun run(projectDir: File, entry: String, vesperExe: String = findVesper()): Result {
        val cmd = listOf(vesperExe, "run", entry, "--headless")
        val (code, out) = execute(cmd, projectDir)
        return Result(ok = code == 0, output = out.trimEnd(), command = "vesper run $entry --headless")
    }

    fun build(projectDir: File, entry: String, projectName: String, vesperExe: String = findVesper()): Result {
        val nm = projectName.replace("\"", "'")
        val pkg = pkgFromName(projectName)
        val cmd = listOf(vesperExe, "compile", entry, "--name", nm, "--package", pkg, "--out", "build", "--no-prompt")
        val (code, out) = execute(cmd, projectDir)
        return Result(ok = code == 0, output = out.trimEnd(), command = "vesper compile $entry --name \"$nm\" --package $pkg --out build --no-prompt")
    }
}
