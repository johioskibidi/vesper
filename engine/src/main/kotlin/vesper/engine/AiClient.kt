package vesper.engine

import com.google.gson.JsonArray
import com.google.gson.JsonElement
import com.google.gson.JsonObject
import com.google.gson.JsonParser
import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import java.time.Duration

/**
 * Vesper Engine — AI client for OpenAI- and Anthropic-compatible endpoints.
 * The Studio calls providers directly from this Kotlin app; there is no local HTTP server.
 */

data class AiFile(val name: String, val content: String)
data class AiImage(val name: String, val mime: String, val data: String) // data = base64
data class ChatTurn(val role: String, val content: String)

data class AiChatRequest(
    val baseUrl: String,
    val apiKey: String,
    val model: String,
    val protocol: String,
    val reasoning: String,
    val prompt: String,
    val files: List<AiFile>,
    val images: List<AiImage>,
    val history: List<ChatTurn>,
    val activePath: String,
    val activeContent: String
)

sealed class AiResult {
    data class Ok(val text: String) : AiResult()
    data class Err(val error: String) : AiResult()
}

data class ModelsResult(
    val ok: Boolean,
    val protocol: String = "openai",
    val models: List<String> = emptyList(),
    val error: String = ""
)

object AiClient {
    private val http: HttpClient by lazy {
        HttpClient.newBuilder()
            .connectTimeout(Duration.ofSeconds(20))
            .followRedirects(HttpClient.Redirect.NORMAL)
            .build()
    }

    private data class Resp(val status: Int, val body: String)

    private fun hasPathAfterScheme(url: String): Boolean {
        val i = url.indexOf("://")
        if (i < 0) return false
        return url.substring(i + 3).contains("/")
    }

    fun effectiveProtocol(protocol: String, base: String, model: String): String {
        val p = protocol.trim().lowercase()
        if (p == "anthropic" || p == "openai") return p
        val b = base.lowercase()
        val m = model.lowercase()
        if (b.contains("anthropic")) return "anthropic"
        if (m.startsWith("claude")) return "anthropic"
        return "openai"
    }

    fun normalizeBase(rawBase: String): String {
        var b = rawBase.trim().trimEnd('/')
        for (suffix in listOf("/chat/completions", "/messages", "/models")) {
            if (b.endsWith(suffix)) b = b.dropLast(suffix.length)
        }
        if (!hasPathAfterScheme(b)) b += "/v1"
        return b.trimEnd('/')
    }

    fun anthropicBase(rawBase: String): String {
        var b = rawBase.trim().trimEnd('/')
        for (suffix in listOf("/messages", "/models")) {
            if (b.endsWith(suffix)) b = b.dropLast(suffix.length)
        }
        if (!hasPathAfterScheme(b)) {
            b += "/v1"
        } else if (!b.endsWith("/v1") && b.lowercase().contains("api.anthropic.com")) {
            b += "/v1"
        }
        return b.trimEnd('/')
    }

    private fun httpCall(method: String, url: String, headers: Map<String, String>, body: String?, timeoutSeconds: Long): Resp? {
        return try {
            val b = HttpRequest.newBuilder(URI.create(url)).timeout(Duration.ofSeconds(timeoutSeconds))
            for ((k, v) in headers) b.header(k, v)
            val publisher = if (body == null) HttpRequest.BodyPublishers.noBody() else HttpRequest.BodyPublishers.ofString(body)
            b.method(method, publisher)
            val res = http.send(b.build(), HttpResponse.BodyHandlers.ofString())
            Resp(res.statusCode(), res.body() ?: "")
        } catch (e: Exception) {
            null
        }
    }

    private fun authHeaders(protocol: String, apiKey: String): MutableMap<String, String> {
        val h = linkedMapOf("Content-Type" to "application/json", "Accept" to "application/json")
        if (protocol == "anthropic") {
            if (apiKey.isNotEmpty()) h["x-api-key"] = apiKey
            h["anthropic-version"] = "2023-06-01"
        } else if (apiKey.isNotEmpty()) {
            h["Authorization"] = "Bearer $apiKey"
        }
        return h
    }

    fun normLevel(level: String): String = when (level.trim().lowercase()) {
        "low", "high", "deep" -> level.trim().lowercase()
        else -> "medium"
    }

    private fun snippet(s: String, n: Int = 300): String {
        val oneLine = s.replace(Regex("\\s+"), " ").trim()
        return if (oneLine.length > n) oneLine.substring(0, n) + "…" else oneLine
    }

    private fun apiError(resp: Resp): String? {
        val parsed = try { JsonParser.parseString(resp.body) } catch (_: Exception) { null }
        if (parsed != null && parsed.isJsonObject) {
            val o = parsed.asJsonObject
            val err = o.get("error")
            if (err != null && err.isJsonObject) {
                val msg = err.asJsonObject.get("message")
                if (msg != null && msg.isJsonPrimitive) return msg.asString
            }
            if (err != null && err.isJsonPrimitive) return err.asString
            val msg = o.get("message")
            if (msg != null && msg.isJsonPrimitive && resp.status >= 400) return msg.asString
        }
        if (resp.status >= 400) return "HTTP ${resp.status}: ${snippet(resp.body)}"
        return null
    }

    fun systemPrompt(level: String, activePath: String, activeContent: String): String {
        val lv = normLevel(level).uppercase()
        val s = StringBuilder()
        s.append("You are Vesper AI Agent inside Vesper Engine Studio, the Kotlin desktop coding studio for the Vesper programming language.")
        s.append("\nHelp the user write, fix, refactor, and explain Vesper code. Be concrete and correct.")
        s.append("\nVesper quick facts:")
        s.append("\n- Source files use .vsp; Vesper Engine projects use .vspep (INI-like: [project] name, entry, version, scripts; [window] width, height).")
        s.append("\n- Simple syntax: `ui = enabled`, `fullscreentoggle(f11) = true`, `game = enable`; a standalone string or math expression prints itself.")
        s.append("\n- Media and files: playvideo(src), playaudio(src), playimage(src), readfile(path_or_url), writefile(path, data), downloadfile(url), appendfile(path, data), fileexists(path), listdir(path).")
        s.append("\n- LAN: openlan(port), joinlan(host, port), lansend(msg), lanrecv(), lanclients(), lanclose().")
        s.append("\n- UI: window(title, w, h), frame(x, y, w, h, color), label(text, x, y, size, color, w, h), button(text, x, y, w, h, callback, color, textcolor), inputbox(placeholder, x, y, w, h, value), textbox(text, x, y, w, h, readonly), begincolumn(...), beginrow(...), endlayout(), onclick(widget, callback), inputvalue(widget), settext(widget, text), setcolor(widget, color).")
        s.append("\n- Game canvas: gfx_loop(fn(dt) { ... }), gfx_clear(color), gfx_rect(x, y, w, h, color), gfx_circle(x, y, r, color), gfx_line(x1, y1, x2, y2, width, color), gfx_poly(...), gfx_text(text, x, y, size, color), gfx_key(keycode), gfx_mousex(), gfx_mousey(), gfxwidth(), gfxheight(), gfx_quit().")
        s.append("\n- Language: fn, let, var, const, struct, class with init/extends/implements, interface, generics `fn id<T>(x: T) -> T`, List<T> with push/pop/get/set/len/join/clear, async fn + await, spawn(fn() { ... }), unsafe pointers (alloc/free, *int, &x, *p, `as` casts), `import \"file.vsp\"`.")
        s.append("\n- Standard library: JSON helpers (jsonget, jsonstr, jsonint, jsonfloat, jsonbool, jsonarraylen, jsonarrayget, jsonescape), crypto (sha256, sha512, hmacsha256, pbkdf2, base64encode, base64decode, randomhex, uuid), string helpers (split, join, replace, indexof, contains, startswith, endswith, urldecode, urlencode).")
        s.append("\n- HTTP: httpget(url), httppost(url, body, content_type), httprequest(method, url, headers, body), httpserve(port, handler). Handler returns \"<status> <content-type>\\n<body>\".")
        s.append("\n- Build: `vesper run file.vsp` runs AOT; `vesper compile file.vspp --name Name --package com.example.app` makes APK, Windows installer, macOS DMG, and Linux tar.gz.")
        s.append("\n- Be honest about v0.1 limits: Android APK is a signed WebView preview shell, Linux/macOS native UI uses a console fallback, and Vesper Engine is a Kotlin desktop project studio plus a preview canvas, not an AAA engine. Never claim unsupported features work.")
        s.append("\nReasoning level: ").append(lv).append(". Think carefully before answering. Give complete changed code and a short explanation. For bugs, name the likely cause first.")
        if (activePath.isNotEmpty()) {
            s.append("\n\nActive editor file: ").append(activePath).append("\n```\n").append(activeContent).append("\n```")
        }
        return s.toString()
    }

    /* ---------------- models ---------------- */

    fun fetchModels(baseUrl: String, apiKey: String, model: String, protocol: String): ModelsResult {
        val base = baseUrl.trim().ifEmpty { "https://api.openai.com/v1" }
        val proto = effectiveProtocol(protocol, base, model)
        val url = if (proto == "anthropic") anthropicBase(base) + "/models" else normalizeBase(base) + "/models"
        val resp = httpCall("GET", url, authHeaders(proto, apiKey), null, 30)
            ?: return ModelsResult(ok = false, protocol = proto, error = "No response from $url. Check the Base URL and your network.")
        val parsed = try { JsonParser.parseString(resp.body) } catch (_: Exception) { null }
        if (parsed == null || !parsed.isJsonObject) {
            return ModelsResult(ok = false, protocol = proto, error = "Unexpected response from $url: ${snippet(resp.body)}")
        }
        val root = parsed.asJsonObject
        val err = root.get("error")
        if (err != null && err.isJsonObject) {
            val msg = err.asJsonObject.get("message")
            if (msg != null && msg.isJsonPrimitive) return ModelsResult(ok = false, protocol = proto, error = "API error: ${msg.asString}")
        }
        val arr = when {
            root.get("data")?.isJsonArray == true -> root.getAsJsonArray("data")
            root.get("models")?.isJsonArray == true -> root.getAsJsonArray("models")
            else -> null
        } ?: return ModelsResult(ok = false, protocol = proto, error = "No models found at $url. Response: ${snippet(resp.body)}")
        val names = mutableListOf<String>()
        for (el in arr) {
            if (!el.isJsonObject) continue
            val o = el.asJsonObject
            val id = o.get("id")?.takeIf { it.isJsonPrimitive }?.asString
                ?: o.get("name")?.takeIf { it.isJsonPrimitive }?.asString
            if (!id.isNullOrBlank() && !names.contains(id)) names.add(id)
        }
        if (names.isEmpty()) return ModelsResult(ok = false, protocol = proto, error = "No model names were found in the endpoint response.")
        return ModelsResult(ok = true, protocol = proto, models = names)
    }

    /* ---------------- chat ---------------- */

    private fun userText(req: AiChatRequest): String {
        val t = StringBuilder(req.prompt)
        for (f in req.files) {
            t.append("\n\n--- Attached file: ").append(f.name).append(" ---\n```\n").append(f.content).append("\n```")
        }
        return t.toString()
    }

    private fun userContentOpenAi(req: AiChatRequest): JsonElement {
        val text = userText(req)
        if (req.images.isEmpty()) return com.google.gson.JsonPrimitive(text)
        val parts = JsonArray()
        val textPart = JsonObject()
        textPart.addProperty("type", "text")
        textPart.addProperty("text", text)
        parts.add(textPart)
        for (img in req.images) {
            val part = JsonObject()
            part.addProperty("type", "image_url")
            val iu = JsonObject()
            iu.addProperty("url", "data:${img.mime.ifEmpty { "image/png" }};base64,${img.data}")
            part.add("image_url", iu)
            parts.add(part)
        }
        return parts
    }

    private fun openAiBody(req: AiChatRequest, model: String, sys: String): String {
        val root = JsonObject()
        root.addProperty("model", model)
        val msgs = JsonArray()
        msgs.add(JsonObject().apply { addProperty("role", "system"); addProperty("content", sys) })
        for (h in req.history) {
            val role = if (h.role == "assistant") "assistant" else "user"
            msgs.add(JsonObject().apply { addProperty("role", role); addProperty("content", h.content) })
        }
        msgs.add(JsonObject().apply { addProperty("role", "user"); add("content", userContentOpenAi(req)) })
        root.add("messages", msgs)
        val lb = req.baseUrl.lowercase()
        val lm = model.lowercase()
        if (lb.contains("api.openai.com") || lm.startsWith("o1") || lm.startsWith("o3") || lm.startsWith("o4") || lm.startsWith("gpt-5")) {
            val lvl = normLevel(req.reasoning)
            val effort = when (lvl) { "low" -> "low"; "high", "deep" -> "high"; else -> "medium" }
            root.addProperty("reasoning_effort", effort)
        }
        return root.toString()
    }

    private fun anthropicBody(req: AiChatRequest, model: String, sys: String): String {
        val lvl = normLevel(req.reasoning)
        val maxTokens = when (lvl) { "low" -> 1536; "high" -> 6144; "deep" -> 8192; else -> 3072 }
        val root = JsonObject()
        root.addProperty("model", model)
        root.addProperty("max_tokens", maxTokens)
        root.addProperty("system", sys)
        val msgs = JsonArray()
        for (h in req.history) {
            val role = if (h.role == "assistant") "assistant" else "user"
            msgs.add(JsonObject().apply { addProperty("role", role); addProperty("content", h.content) })
        }
        val content = JsonArray()
        for (img in req.images) {
            val block = JsonObject()
            block.addProperty("type", "image")
            val source = JsonObject()
            source.addProperty("type", "base64")
            source.addProperty("media_type", img.mime.ifEmpty { "image/png" })
            source.addProperty("data", img.data)
            block.add("source", source)
            content.add(block)
        }
        content.add(JsonObject().apply { addProperty("type", "text"); addProperty("text", userText(req)) })
        msgs.add(JsonObject().apply { addProperty("role", "user"); add("content", content) })
        root.add("messages", msgs)
        val lb = req.baseUrl.lowercase()
        val lm = model.lowercase()
        if (lb.contains("api.anthropic.com") && lm.startsWith("claude") && (lvl == "high" || lvl == "deep")) {
            val thinking = JsonObject()
            thinking.addProperty("type", "enabled")
            thinking.addProperty("budget_tokens", if (lvl == "deep") 4096 else 2048)
            root.add("thinking", thinking)
        }
        return root.toString()
    }

    private fun parseOpenAi(resp: Resp): AiResult {
        val parsed = try { JsonParser.parseString(resp.body) } catch (_: Exception) { null }
            ?: return AiResult.Err("Unexpected API response: ${snippet(resp.body, 400)}")
        if (!parsed.isJsonObject) return AiResult.Err("Unexpected API response: ${snippet(resp.body, 400)}")
        val root = parsed.asJsonObject
        apiError(resp)?.let { return AiResult.Err("API error: $it") }
        val choices = root.getAsJsonArray("choices")
            ?: return AiResult.Err("Unexpected API response: ${snippet(resp.body, 400)}")
        if (choices.size() == 0) return AiResult.Err("The model returned an empty response.")
        val first = choices[0].asJsonObject
        val msg = first.get("message")?.takeIf { it.isJsonObject }?.asJsonObject
        val contentEl = msg?.get("content")
        val text = when {
            contentEl != null && contentEl.isJsonPrimitive -> contentEl.asString
            contentEl != null && contentEl.isJsonArray -> {
                val sb = StringBuilder()
                for (part in contentEl.asJsonArray) {
                    if (part.isJsonObject) {
                        val t = part.asJsonObject.get("text")
                        if (t != null && t.isJsonPrimitive) sb.append(t.asString)
                    }
                }
                sb.toString()
            }
            else -> ""
        }
        if (text.isNotBlank()) return AiResult.Ok(text)
        val legacy = first.get("text")?.takeIf { it.isJsonPrimitive }?.asString
        if (!legacy.isNullOrBlank()) return AiResult.Ok(legacy)
        val reason = msg?.get("reasoning_content")?.takeIf { it.isJsonPrimitive }?.asString
        if (!reason.isNullOrBlank()) return AiResult.Ok(reason)
        return AiResult.Err("Unexpected API response: ${snippet(resp.body, 400)}")
    }

    private fun parseAnthropic(resp: Resp): AiResult {
        val parsed = try { JsonParser.parseString(resp.body) } catch (_: Exception) { null }
            ?: return AiResult.Err("Unexpected API response: ${snippet(resp.body, 400)}")
        if (!parsed.isJsonObject) return AiResult.Err("Unexpected API response: ${snippet(resp.body, 400)}")
        val root = parsed.asJsonObject
        apiError(resp)?.let { return AiResult.Err("API error: $it") }
        val content = root.getAsJsonArray("content")
            ?: return AiResult.Err("Unexpected API response: ${snippet(resp.body, 400)}")
        val sb = StringBuilder()
        for (part in content) {
            if (!part.isJsonObject) continue
            val o = part.asJsonObject
            val type = o.get("type")?.takeIf { it.isJsonPrimitive }?.asString
            if (type == "text") {
                val t = o.get("text")
                if (t != null && t.isJsonPrimitive) sb.append(t.asString)
            }
        }
        if (sb.toString().isBlank()) return AiResult.Err("The model returned no text content.")
        return AiResult.Ok(sb.toString())
    }

    fun chat(req: AiChatRequest): AiResult {
        val base = req.baseUrl.trim().ifEmpty { "https://api.openai.com/v1" }
        val model = req.model.trim().ifEmpty { "gpt-4o-mini" }
        val proto = effectiveProtocol(req.protocol, base, model)
        if (req.prompt.isBlank() && req.files.isEmpty() && req.images.isEmpty()) {
            return AiResult.Err("Write a prompt or attach a file or image first.")
        }
        val sys = systemPrompt(req.reasoning, req.activePath, req.activeContent)
        val url: String
        val body: String
        if (proto == "anthropic") {
            url = anthropicBase(base) + "/messages"
            body = anthropicBody(req, model, sys)
        } else {
            url = normalizeBase(base) + "/chat/completions"
            body = openAiBody(req, model, sys)
        }
        val resp = httpCall("POST", url, authHeaders(proto, req.apiKey), body, 240)
            ?: return AiResult.Err("No response from $url. Check the Base URL, network, and API key.")
        return if (proto == "anthropic") parseAnthropic(resp) else parseOpenAi(resp)
    }
}
