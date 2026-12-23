/* Vesper Runtime — native Win32 UI, 2D/3D canvas, LAN-backed HTTP server.
 * On non-Windows systems this file provides console fallbacks so apps still compile. */
#include "vesper_runtime.h"

#ifdef _WIN32
#include <windows.h>
#include <shellapi.h>
#include <winsock2.h>
#include <ws2tcpip.h>

static wchar_t* ui_widen(const char* s) {
    if (!s) s = "";
    int n = MultiByteToWideChar(CP_UTF8, 0, s, -1, NULL, 0);
    if (n <= 0) n = 1;
    wchar_t* w = (wchar_t*)calloc((size_t)n + 1, sizeof(wchar_t));
    MultiByteToWideChar(CP_UTF8, 0, s, -1, w, n);
    return w;
}
static int ui_ci_prefix(const char* s, const char* p) {
    while (*p) { if (tolower((unsigned char)*s) != tolower((unsigned char)*p)) return 0; s++; p++; }
    return 1;
}
static COLORREF vsp_color(const char* s, COLORREF def) {
    if (!s || !*s) return def;
    if (s[0] == '#') {
        if (strlen(s) == 4) {
            int r = isxdigit((unsigned char)s[1]) ? (isdigit((unsigned char)s[1]) ? s[1]-'0' : (tolower((unsigned char)s[1])-'a'+10)) : 0;
            int g = isxdigit((unsigned char)s[2]) ? (isdigit((unsigned char)s[2]) ? s[2]-'0' : (tolower((unsigned char)s[2])-'a'+10)) : 0;
            int b = isxdigit((unsigned char)s[3]) ? (isdigit((unsigned char)s[3]) ? s[3]-'0' : (tolower((unsigned char)s[3])-'a'+10)) : 0;
            return RGB(r * 17, g * 17, b * 17);
        }
        if (strlen(s) == 7) {
            unsigned long v = strtoul(s + 1, NULL, 16);
            return RGB((v >> 16) & 255, (v >> 8) & 255, v & 255);
        }
        return def;
    }
    if (ui_ci_prefix(s, "white")) return RGB(255,255,255);
    if (ui_ci_prefix(s, "black")) return RGB(0,0,0);
    if (ui_ci_prefix(s, "red")) return RGB(239,68,68);
    if (ui_ci_prefix(s, "green")) return RGB(16,185,129);
    if (ui_ci_prefix(s, "blue")) return RGB(59,130,246);
    if (ui_ci_prefix(s, "gray") || ui_ci_prefix(s, "grey")) return RGB(100,116,139);
    if (ui_ci_prefix(s, "yellow")) return RGB(250,204,21);
    if (ui_ci_prefix(s, "orange")) return RGB(249,115,22);
    if (ui_ci_prefix(s, "purple")) return RGB(139,92,246);
    return def;
}

typedef struct VspWidget {
    int kind; /* 1 frame, 2 label, 3 button, 4 input, 5 textbox */
    char* text;
    const char* placeholder;
    char* color;
    const char* textcolor;
    int64_t x, y, w, h;
    int64_t size;
    bool visible;
    bool readonly;
    void (*onclick)(void);
    struct VspWidget* next;
} VspWidget;

static HWND ui_hwnd = NULL;
static VspWidget* ui_head = NULL;
static VspWidget* ui_tail = NULL;
static VspWidget* ui_focus = NULL;
static int ui_w = 1000, ui_h = 700;
static int ui_fullscreen_key = 0;
static bool ui_fullscreen_on = false;
static LONG_PTR ui_style = 0, ui_exstyle = 0;
static RECT ui_rect;
static bool ui_class_registered = false;

typedef struct { int active; int kind; int64_t x, y, w, item_w, item_h, gap; int index; } VspLayout;
static VspLayout ui_layout = {0};

static VspWidget* ui_new_widget(int kind, const char* text, int64_t x, int64_t y, int64_t w, int64_t h, const char* color) {
    VspWidget* wd = (VspWidget*)calloc(1, sizeof(VspWidget));
    wd->kind = kind;
    wd->text = (char*)(text ? text : "");
    wd->color = (char*)(color ? color : "");
    wd->x = x; wd->y = y; wd->w = w; wd->h = h; wd->visible = true;
    if (ui_layout.active) {
        if (ui_layout.kind == 0) {
            wd->x = ui_layout.x; wd->y = ui_layout.y + ui_layout.index * (ui_layout.item_h + ui_layout.gap);
            wd->w = ui_layout.w; wd->h = ui_layout.item_h;
        } else {
            wd->x = ui_layout.x + ui_layout.index * (ui_layout.item_w + ui_layout.gap); wd->y = ui_layout.y;
            wd->w = ui_layout.item_w; wd->h = ui_layout.item_h;
        }
        ui_layout.index++;
    }
    if (!ui_head) ui_head = ui_tail = wd; else { ui_tail->next = wd; ui_tail = wd; }
    if (ui_hwnd) InvalidateRect(ui_hwnd, NULL, FALSE);
    return wd;
}
void vsp_set_ui(bool on) { (void)on; }
void vsp_set_game(bool on) { (void)on; }
void vsp_set_fullscreen_key(int64_t key, bool on) { ui_fullscreen_key = on ? (int)key : 0; }

static void ui_toggle_fullscreen(void) {
    if (!ui_hwnd) return;
    if (!ui_fullscreen_on) {
        ui_style = GetWindowLongPtrW(ui_hwnd, GWL_STYLE);
        ui_exstyle = GetWindowLongPtrW(ui_hwnd, GWL_EXSTYLE);
        GetWindowRect(ui_hwnd, &ui_rect);
        MONITORINFO mi; mi.cbSize = sizeof mi; GetMonitorInfoW(MonitorFromWindow(ui_hwnd, MONITOR_DEFAULTTONEAREST), &mi);
        SetWindowLongPtrW(ui_hwnd, GWL_STYLE, (ui_style & ~WS_OVERLAPPEDWINDOW) | WS_POPUP | WS_VISIBLE);
        SetWindowPos(ui_hwnd, HWND_TOP, mi.rcMonitor.left, mi.rcMonitor.top, mi.rcMonitor.right - mi.rcMonitor.left, mi.rcMonitor.bottom - mi.rcMonitor.top, SWP_NOOWNERZORDER | SWP_FRAMECHANGED);
        ui_fullscreen_on = true;
    } else {
        SetWindowLongPtrW(ui_hwnd, GWL_STYLE, ui_style);
        SetWindowLongPtrW(ui_hwnd, GWL_EXSTYLE, ui_exstyle);
        SetWindowPos(ui_hwnd, NULL, ui_rect.left, ui_rect.top, ui_rect.right - ui_rect.left, ui_rect.bottom - ui_rect.top, SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_FRAMECHANGED);
        ui_fullscreen_on = false;
    }
    InvalidateRect(ui_hwnd, NULL, TRUE);
}

static void ui_paint_widget(HDC dc, VspWidget* wd) {
    if (!wd->visible) return;
    int x = (int)wd->x, y = (int)wd->y, w = (int)wd->w, h = (int)wd->h;
    COLORREF col = vsp_color(wd->color, RGB(30, 41, 59));
    if (wd->kind == 1) {
        HBRUSH b = CreateSolidBrush(col); HPEN p = CreatePen(PS_SOLID, 1, col);
        HGDIOBJ ob = SelectObject(dc, b), op = SelectObject(dc, p);
        RoundRect(dc, x, y, x + w, y + h, 14, 14);
        SelectObject(dc, ob); SelectObject(dc, op); DeleteObject(b); DeleteObject(p);
        return;
    }
    int fs = wd->size > 0 ? (int)wd->size : 18;
    HFONT font = CreateFontW(-fs, 0, 0, 0, wd->kind == 3 ? FW_SEMIBOLD : FW_NORMAL, FALSE, FALSE, FALSE, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, DEFAULT_PITCH | FF_SWISS, L"Segoe UI");
    HGDIOBJ oldfont = SelectObject(dc, font);
    SetBkMode(dc, TRANSPARENT);
    if (wd->kind == 2) {
        SetTextColor(dc, col);
        RECT r = {x, y, w > 0 ? x + w : 4000, h > 0 ? y + h : 4000};
        UINT flags = DT_LEFT | DT_TOP | (wd->h > 0 ? DT_WORDBREAK : DT_SINGLELINE | DT_NOCLIP);
        wchar_t* wt = ui_widen(wd->text);
        DrawTextW(dc, wt, -1, &r, flags);
        free(wt);
    } else if (wd->kind == 3) {
        HBRUSH b = CreateSolidBrush(col); HPEN p = CreatePen(PS_SOLID, 1, col);
        HGDIOBJ ob = SelectObject(dc, b), op = SelectObject(dc, p);
        RoundRect(dc, x, y, x + w, y + h, 10, 10);
        SelectObject(dc, ob); SelectObject(dc, op); DeleteObject(b); DeleteObject(p);
        SetTextColor(dc, vsp_color(wd->textcolor, RGB(4, 18, 13)));
        RECT r = {x + 8, y, x + w - 8, y + h}; wchar_t* wt = ui_widen(wd->text);
        DrawTextW(dc, wt, -1, &r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        free(wt);
    } else {
        COLORREF bg = vsp_color(wd->color, RGB(15, 23, 42));
        HBRUSH b = CreateSolidBrush(bg); HPEN p = CreatePen(PS_SOLID, 1, RGB(51, 65, 85));
        HGDIOBJ ob = SelectObject(dc, b), op = SelectObject(dc, p);
        RoundRect(dc, x, y, x + w, y + h, 8, 8);
        SelectObject(dc, ob); SelectObject(dc, op); DeleteObject(b); DeleteObject(p);
        RECT r = {x + 10, y + 6, x + w - 10, y + h - 6};
        const char* shown = wd->text;
        COLORREF tc = RGB(248, 250, 252);
        if ((!shown || !*shown) && wd->placeholder) { shown = wd->placeholder; tc = RGB(100, 116, 139); }
        SetTextColor(dc, tc);
        wchar_t* wt = ui_widen(shown);
        UINT flags = (wd->kind == 5) ? DT_LEFT | DT_TOP | DT_WORDBREAK | DT_EDITCONTROL : DT_LEFT | DT_VCENTER | DT_SINGLELINE;
        DrawTextW(dc, wt, -1, &r, flags);
        free(wt);
        if (ui_focus == wd && ui_hwnd) {
            SetTextColor(dc, RGB(16, 185, 129));
            RECT cr = {x + 10, y + 6, x + w - 10, y + h - 6};
            wchar_t* wc = ui_widen("|");
            DrawTextW(dc, wc, -1, &cr, DT_RIGHT | DT_TOP | DT_SINGLELINE);
            free(wc);
        }
    }
    SelectObject(dc, oldfont);
    DeleteObject(font);
}

static LRESULT CALLBACK ui_wndproc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    switch (msg) {
        case WM_PAINT: {
            PAINTSTRUCT ps; HDC dc = BeginPaint(hwnd, &ps);
            RECT rc; GetClientRect(hwnd, &rc);
            HDC mem = CreateCompatibleDC(dc);
            HBITMAP bmp = CreateCompatibleBitmap(dc, rc.right, rc.bottom);
            HGDIOBJ old = SelectObject(mem, bmp);
            HBRUSH bg = CreateSolidBrush(RGB(11, 18, 32));
            FillRect(mem, &rc, bg); DeleteObject(bg);
            for (VspWidget* wd = ui_head; wd; wd = wd->next) ui_paint_widget(mem, wd);
            BitBlt(dc, 0, 0, rc.right, rc.bottom, mem, 0, 0, SRCCOPY);
            SelectObject(mem, old); DeleteObject(bmp); DeleteDC(mem);
            EndPaint(hwnd, &ps);
            return 0;
        }
        case WM_ERASEBKGND: return 1;
        case WM_LBUTTONDOWN: {
            int mx = (short)LOWORD(lp), my = (short)HIWORD(lp);
            VspWidget* hit = NULL;
            for (VspWidget* wd = ui_head; wd; wd = wd->next) {
                if (!wd->visible || wd->kind == 1 || wd->kind == 2) continue;
                if (mx >= wd->x && mx <= wd->x + wd->w && my >= wd->y && my <= wd->y + wd->h) hit = wd;
            }
            if (hit && hit->kind == 3) {
                ui_focus = NULL;
                void (*cb)(void) = hit->onclick;
                if (cb) cb();
                if (ui_hwnd) InvalidateRect(ui_hwnd, NULL, FALSE);
            } else if (hit && (hit->kind == 4 || (hit->kind == 5 && !hit->readonly))) {
                ui_focus = hit; SetFocus(hwnd); InvalidateRect(hwnd, NULL, FALSE);
            } else {
                ui_focus = NULL; InvalidateRect(hwnd, NULL, FALSE);
            }
            return 0;
        }
        case WM_CHAR: {
            if (!ui_focus) break;
            wchar_t ch = (wchar_t)wp;
            size_t len = strlen(ui_focus->text);
            if (ch == '\b') {
                if (len > 0) { len--; while (len > 0 && ((unsigned char)ui_focus->text[len] & 0xC0) == 0x80) len--; ui_focus->text[len] = 0; }
            } else if (ch == '\r') {
                if (ui_focus->kind == 5) { ui_focus->text = (char*)vsp_concat(ui_focus->text, "\n"); }
            } else if (ch >= 32) {
                if (len < 65536) {
                    char enc[8]; int n = 0;
                    if (ch < 0x80) enc[n++] = (char)ch;
                    else if (ch < 0x800) { enc[n++] = (char)(0xC0 | (ch >> 6)); enc[n++] = (char)(0x80 | (ch & 0x3F)); }
                    else { enc[n++] = (char)(0xE0 | (ch >> 12)); enc[n++] = (char)(0x80 | ((ch >> 6) & 0x3F)); enc[n++] = (char)(0x80 | (ch & 0x3F)); }
                    enc[n] = 0;
                    char* nt = (char*)malloc(len + n + 1);
                    memcpy(nt, ui_focus->text, len); memcpy(nt + len, enc, n + 1);
                    ui_focus->text = nt;
                }
            }
            InvalidateRect(hwnd, NULL, FALSE);
            return 0;
        }
        case WM_KEYDOWN: {
            int vk = (int)wp;
            if (ui_fullscreen_key != 0 && (ui_fullscreen_key == -1 || vk == ui_fullscreen_key)) { ui_toggle_fullscreen(); return 0; }
            if (vk == VK_TAB) {
                VspWidget* wd = ui_focus ? ui_focus->next : ui_head;
                if (!wd) wd = ui_head;
                int guard = 0;
                VspWidget* start = wd;
                while (wd && guard++ < 1000) {
                    if (wd->visible && (wd->kind == 4 || (wd->kind == 5 && !wd->readonly))) { ui_focus = wd; break; }
                    wd = wd->next ? wd->next : ui_head;
                    if (wd == start) break;
                }
                InvalidateRect(hwnd, NULL, FALSE);
            }
            return 0;
        }
        case WM_CLOSE: DestroyWindow(hwnd); return 0;
        case WM_DESTROY: ui_hwnd = NULL; PostQuitMessage(0); return 0;
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}

static void ui_ensure_window(void) {
    if (ui_hwnd) return;
    if (!ui_class_registered) {
        WNDCLASSEXW wc; memset(&wc, 0, sizeof wc); wc.cbSize = sizeof wc;
        wc.style = CS_HREDRAW | CS_VREDRAW; wc.lpfnWndProc = ui_wndproc; wc.hInstance = GetModuleHandleW(NULL);
        wc.hCursor = LoadCursor(NULL, IDC_ARROW); wc.lpszClassName = L"VesperNativeWindow";
        RegisterClassExW(&wc); ui_class_registered = true;
    }
    RECT r = {0, 0, ui_w, ui_h};
    AdjustWindowRect(&r, WS_OVERLAPPEDWINDOW, FALSE);
    ui_hwnd = CreateWindowExW(0, L"VesperNativeWindow", L"Vesper App", WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                              CW_USEDEFAULT, CW_USEDEFAULT, r.right - r.left, r.bottom - r.top, NULL, NULL, GetModuleHandleW(NULL), NULL);
}
VspWidget* vsp_ui_window(const char* title, int64_t w, int64_t h) {
    if (vsp_headless(0, NULL)) { printf("[UI] window \"%s\" %lldx%lld\n", title ? title : "", (long long)w, (long long)h); fflush(stdout); return NULL; }
    ui_w = w > 0 ? (int)w : 1000; ui_h = h > 0 ? (int)h : 700;
    if (ui_hwnd) {
        wchar_t* wt = ui_widen(title ? title : "Vesper App"); SetWindowTextW(ui_hwnd, wt); free(wt);
        return NULL;
    }
    ui_ensure_window();
    if (ui_hwnd && title) { wchar_t* wt = ui_widen(title); SetWindowTextW(ui_hwnd, wt); free(wt); }
    return NULL;
}
VspWidget* vsp_ui_frame(int64_t x, int64_t y, int64_t w, int64_t h, const char* color) {
    if (vsp_headless(0, NULL)) { printf("[UI] frame %lld,%lld %lldx%lld %s\n", (long long)x,(long long)y,(long long)w,(long long)h,color?color:""); return NULL; }
    ui_ensure_window(); return ui_new_widget(1, "", x, y, w, h, color);
}
VspWidget* vsp_ui_label(const char* text, int64_t x, int64_t y, int64_t size, const char* color, int64_t w, int64_t h) {
    if (vsp_headless(0, NULL)) { printf("[UI] %s\n", text ? text : ""); fflush(stdout); return NULL; }
    ui_ensure_window(); VspWidget* wd = ui_new_widget(2, text, x, y, w, h, color); wd->size = size; return wd;
}
VspWidget* vsp_ui_button(const char* text, int64_t x, int64_t y, int64_t w, int64_t h, void* cb, const char* color, const char* textcolor) {
    if (vsp_headless(0, NULL)) { printf("[UI] button \"%s\"\n", text ? text : ""); fflush(stdout); return NULL; }
    ui_ensure_window(); VspWidget* wd = ui_new_widget(3, text, x, y, w, h, color); wd->onclick = (void (*)(void))cb; wd->textcolor = textcolor ? textcolor : "#04130d"; wd->size = 17; return wd;
}
VspWidget* vsp_ui_input(const char* placeholder, int64_t x, int64_t y, int64_t w, int64_t h, const char* value) {
    if (vsp_headless(0, NULL)) { printf("[UI] input \"%s\"\n", placeholder ? placeholder : ""); fflush(stdout); return NULL; }
    ui_ensure_window(); VspWidget* wd = ui_new_widget(4, value ? value : "", x, y, w, h, "#0f172a"); wd->placeholder = placeholder ? placeholder : ""; wd->size = 17; return wd;
}
VspWidget* vsp_ui_textbox(const char* text, int64_t x, int64_t y, int64_t w, int64_t h, bool readonly) {
    if (vsp_headless(0, NULL)) { printf("[UI] textbox \"%.60s\"\n", text ? text : ""); fflush(stdout); return NULL; }
    ui_ensure_window(); VspWidget* wd = ui_new_widget(5, text ? text : "", x, y, w, h, "#0f172a"); wd->readonly = readonly; wd->size = 16; return wd;
}
void vsp_ui_begin_column(int64_t x, int64_t y, int64_t w, int64_t item_h, int64_t gap) {
    ui_layout.active = 1; ui_layout.kind = 0; ui_layout.x = x; ui_layout.y = y; ui_layout.w = w; ui_layout.item_h = item_h; ui_layout.gap = gap; ui_layout.index = 0;
}
void vsp_ui_begin_row(int64_t x, int64_t y, int64_t item_w, int64_t item_h, int64_t gap) {
    ui_layout.active = 1; ui_layout.kind = 1; ui_layout.x = x; ui_layout.y = y; ui_layout.item_w = item_w; ui_layout.item_h = item_h; ui_layout.gap = gap; ui_layout.index = 0;
}
void vsp_ui_end_layout(void) { ui_layout.active = 0; }
void vsp_ui_onclick(VspWidget* w, void* cb) { if (w) w->onclick = (void (*)(void))cb; }
const char* vsp_ui_inputvalue(VspWidget* w) { return w && w->text ? vsp_str_c(w->text) : vsp_str_c(""); }
void vsp_ui_settext(VspWidget* w, const char* text) {
    if (!w) return;
    w->text = (char*)(text ? text : "");
    if (ui_hwnd) InvalidateRect(ui_hwnd, NULL, FALSE);
}
void vsp_ui_setcolor(VspWidget* w, const char* color) {
    if (!w) return; w->color = (char*)(color ? color : "");
    if (ui_hwnd) InvalidateRect(ui_hwnd, NULL, FALSE);
}
void vsp_ui_show(VspWidget* w, bool show) { if (w) { w->visible = show; if (ui_hwnd) InvalidateRect(ui_hwnd, NULL, FALSE); } }
void vsp_ui_settitle(const char* title) { if (ui_hwnd && title) { wchar_t* wt = ui_widen(title); SetWindowTextW(ui_hwnd, wt); free(wt); } }
void vsp_ui_close(void) { if (ui_hwnd) PostMessageW(ui_hwnd, WM_CLOSE, 0, 0); }
bool vsp_ui_has_window(void) { return ui_hwnd != NULL; }
int vsp_ui_run(void) {
    if (vsp_headless(0, NULL) || !ui_hwnd) return 0;
    MSG msg;
    while (GetMessageW(&msg, NULL, 0, 0) > 0) { TranslateMessage(&msg); DispatchMessageW(&msg); }
    return 0;
}

/* ---------- 2D/3D game canvas ---------- */
static HWND gfx_hwnd = NULL;
static int gfx_w = 1280, gfx_h = 720;
static HDC gfx_mem = NULL;
static HBITMAP gfx_bmp = NULL;
static bool gfx_keys[256];
static bool gfx_quit_flag = false;
static double gfx_mx = 0, gfx_my = 0;
static bool gfx_mdown = false;
static wchar_t gfx_title[512] = L"Vesper Game";

static LRESULT CALLBACK gfx_wndproc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    switch (msg) {
        case WM_CLOSE: gfx_quit_flag = true; return 0;
        case WM_KEYDOWN: if (wp < 256) gfx_keys[wp] = true; return 0;
        case WM_KEYUP: if (wp < 256) gfx_keys[wp] = false; return 0;
        case WM_MOUSEMOVE: gfx_mx = (double)(short)LOWORD(lp); gfx_my = (double)(short)HIWORD(lp); return 0;
        case WM_LBUTTONDOWN: gfx_mdown = true; return 0;
        case WM_LBUTTONUP: gfx_mdown = false; return 0;
        case WM_ERASEBKGND: return 1;
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}
static void gfx_colors(HDC dc, COLORREF col, double width, HPEN* pen, HBRUSH* brush) {
    *pen = CreatePen(PS_SOLID, width < 1 ? 1 : (int)round(width), col);
    *brush = CreateSolidBrush(col);
    SelectObject(dc, *brush); SelectObject(dc, *pen);
}
static void gfx_cleanup(HDC dc, HPEN pen, HBRUSH brush) { DeleteObject(brush); DeleteObject(pen); (void)dc; }
void vsp_gfx_set_title(const char* title) { if (title) { wchar_t* w = ui_widen(title); wcsncpy(gfx_title, w, 511); gfx_title[511] = 0; free(w); if (gfx_hwnd) SetWindowTextW(gfx_hwnd, gfx_title); } }
int64_t vsp_gfx_width(void) { return gfx_w; }
int64_t vsp_gfx_height(void) { return gfx_h; }
void vsp_gfx_quit(void) { gfx_quit_flag = true; }
void vsp_gfx_clear(const char* color) {
    if (!gfx_mem) return;
    RECT rc = {0, 0, gfx_w, gfx_h}; HBRUSH b = CreateSolidBrush(vsp_color(color, RGB(10, 15, 28))); FillRect(gfx_mem, &rc, b); DeleteObject(b);
}
void vsp_gfx_rect(double x, double y, double w, double h, const char* color) {
    if (!gfx_mem) return;
    HPEN pen; HBRUSH br; gfx_colors(gfx_mem, vsp_color(color, RGB(255,255,255)), 1, &pen, &br);
    Rectangle(gfx_mem, (int)x, (int)y, (int)(x + w), (int)(y + h)); gfx_cleanup(gfx_mem, pen, br);
}
void vsp_gfx_circle(double x, double y, double r, const char* color) {
    if (!gfx_mem) return;
    HPEN pen; HBRUSH br; gfx_colors(gfx_mem, vsp_color(color, RGB(255,255,255)), 1, &pen, &br);
    Ellipse(gfx_mem, (int)(x - r), (int)(y - r), (int)(x + r), (int)(y + r)); gfx_cleanup(gfx_mem, pen, br);
}
void vsp_gfx_line(double x1, double y1, double x2, double y2, double width, const char* color) {
    if (!gfx_mem) return;
    HPEN pen = CreatePen(PS_SOLID, width < 1 ? 1 : (int)width, vsp_color(color, RGB(255,255,255)));
    HGDIOBJ old = SelectObject(gfx_mem, pen); MoveToEx(gfx_mem, (int)x1, (int)y1, NULL); LineTo(gfx_mem, (int)x2, (int)y2); SelectObject(gfx_mem, old); DeleteObject(pen);
}
void vsp_gfx_poly(double x1, double y1, double x2, double y2, double x3, double y3, const char* color) {
    if (!gfx_mem) return;
    HPEN pen; HBRUSH br; gfx_colors(gfx_mem, vsp_color(color, RGB(255,255,255)), 1, &pen, &br);
    POINT pts[3] = {{(LONG)x1, (LONG)y1}, {(LONG)x2, (LONG)y2}, {(LONG)x3, (LONG)y3}};
    Polygon(gfx_mem, pts, 3); gfx_cleanup(gfx_mem, pen, br);
}
void vsp_gfx_text(const char* text, double x, double y, double size, const char* color) {
    if (!gfx_mem || !text) return;
    HFONT f = CreateFontW(-(int)(size > 0 ? size : 16), 0, 0, 0, FW_SEMIBOLD, FALSE, FALSE, FALSE, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, DEFAULT_PITCH | FF_SWISS, L"Segoe UI");
    HGDIOBJ old = SelectObject(gfx_mem, f); SetBkMode(gfx_mem, TRANSPARENT); SetTextColor(gfx_mem, vsp_color(color, RGB(255,255,255)));
    wchar_t* wt = ui_widen(text); TextOutW(gfx_mem, (int)x, (int)y, wt, (int)wcslen(wt)); free(wt);
    SelectObject(gfx_mem, old); DeleteObject(f);
}
bool vsp_gfx_key(int64_t key) { if (key < 0 || key > 255) return false; return gfx_keys[key]; }
bool vsp_gfx_mouse_down(void) { return gfx_mdown; }
double vsp_gfx_mouse_x(void) { return gfx_mx; }
double vsp_gfx_mouse_y(void) { return gfx_my; }
void vsp_gfx_loop(void* update_ptr) {
    void (*update)(double) = (void (*)(double))update_ptr;
    gfx_quit_flag = false;
    if (vsp_headless(0, NULL)) {
        if (update) update(0.016);
        return;
    }
    WNDCLASSEXW wc; memset(&wc, 0, sizeof wc); wc.cbSize = sizeof wc; wc.style = CS_HREDRAW | CS_VREDRAW; wc.lpfnWndProc = gfx_wndproc; wc.hInstance = GetModuleHandleW(NULL); wc.hCursor = LoadCursor(NULL, IDC_ARROW); wc.lpszClassName = L"VesperGameCanvas";
    RegisterClassExW(&wc);
    RECT wr = {0, 0, gfx_w, gfx_h}; AdjustWindowRect(&wr, WS_OVERLAPPEDWINDOW, FALSE);
    gfx_hwnd = CreateWindowExW(0, L"VesperGameCanvas", gfx_title, WS_OVERLAPPEDWINDOW | WS_VISIBLE, CW_USEDEFAULT, CW_USEDEFAULT, wr.right - wr.left, wr.bottom - wr.top, NULL, NULL, GetModuleHandleW(NULL), NULL);
    HDC wdc = GetDC(gfx_hwnd);
    gfx_mem = CreateCompatibleDC(wdc);
    gfx_bmp = CreateCompatibleBitmap(wdc, gfx_w, gfx_h);
    SelectObject(gfx_mem, gfx_bmp);
    ReleaseDC(gfx_hwnd, wdc);
    int64_t last = vsp_clock_ms();
    while (!gfx_quit_flag) {
        MSG msg;
        while (PeekMessageW(&msg, NULL, 0, 0, PM_REMOVE)) { if (msg.message == WM_QUIT) gfx_quit_flag = true; TranslateMessage(&msg); DispatchMessageW(&msg); }
        int64_t now = vsp_clock_ms();
        double dt = (double)(now - last) / 1000.0; last = now;
        if (dt > 0.1) dt = 0.1; if (dt <= 0) dt = 0.0001;
        if (update) update(dt);
        wdc = GetDC(gfx_hwnd);
        BitBlt(wdc, 0, 0, gfx_w, gfx_h, gfx_mem, 0, 0, SRCCOPY);
        ReleaseDC(gfx_hwnd, wdc);
        Sleep(8);
    }
    if (gfx_mem) { DeleteDC(gfx_mem); gfx_mem = NULL; }
    if (gfx_bmp) { DeleteObject(gfx_bmp); gfx_bmp = NULL; }
    if (gfx_hwnd) { DestroyWindow(gfx_hwnd); gfx_hwnd = NULL; }
}

/* ---------- HTTP server for Vesper Engine ---------- */
void vsp_http_serve(int64_t port, const char* (*handler)(const char* request)) {
    static int wsa_ready = 0;
    if (!wsa_ready) { WSADATA d; WSAStartup(MAKEWORD(2, 2), &d); wsa_ready = 1; }
    if (port < 1 || port > 65535) port = 8080;
    SOCKET srv = socket(AF_INET, SOCK_STREAM, 0);
    if (srv == INVALID_SOCKET) { fprintf(stderr, "[vesper] cannot create server socket\n"); return; }
    int yes = 1; setsockopt(srv, SOL_SOCKET, SO_REUSEADDR, (const char*)&yes, sizeof yes);
    struct sockaddr_in addr; memset(&addr, 0, sizeof addr); addr.sin_family = AF_INET; addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK); addr.sin_port = htons((uint16_t)port);
    if (bind(srv, (struct sockaddr*)&addr, sizeof addr) != 0 || listen(srv, 32) != 0) {
        fprintf(stderr, "[vesper] cannot bind 127.0.0.1:%lld (port in use?)\n", (long long)port);
        closesocket(srv); return;
    }
    printf("[vesper-engine] Studio server listening on http://127.0.0.1:%lld\n", (long long)port); fflush(stdout);
    for (;;) {
        SOCKET c = accept(srv, NULL, NULL);
        if (c == INVALID_SOCKET) continue;
        DWORD tv = 15000; setsockopt(c, SOL_SOCKET, SO_RCVTIMEO, (const char*)&tv, sizeof tv);
        size_t cap = 65536, len = 0;
        char* req = (char*)malloc(cap);
        size_t header_end = 0;
        while (len + 1 < cap) {
            int r = recv(c, req + len, (int)(cap - len - 1), 0);
            if (r <= 0) break;
            len += (size_t)r; req[len] = 0;
            char* h = strstr(req, "\r\n\r\n");
            if (h) { header_end = (size_t)(h - req) + 4; break; }
        }
        if (!header_end) { free(req); closesocket(c); continue; }
        size_t content_length = 0;
        char* cl = strstr(req, "Content-Length:");
        if (!cl) cl = strstr(req, "content-length:");
        if (cl) content_length = (size_t)strtoull(cl + 15, NULL, 10);
        if (content_length > 32 * 1024 * 1024) content_length = 0;
        if (header_end + content_length + 1 > cap) { cap = header_end + content_length + 4096; req = (char*)realloc(req, cap); }
        while (len < header_end + content_length) {
            int r = recv(c, req + len, (int)(header_end + content_length - len), 0);
            if (r <= 0) break;
            len += (size_t)r; req[len] = 0;
        }
        req[len] = 0;
        const char* resp = handler ? handler(req) : NULL;
        const char* body = resp ? resp : "500 text/plain\nEngine handler returned no response";
        const char* nl = strchr(body, '\n');
        char status[64] = "200", ctype[160] = "text/plain";
        if (nl) {
            size_t fl = (size_t)(nl - body);
            char first[256]; if (fl > 255) fl = 255; memcpy(first, body, fl); first[fl] = 0;
            char* sp = strchr(first, ' ');
            if (sp) { *sp = 0; snprintf(status, sizeof status, "%s", first[0] ? first : "200"); snprintf(ctype, sizeof ctype, "%s", sp + 1); }
            body = nl + 1;
        }
        size_t blen = strlen(body);
        const char* reason = strncmp(status, "404", 3) == 0 ? "Not Found" : strncmp(status, "400", 3) == 0 ? "Bad Request" : strncmp(status, "500", 3) == 0 ? "Internal Server Error" : strncmp(status, "204", 3) == 0 ? "No Content" : "OK";
        char head[1024];
        int hl = snprintf(head, sizeof head, "HTTP/1.1 %s %s\r\nContent-Type: %s\r\nContent-Length: %zu\r\nConnection: close\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: Content-Type, Authorization\r\nAccess-Control-Allow-Methods: GET, POST, PUT, DELETE, OPTIONS\r\nCache-Control: no-store\r\n\r\n", status, reason, ctype, blen);
        send(c, head, hl, 0);
        size_t sent = 0;
        while (sent < blen) { int r = send(c, body + sent, (int)(blen - sent), 0); if (r <= 0) break; sent += (size_t)r; }
        free(req);
        closesocket(c);
    }
}

#else /* POSIX fallback UI/game/server */

typedef struct VspWidget { char* text; int kind; } VspWidget;
static int ui_has = 0;
void vsp_set_ui(bool on) { (void)on; }
void vsp_set_game(bool on) { (void)on; }
void vsp_set_fullscreen_key(int64_t key, bool on) { (void)key; (void)on; }
static VspWidget* posix_widget(const char* text, int kind) { VspWidget* w = (VspWidget*)calloc(1, sizeof(VspWidget)); w->text = (char*)(text ? text : ""); w->kind = kind; return w; }
VspWidget* vsp_ui_window(const char* title, int64_t w, int64_t h) { ui_has = 1; printf("[UI] window \"%s\" %lldx%lld\n", title ? title : "", (long long)w, (long long)h); fflush(stdout); return NULL; }
VspWidget* vsp_ui_frame(int64_t x, int64_t y, int64_t w, int64_t h, const char* color) { (void)x;(void)y;(void)w;(void)h;(void)color; return posix_widget("", 1); }
VspWidget* vsp_ui_label(const char* text, int64_t x, int64_t y, int64_t size, const char* color, int64_t w, int64_t h) { (void)x;(void)y;(void)size;(void)color;(void)w;(void)h; printf("[UI] %s\n", text ? text : ""); fflush(stdout); return posix_widget(text, 2); }
VspWidget* vsp_ui_button(const char* text, int64_t x, int64_t y, int64_t w, int64_t h, void* cb, const char* color, const char* textcolor) { (void)x;(void)y;(void)w;(void)h;(void)cb;(void)color;(void)textcolor; printf("[UI] button \"%s\"\n", text ? text : ""); return posix_widget(text, 3); }
VspWidget* vsp_ui_input(const char* placeholder, int64_t x, int64_t y, int64_t w, int64_t h, const char* value) { (void)x;(void)y;(void)w;(void)h;(void)value; printf("[UI] input \"%s\"\n", placeholder ? placeholder : ""); return posix_widget("", 4); }
VspWidget* vsp_ui_textbox(const char* text, int64_t x, int64_t y, int64_t w, int64_t h, bool readonly) { (void)x;(void)y;(void)w;(void)h;(void)readonly; return posix_widget(text, 5); }
void vsp_ui_begin_column(int64_t x, int64_t y, int64_t w, int64_t item_h, int64_t gap) { (void)x;(void)y;(void)w;(void)item_h;(void)gap; }
void vsp_ui_begin_row(int64_t x, int64_t y, int64_t item_w, int64_t item_h, int64_t gap) { (void)x;(void)y;(void)item_w;(void)item_h;(void)gap; }
void vsp_ui_end_layout(void) {}
void vsp_ui_onclick(VspWidget* w, void* cb) { (void)w;(void)cb; }
const char* vsp_ui_inputvalue(VspWidget* w) { return (w && w->text) ? w->text : ""; }
void vsp_ui_settext(VspWidget* w, const char* text) { if (w) w->text = (char*)(text ? text : ""); }
void vsp_ui_setcolor(VspWidget* w, const char* color) { (void)w;(void)color; }
void vsp_ui_show(VspWidget* w, bool show) { (void)w;(void)show; }
void vsp_ui_settitle(const char* title) { (void)title; }
void vsp_ui_close(void) {}
bool vsp_ui_has_window(void) { return ui_has; }
int vsp_ui_run(void) { ui_has = 0; return 0; }
void vsp_gfx_loop(void* update_fn) { void (*update)(double) = (void (*)(double))update_fn; if (update) update(0.016); }
void vsp_gfx_clear(const char* c) { (void)c; }
void vsp_gfx_rect(double x, double y, double w, double h, const char* c) { (void)x;(void)y;(void)w;(void)h;(void)c; }
void vsp_gfx_circle(double x, double y, double r, const char* c) { (void)x;(void)y;(void)r;(void)c; }
void vsp_gfx_line(double a, double b, double c, double d, double w, const char* col) { (void)a;(void)b;(void)c;(void)d;(void)w;(void)col; }
void vsp_gfx_poly(double a, double b, double c, double d, double e, double f, const char* col) { (void)a;(void)b;(void)c;(void)d;(void)e;(void)f;(void)col; }
void vsp_gfx_text(const char* t, double x, double y, double s, const char* c) { (void)t;(void)x;(void)y;(void)s;(void)c; }
bool vsp_gfx_key(int64_t k) { (void)k; return false; }
bool vsp_gfx_mouse_down(void) { return false; }
double vsp_gfx_mouse_x(void) { return 0; }
double vsp_gfx_mouse_y(void) { return 0; }
int64_t vsp_gfx_width(void) { return 1280; }
int64_t vsp_gfx_height(void) { return 720; }
void vsp_gfx_set_title(const char* t) { (void)t; }
void vsp_gfx_quit(void) {}
void vsp_http_serve(int64_t port, const char* (*handler)(const char* request)) {
    if (port < 1 || port > 65535) port = 8080;
    int srv = socket(AF_INET, SOCK_STREAM, 0);
    if (srv < 0) { fprintf(stderr, "[vesper-engine] cannot create server socket\n"); return; }
    int yes = 1; setsockopt(srv, SOL_SOCKET, SO_REUSEADDR, &yes, sizeof yes);
    struct sockaddr_in addr; memset(&addr, 0, sizeof addr); addr.sin_family = AF_INET; addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK); addr.sin_port = htons((uint16_t)port);
    if (bind(srv, (struct sockaddr*)&addr, sizeof addr) != 0 || listen(srv, 32) != 0) {
        fprintf(stderr, "[vesper-engine] cannot bind 127.0.0.1:%lld (port in use?)\n", (long long)port);
        close(srv); return;
    }
    printf("[vesper-engine] Studio server listening on http://127.0.0.1:%lld\n", (long long)port); fflush(stdout);
    for (;;) {
        int c = accept(srv, NULL, NULL);
        if (c < 0) continue;
        struct timeval tv = {15, 0}; setsockopt(c, SOL_SOCKET, SO_RCVTIMEO, &tv, sizeof tv);
        size_t cap = 65536, len = 0;
        char* req = (char*)malloc(cap);
        size_t header_end = 0;
        while (len + 1 < cap) {
            ssize_t r = recv(c, req + len, cap - len - 1, 0);
            if (r <= 0) break;
            len += (size_t)r; req[len] = 0;
            char* h = strstr(req, "\r\n\r\n");
            if (h) { header_end = (size_t)(h - req) + 4; break; }
        }
        if (!header_end) { free(req); close(c); continue; }
        size_t content_length = 0;
        char* cl = strstr(req, "Content-Length:"); if (!cl) cl = strstr(req, "content-length:");
        if (cl) content_length = (size_t)strtoull(cl + 15, NULL, 10);
        if (content_length > 32 * 1024 * 1024) content_length = 0;
        if (header_end + content_length + 1 > cap) { cap = header_end + content_length + 4096; req = (char*)realloc(req, cap); }
        while (len < header_end + content_length) {
            ssize_t r = recv(c, req + len, header_end + content_length - len, 0);
            if (r <= 0) break;
            len += (size_t)r; req[len] = 0;
        }
        req[len] = 0;
        const char* resp = handler ? handler(req) : NULL;
        const char* body = resp ? resp : "500 text/plain\nEngine handler returned no response";
        const char* nl = strchr(body, '\n');
        char status[64] = "200", ctype[160] = "text/plain";
        if (nl) {
            size_t fl = (size_t)(nl - body); char first[256]; if (fl > 255) fl = 255; memcpy(first, body, fl); first[fl] = 0;
            char* sp = strchr(first, ' ');
            if (sp) { *sp = 0; snprintf(status, sizeof status, "%s", first[0] ? first : "200"); snprintf(ctype, sizeof ctype, "%s", sp + 1); }
            body = nl + 1;
        }
        size_t blen = strlen(body);
        const char* reason = strncmp(status, "404", 3) == 0 ? "Not Found" : strncmp(status, "400", 3) == 0 ? "Bad Request" : strncmp(status, "500", 3) == 0 ? "Internal Server Error" : strncmp(status, "204", 3) == 0 ? "No Content" : "OK";
        char head[1024];
        int hl = snprintf(head, sizeof head, "HTTP/1.1 %s %s\r\nContent-Type: %s\r\nContent-Length: %zu\r\nConnection: close\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: Content-Type, Authorization\r\nAccess-Control-Allow-Methods: GET, POST, PUT, DELETE, OPTIONS\r\nCache-Control: no-store\r\n\r\n", status, reason, ctype, blen);
        send(c, head, (size_t)hl, 0);
        size_t sent = 0;
        while (sent < blen) { ssize_t r = send(c, body + sent, blen - sent, 0); if (r <= 0) break; sent += (size_t)r; }
        free(req); close(c);
    }
}
#endif
