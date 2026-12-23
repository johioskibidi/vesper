package vesper.engine

import org.fife.ui.rsyntaxtextarea.AbstractTokenMakerFactory
import org.fife.ui.rsyntaxtextarea.RSyntaxTextArea
import org.fife.ui.rsyntaxtextarea.Style
import org.fife.ui.rsyntaxtextarea.SyntaxScheme
import org.fife.ui.rsyntaxtextarea.Token
import org.fife.ui.rsyntaxtextarea.TokenMakerBase
import org.fife.ui.rsyntaxtextarea.TokenMakerFactory
import org.fife.ui.rsyntaxtextarea.TokenTypes
import org.fife.ui.rtextarea.RTextScrollPane
import java.awt.Color
import java.awt.event.ActionEvent
import java.awt.event.KeyEvent
import javax.swing.AbstractAction
import javax.swing.KeyStroke
import javax.swing.text.Segment

/** Lightweight Vesper syntax highlighter for RSyntaxTextArea. */
class VesperTokenMaker : TokenMakerBase() {
    private val keywords = setOf(
        "fn", "let", "var", "const", "struct", "class", "interface", "extends", "implements", "enum", "type",
        "pub", "import", "as", "if", "else", "while", "for", "in", "return", "break", "continue", "match",
        "switch", "case", "default", "async", "await", "spawn", "unsafe", "sizeof", "this", "super", "new", "loop"
    )
    private val literals = setOf("true", "false", "null")
    private val types = setOf("int", "float", "double", "string", "bool", "void", "char", "byte", "long", "any", "List")

    override fun getTokenList(text: Segment, initialTokenType: Int, startOffset: Int): Token {
        val seg = stripTrailingNewlines(text)
        resetTokenList()
        val arr = seg.array
        val from = seg.offset
        val to = seg.offset + seg.count
        var i = from

        fun emit(start: Int, end: Int, type: Int) {
            if (end < start) return
            addToken(arr, start, end, type, startOffset + (start - from))
        }

        // continue a multi-line comment from the previous line
        if (initialTokenType == TokenTypes.COMMENT_MULTILINE) {
            var end = -1
            var k = from
            while (k + 1 < to) {
                if (arr[k] == '*' && arr[k + 1] == '/') { end = k + 1; break }
                k++
            }
            if (end < 0) {
                emit(from, to - 1, TokenTypes.COMMENT_MULTILINE)
                i = to
            } else {
                emit(from, end, TokenTypes.COMMENT_MULTILINE)
                i = end + 1
            }
        }

        while (i < to) {
            val c = arr[i]
            when {
                c == '/' && i + 1 < to && arr[i + 1] == '/' -> {
                    emit(i, to - 1, TokenTypes.COMMENT_EOL)
                    i = to
                }
                c == '/' && i + 1 < to && arr[i + 1] == '*' -> {
                    var end = -1
                    var k = i + 2
                    while (k + 1 < to) {
                        if (arr[k] == '*' && arr[k + 1] == '/') { end = k + 1; break }
                        k++
                    }
                    if (end < 0) {
                        emit(i, to - 1, TokenTypes.COMMENT_MULTILINE)
                        i = to
                    } else {
                        emit(i, end, TokenTypes.COMMENT_MULTILINE)
                        i = end + 1
                    }
                }
                c == '"' -> {
                    var k = i + 1
                    while (k < to) {
                        if (arr[k] == '\\' && k + 1 < to) { k += 2; continue }
                        if (arr[k] == '"') { k++; break }
                        k++
                    }
                    emit(i, k - 1, TokenTypes.LITERAL_STRING_DOUBLE_QUOTE)
                    i = k
                }
                c == '\'' -> {
                    var k = i + 1
                    while (k < to) {
                        if (arr[k] == '\\' && k + 1 < to) { k += 2; continue }
                        if (arr[k] == '\'') { k++; break }
                        k++
                    }
                    emit(i, k - 1, TokenTypes.LITERAL_CHAR)
                    i = k
                }
                c.isWhitespace() -> {
                    var k = i
                    while (k < to && arr[k].isWhitespace()) k++
                    emit(i, k - 1, TokenTypes.WHITESPACE)
                    i = k
                }
                c.isDigit() -> {
                    var k = i
                    var type = TokenTypes.LITERAL_NUMBER_DECIMAL_INT
                    if (c == '0' && i + 1 < to && (arr[i + 1] == 'x' || arr[i + 1] == 'X')) {
                        type = TokenTypes.LITERAL_NUMBER_HEXADECIMAL
                        k = i + 2
                        while (k < to && (arr[k].isDigit() || arr[k].lowercaseChar() in 'a'..'f' || arr[k] == '_')) k++
                    } else {
                        while (k < to && (arr[k].isDigit() || arr[k] == '_')) k++
                        if (k < to && arr[k] == '.' && k + 1 < to && arr[k + 1].isDigit()) {
                            type = TokenTypes.LITERAL_NUMBER_FLOAT
                            k++
                            while (k < to && (arr[k].isDigit() || arr[k] == '_')) k++
                        }
                    }
                    emit(i, k - 1, type)
                    i = k
                }
                c.isLetter() || c == '_' -> {
                    var k = i
                    while (k < to && (arr[k].isLetterOrDigit() || arr[k] == '_')) k++
                    val word = String(arr, i, k - i)
                    val type = when {
                        literals.contains(word) -> TokenTypes.LITERAL_BOOLEAN
                        keywords.contains(word) -> TokenTypes.RESERVED_WORD
                        types.contains(word) -> TokenTypes.DATA_TYPE
                        k < to && arr[k] == '(' -> TokenTypes.FUNCTION
                        else -> TokenTypes.IDENTIFIER
                    }
                    emit(i, k - 1, type)
                    i = k
                }
                c in "(){}[]" -> {
                    emit(i, i, TokenTypes.SEPARATOR)
                    i++
                }
                c in "+-*/%=<>!&|^~?:.,;@" -> {
                    emit(i, i, TokenTypes.OPERATOR)
                    i++
                }
                else -> {
                    emit(i, i, TokenTypes.IDENTIFIER)
                    i++
                }
            }
        }
        addNullToken()
        return firstToken
    }
}

object CodeEditorFactory {
    private var registered = false

    fun create(): Pair<RSyntaxTextArea, RTextScrollPane> {
        if (!registered) {
            registered = true
            try {
                val factory = TokenMakerFactory.getDefaultInstance() as AbstractTokenMakerFactory
                factory.putMapping("text/vesper", VesperTokenMaker::class.java.name)
            } catch (_: Exception) { }
        }
        val area = RSyntaxTextArea()
        area.syntaxEditingStyle = "text/vesper"
        area.font = monoFont(12)
        area.background = Color(0x0c1526)
        area.foreground = Palette.text
        area.caretColor = Color(0x93c5fd)
        area.selectionColor = Color(0x264f78)
        area.tabSize = 2
        area.currentLineHighlightColor = Color(0x121f36)
        area.fadeCurrentLineHighlight = false
        area.setAntiAliasingEnabled(true)
        area.isCodeFoldingEnabled = false
        area.isBracketMatchingEnabled = true
        area.setMarkOccurrences(false)
        area.isAutoIndentEnabled = true
        area.setPaintTabLines(false)
        area.tabsEmulated = true

        val scheme = SyntaxScheme(monoFont(12))
        for (i in 0 until scheme.styleCount) {
            scheme.setStyle(i, Style(Palette.text, null, monoFont(12)))
        }
        fun style(type: Int, color: Int, bold: Boolean = false) {
            scheme.setStyle(type, Style(Color(color), null, monoFont(12, bold)))
        }
        style(TokenTypes.COMMENT_EOL, 0x6b7f9e)
        style(TokenTypes.COMMENT_MULTILINE, 0x6b7f9e)
        style(TokenTypes.LITERAL_STRING_DOUBLE_QUOTE, 0xa5d6a7)
        style(TokenTypes.LITERAL_CHAR, 0xa5d6a7)
        style(TokenTypes.RESERVED_WORD, 0xc792ea, true)
        style(TokenTypes.RESERVED_WORD_2, 0x82aaff)
        style(TokenTypes.DATA_TYPE, 0x7dd3fc)
        style(TokenTypes.FUNCTION, 0x82aaff)
        style(TokenTypes.LITERAL_BOOLEAN, 0xf78c6c)
        style(TokenTypes.LITERAL_NUMBER_DECIMAL_INT, 0xf78c6c)
        style(TokenTypes.LITERAL_NUMBER_FLOAT, 0xf78c6c)
        style(TokenTypes.LITERAL_NUMBER_HEXADECIMAL, 0xf78c6c)
        style(TokenTypes.OPERATOR, 0x89ddff)
        style(TokenTypes.SEPARATOR, 0x89ddff)
        style(TokenTypes.IDENTIFIER, 0xd6deeb)
        area.syntaxScheme = scheme

        val scroll = RTextScrollPane(area, true)
        scroll.border = null
        scroll.viewport.background = Color(0x0c1526)
        try {
            val gutter = scroll.gutter
            gutter.background = Color(0x0a1222)
            gutter.lineNumberColor = Color(0x51658a)
            gutter.lineNumberFont = monoFont(11)
            gutter.borderColor = Color(0x14203a)
            gutter.foreground = Color(0x0a1222)
        } catch (_: Exception) { }

        // Tab inserts two spaces (Vesper style)
        area.inputMap.put(KeyStroke.getKeyStroke(KeyEvent.VK_TAB, 0), "vesper-indent")
        area.actionMap.put("vesper-indent", object : AbstractAction() {
            override fun actionPerformed(e: ActionEvent?) {
                area.replaceSelection("  ")
            }
        })
        return Pair(area, scroll)
    }
}
