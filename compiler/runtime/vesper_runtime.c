/* Vesper Runtime implementation. Native, dependency-free (OS libraries only). */
#include "vesper_runtime.h"
#ifdef _WIN32
#include <wincrypt.h>
#endif

#ifdef _WIN32
#include <direct.h>
#define VSP_SEP '\\'
#else
#include <sys/stat.h>
#include <sys/wait.h>
#include <dirent.h>
#define VSP_SEP '/'
#endif

/* ============================================================
 * Memory & strings
 * ============================================================ */
void* vsp_alloc(int64_t bytes) {
    if (bytes < 1) bytes = 1;
    void* p = calloc(1, (size_t)bytes);
    if (!p) { fprintf(stderr, "[vesper] out of memory\n"); exit(1); }
    return p;
}
void vsp_free(void* p) { free(p); }

static char* vsp_dup(const char* s) {
    if (!s) s = "";
    size_t n = strlen(s) + 1;
    char* p = (char*)malloc(n);
    if (!p) { fprintf(stderr, "[vesper] out of memory\n"); exit(1); }
    memcpy(p, s, n);
    return p;
}
static char* vsp_dupn(const char* s, size_t n) {
    char* p = (char*)malloc(n + 1);
    if (!p) { fprintf(stderr, "[vesper] out of memory\n"); exit(1); }
    if (n) memcpy(p, s, n);
    p[n] = 0;
    return p;
}
const char* vsp_str_c(const char* s) { return s ? s : ""; }
const char* vsp_str_i(int64_t v) { char b[48]; snprintf(b, sizeof b, "%lld", (long long)v); return vsp_dup(b); }
const char* vsp_str_f(double v) {
    char b[64];
    if (isnan(v)) return vsp_dup("nan");
    if (isinf(v)) return vsp_dup(v < 0 ? "-inf" : "inf");
    snprintf(b, sizeof b, "%.15g", v);
    return vsp_dup(b);
}
const char* vsp_str_b(bool v) { return vsp_dup(v ? "true" : "false"); }
const char* vsp_concat(const char* a, const char* b) {
    if (!a) a = ""; if (!b) b = "";
    size_t na = strlen(a), nb = strlen(b);
    char* r = (char*)malloc(na + nb + 1);
    if (!r) { fprintf(stderr, "[vesper] out of memory\n"); exit(1); }
    memcpy(r, a, na); memcpy(r + na, b, nb); r[na + nb] = 0;
    return r;
}
const char* vsp_concat3(const char* a, const char* b, const char* c) { return vsp_concat(vsp_concat(a, b), c); }
int64_t vsp_strlen(const char* s) { return s ? (int64_t)strlen(s) : 0; }
bool vsp_streq(const char* a, const char* b) {
    if (!a) a = ""; if (!b) b = "";
    return strcmp(a, b) == 0;
}
bool vsp_strneq(const char* a, const char* b) { return !vsp_streq(a, b); }
int vsp_strcmp(const char* a, const char* b) { if (!a) a = ""; if (!b) b = ""; return strcmp(a, b); }
const char* vsp_upper(const char* s) { char* r = vsp_dup(s ? s : ""); for (char* p = r; *p; p++) *p = (char)toupper((unsigned char)*p); return r; }
const char* vsp_lower(const char* s) { char* r = vsp_dup(s ? s : ""); for (char* p = r; *p; p++) *p = (char)tolower((unsigned char)*p); return r; }
const char* vsp_trim(const char* s) {
    if (!s) return vsp_dup("");
    while (*s && isspace((unsigned char)*s)) s++;
    size_t n = strlen(s);
    while (n > 0 && isspace((unsigned char)s[n - 1])) n--;
    return vsp_dupn(s, n);
}
const char* vsp_substr(const char* s, int64_t start, int64_t len) {
    if (!s) return vsp_dup("");
    int64_t n = (int64_t)strlen(s);
    if (len < 0) len = n - start;
    if (start < 0) start = 0;
    if (start > n) start = n;
    if (len < 0) len = 0;
    if (start + len > n) len = n - start;
    return vsp_dupn(s + start, (size_t)len);
}
bool vsp_contains(const char* s, const char* needle) { return s && needle && strstr(s, needle) != NULL; }
bool vsp_startswith(const char* s, const char* p) { return s && p && strncmp(s, p, strlen(p)) == 0; }
bool vsp_endswith(const char* s, const char* suf) {
    if (!s || !suf) return false;
    size_t ns = strlen(s), nf = strlen(suf);
    return nf <= ns && strcmp(s + ns - nf, suf) == 0;
}
int64_t vsp_indexof(const char* s, const char* needle) {
    if (!s || !needle) return -1;
    if (!*needle) return 0;
    const char* p = strstr(s, needle);
    return p ? (int64_t)(p - s) : -1;
}
const char* vsp_urldecode(const char* s) {
    if (!s) return vsp_dup("");
    size_t n = strlen(s);
    char* out = (char*)malloc(n + 1);
    size_t j = 0;
    for (size_t i = 0; i < n; i++) {
        if (s[i] == '%' && i + 2 < n && isxdigit((unsigned char)s[i + 1]) && isxdigit((unsigned char)s[i + 2])) {
            char h[3] = { s[i + 1], s[i + 2], 0 };
            out[j++] = (char)strtol(h, NULL, 16);
            i += 2;
        } else if (s[i] == '+') {
            out[j++] = ' ';
        } else {
            out[j++] = s[i];
        }
    }
    out[j] = 0;
    const char* r = vsp_dup(out);
    free(out);
    return r;
}
const char* vsp_listdir(const char* path) {
    char pattern[2048];
    const char* base = (path && *path) ? path : ".";
    snprintf(pattern, sizeof pattern, "%s/*", base);
    size_t cap = 1024, len = 0;
    char* out = (char*)malloc(cap);
    out[0] = 0;
    int first = 1;
#ifdef _WIN32
    WIN32_FIND_DATAA fd;
    HANDLE h = FindFirstFileA(pattern, &fd);
    if (h == INVALID_HANDLE_VALUE) return out;
    do {
        if (strcmp(fd.cFileName, ".") == 0 || strcmp(fd.cFileName, "..") == 0) continue;
        size_t nl = strlen(fd.cFileName);
        while (len + nl + 3 > cap) { cap *= 2; out = (char*)realloc(out, cap); }
        if (!first) out[len++] = 10;
        memcpy(out + len, fd.cFileName, nl); len += nl; out[len] = 0; first = 0;
    } while (FindNextFileA(h, &fd));
    FindClose(h);
#else
    DIR* d = opendir(base);
    if (!d) return out;
    struct dirent* e;
    while ((e = readdir(d))) {
        if (strcmp(e->d_name, ".") == 0 || strcmp(e->d_name, "..") == 0) continue;
        size_t nl = strlen(e->d_name);
        while (len + nl + 3 > cap) { cap *= 2; out = (char*)realloc(out, cap); }
        if (!first) out[len++] = 10;
        memcpy(out + len, e->d_name, nl); len += nl; out[len] = 0; first = 0;
    }
    closedir(d);
#endif
    const char* r = vsp_dup(out);
    free(out);
    return r;
}
const char* vsp_replace(const char* s, const char* from, const char* to) {
    if (!s) s = ""; if (!from) from = ""; if (!to) to = "";
    if (!*from) return vsp_dup(s);
    size_t nf = strlen(from), nt = strlen(to);
    size_t count = 0;
    const char* p = s;
    while ((p = strstr(p, from))) { count++; p += nf; }
    size_t ns = strlen(s);
    char* r = (char*)malloc(ns + count * (nt > nf ? nt - nf : 0) + 1);
    char* w = r;
    p = s;
    const char* hit;
    while ((hit = strstr(p, from))) {
        size_t pre = (size_t)(hit - p);
        memcpy(w, p, pre); w += pre;
        memcpy(w, to, nt); w += nt;
        p = hit + nf;
    }
    strcpy(w, p);
    return r;
}
const char* vsp_urlencode(const char* s) {
    if (!s) return vsp_dup("");
    const char* hex = "0123456789ABCDEF";
    size_t n = strlen(s);
    char* r = (char*)malloc(n * 3 + 1);
    char* w = r;
    for (const unsigned char* p = (const unsigned char*)s; *p; p++) {
        if (isalnum(*p) || *p == '-' || *p == '_' || *p == '.' || *p == '~') *w++ = (char)*p;
        else { *w++ = '%'; *w++ = hex[*p >> 4]; *w++ = hex[*p & 15]; }
    }
    *w = 0;
    return r;
}
static int vsp_ci_prefix(const char* s, const char* p) {
    while (*p) { if (tolower((unsigned char)*s) != tolower((unsigned char)*p)) return 0; s++; p++; }
    return 1;
}
const char* vsp_striptags(const char* html) {
    if (!html) return vsp_dup("");
    size_t n = strlen(html);
    char* out = (char*)malloc(n + 1);
    size_t w = 0;
    int in_tag = 0, in_script = 0;
    for (size_t i = 0; i < n; i++) {
        char c = html[i];
        if (!in_tag && c == '<') {
            if (vsp_ci_prefix(html + i, "<script") || vsp_ci_prefix(html + i, "<style")) in_script = 1;
            if (vsp_ci_prefix(html + i, "</script") || vsp_ci_prefix(html + i, "</style")) in_script = 0;
            if (vsp_ci_prefix(html + i, "<br") || vsp_ci_prefix(html + i, "</p") ||
                vsp_ci_prefix(html + i, "</div") || vsp_ci_prefix(html + i, "<li") ||
                vsp_ci_prefix(html + i, "</h1") || vsp_ci_prefix(html + i, "</h2") ||
                vsp_ci_prefix(html + i, "</h3") || vsp_ci_prefix(html + i, "</tr")) {
                if (w > 0 && out[w - 1] != '\n') out[w++] = '\n';
            }
            in_tag = 1;
            continue;
        }
        if (in_tag) { if (c == '>') in_tag = 0; continue; }
        if (in_script) continue;
        if (c == '&') {
            if (strncmp(html + i, "&nbsp;", 6) == 0) { out[w++] = ' '; i += 5; continue; }
            if (strncmp(html + i, "&amp;", 5) == 0) { out[w++] = '&'; i += 4; continue; }
            if (strncmp(html + i, "&lt;", 4) == 0) { out[w++] = '<'; i += 3; continue; }
            if (strncmp(html + i, "&gt;", 4) == 0) { out[w++] = '>'; i += 3; continue; }
            if (strncmp(html + i, "&quot;", 6) == 0) { out[w++] = '"'; i += 5; continue; }
            if (strncmp(html + i, "&#39;", 5) == 0) { out[w++] = '\''; i += 4; continue; }
        }
        if (c == '\r') continue;
        if (c == '\n' || c == '\t') c = ' ';
        if (c == ' ' && (w == 0 || out[w - 1] == ' ' || out[w - 1] == '\n')) continue;
        out[w++] = c;
    }
    while (w > 0 && (out[w - 1] == ' ' || out[w - 1] == '\n')) w--;
    out[w] = 0;
    return out;
}
int64_t vsp_parse_i(const char* s) {
    if (!s) return 0;
    char* end = NULL;
    long long v = strtoll(s, &end, 0);
    if (end == s) return 0;
    return (int64_t)v;
}
double vsp_parse_f(const char* s) { return s ? atof(s) : 0.0; }
const char* vsp_chr(int64_t code) {
    char b[8]; int n = 0;
    unsigned int c = (unsigned int)code;
    if (c < 0x80) b[n++] = (char)c;
    else if (c < 0x800) { b[n++] = (char)(0xC0 | (c >> 6)); b[n++] = (char)(0x80 | (c & 0x3F)); }
    else if (c < 0x10000) { b[n++] = (char)(0xE0 | (c >> 12)); b[n++] = (char)(0x80 | ((c >> 6) & 0x3F)); b[n++] = (char)(0x80 | (c & 0x3F)); }
    else { b[n++] = (char)(0xF0 | (c >> 18)); b[n++] = (char)(0x80 | ((c >> 12) & 0x3F)); b[n++] = (char)(0x80 | ((c >> 6) & 0x3F)); b[n++] = (char)(0x80 | (c & 0x3F)); }
    b[n] = 0; return vsp_dup(b);
}
int64_t vsp_ord(const char* s) { return (s && *s) ? (int64_t)(unsigned char)s[0] : 0; }

/* ============================================================
 * Console, process, files
 * ============================================================ */
void vsp_print_i(int64_t v) { printf("%lld\n", (long long)v); fflush(stdout); }
void vsp_print_f(double v) {
    if (isnan(v) || isinf(v)) { printf("%g\n", v); fflush(stdout); return; }
    double r = round(v);
    if (fabs(v - r) < 1e-12 && fabs(v) < 1e15) printf("%.0f\n", v);
    else { char b[64]; snprintf(b, sizeof b, "%.15g", v); printf("%s\n", b); }
    fflush(stdout);
}
void vsp_print_b(bool v) { printf("%s\n", v ? "true" : "false"); fflush(stdout); }
void vsp_print_s(const char* s) { printf("%s\n", s ? s : "(null)"); fflush(stdout); }
void vsp_eprint_s(const char* s) { fprintf(stderr, "%s\n", s ? s : "(null)"); fflush(stderr); }
const char* vsp_readline(const char* prompt) {
    if (prompt && *prompt) { fputs(prompt, stdout); fflush(stdout); }
    char buf[4096];
    if (!fgets(buf, sizeof buf, stdin)) return vsp_dup("");
    size_t n = strlen(buf);
    while (n > 0 && (buf[n - 1] == '\n' || buf[n - 1] == '\r')) buf[--n] = 0;
    return vsp_dup(buf);
}
void vsp_exit(int64_t code) { exit((int)code); }
void vsp_sleep_ms(int64_t ms) {
#ifdef _WIN32
    Sleep((DWORD)(ms < 0 ? 0 : ms));
#else
    struct timespec ts; ts.tv_sec = ms / 1000; ts.tv_nsec = (ms % 1000) * 1000000L; nanosleep(&ts, NULL);
#endif
}
double vsp_time(void) {
#ifdef _WIN32
    FILETIME ft; GetSystemTimeAsFileTime(&ft);
    ULARGE_INTEGER u; u.LowPart = ft.dwLowDateTime; u.HighPart = ft.dwHighDateTime;
    return ((double)u.QuadPart / 10000000.0) - 11644473600.0;
#else
    struct timespec ts; clock_gettime(CLOCK_REALTIME, &ts);
    return (double)ts.tv_sec + (double)ts.tv_nsec / 1e9;
#endif
}
int64_t vsp_clock_ms(void) {
#ifdef _WIN32
    return (int64_t)GetTickCount64();
#else
    struct timespec ts; clock_gettime(CLOCK_MONOTONIC, &ts);
    return (int64_t)ts.tv_sec * 1000 + ts.tv_nsec / 1000000;
#endif
}
static uint64_t vsp_rng_state = 0;
static uint64_t vsp_rng_next(void) {
    if (!vsp_rng_state) vsp_rng_state = (uint64_t)time(NULL) ^ ((uint64_t)vsp_clock_ms() << 21) ^ 0x9E3779B97F4A7C15ULL;
    uint64_t x = vsp_rng_state;
    x ^= x << 13; x ^= x >> 7; x ^= x << 17;
    vsp_rng_state = x;
    return x;
}
double vsp_random(void) { return (double)(vsp_rng_next() >> 11) / 9007199254740992.0; }
int64_t vsp_randomint(int64_t lo, int64_t hi) {
    if (hi <= lo) return lo;
    uint64_t span = (uint64_t)(hi - lo) + 1;
    return lo + (int64_t)(vsp_rng_next() % span);
}
const char* vsp_appdir(void) {
#ifdef _WIN32
    wchar_t wbuf[4096]; DWORD n = GetModuleFileNameW(NULL, wbuf, 4096);
    char buf[8192]; WideCharToMultiByte(CP_UTF8, 0, wbuf, (int)n, buf, sizeof buf, NULL, NULL);
    char* slash = strrchr(buf, '\\'); if (!slash) slash = strrchr(buf, '/');
    if (slash) *slash = 0;
    return vsp_dup(buf);
#else
    char buf[4096]; ssize_t n = readlink("/proc/self/exe", buf, sizeof buf - 1);
    if (n <= 0) return vsp_cwd();
    buf[n] = 0;
    char* slash = strrchr(buf, '/'); if (slash) *slash = 0;
    return vsp_dup(buf);
#endif
}
const char* vsp_cwd(void) {
#ifdef _WIN32
    char buf[4096]; if (_getcwd(buf, sizeof buf)) return vsp_dup(buf);
#else
    char buf[4096]; if (getcwd(buf, sizeof buf)) return vsp_dup(buf);
#endif
    return vsp_dup(".");
}
const char* vsp_env(const char* name) {
    const char* v = getenv(name ? name : "");
    return v ? v : "";
}
int64_t vsp_shell(const char* cmd) {
    if (!cmd) return -1;
    int r = system(cmd);
    return (int64_t)r;
}
const char* vsp_shelloutput(const char* cmd) {
    if (!cmd) return vsp_dup("");
#ifdef _WIN32
    FILE* f = _popen(cmd, "rb");
#else
    FILE* f = popen(cmd, "r");
#endif
    if (!f) return vsp_dup("");
    size_t cap = 4096, len = 0;
    char* buf = (char*)malloc(cap);
    size_t n;
    while ((n = fread(buf + len, 1, cap - len - 1, f)) > 0) {
        len += n;
        if (cap - len < 1024) { cap *= 2; buf = (char*)realloc(buf, cap); }
    }
    buf[len] = 0;
#ifdef _WIN32
    _pclose(f);
#else
    pclose(f);
#endif
    return buf;
}

static bool vsp_headless_flag = false;
static int vsp_saved_argc = 0;
static char** vsp_saved_argv = NULL;
void vsp_runtime_init(int argc, char** argv) {
    vsp_saved_argc = argc;
    vsp_saved_argv = argv;
    vsp_headless_flag = false;
    const char* env = getenv("VSP_HEADLESS");
    if (env && strcmp(env, "0") != 0 && *env) vsp_headless_flag = true;
    for (int i = 1; i < argc; i++) if (strcmp(argv[i], "--headless") == 0) vsp_headless_flag = true;
#ifdef _WIN32
    SetConsoleOutputCP(CP_UTF8);
    SetConsoleCP(CP_UTF8);
#endif
}
bool vsp_headless(int argc, char** argv) {
    (void)argc; (void)argv;
    return vsp_headless_flag;
}
int64_t vsp_argc(void) { return (int64_t)vsp_saved_argc; }
const char* vsp_argv(int64_t index) {
    if (index < 0 || index >= vsp_saved_argc || !vsp_saved_argv[index]) return "";
    return vsp_saved_argv[index];
}
bool vsp_openurl(const char* url) {
    if (!url || !*url) return false;
#ifdef _WIN32
    wchar_t wurl[4096];
    int n = MultiByteToWideChar(CP_UTF8, 0, url, -1, wurl, 4096);
    if (n <= 0) return false;
    HINSTANCE r = ShellExecuteW(NULL, L"open", wurl, NULL, NULL, SW_SHOWNORMAL);
    return ((INT_PTR)r > 32);
#elif defined(__APPLE__)
    char cmd[8192]; snprintf(cmd, sizeof cmd, "open '%s' >/dev/null 2>&1 &", url); return system(cmd) == 0;
#else
    char cmd[8192]; snprintf(cmd, sizeof cmd, "xdg-open '%s' >/dev/null 2>&1 &", url); return system(cmd) == 0;
#endif
}

const char* vsp_httpget(const char* url);
const char* vsp_http_request(const char* method, const char* url, const char* headers, const char* body);

const char* vsp_readfile(const char* path) {
    if (!path) return vsp_dup("");
    if (strncmp(path, "http://", 7) == 0 || strncmp(path, "https://", 8) == 0) return vsp_httpget(path);
    if (strncmp(path, "file://", 7) == 0) path += 7;
    FILE* f = fopen(path, "rb");
    if (!f) return vsp_dup("");
    fseek(f, 0, SEEK_END); long sz = ftell(f); fseek(f, 0, SEEK_SET);
    if (sz < 0) sz = 0;
    char* buf = (char*)malloc((size_t)sz + 1);
    size_t n = fread(buf, 1, (size_t)sz, f);
    buf[n] = 0; fclose(f);
    return buf;
}
static bool vsp_ensure_parent_dirs(const char* path) {
    char tmp[4096]; snprintf(tmp, sizeof tmp, "%s", path);
    for (char* p = tmp + 1; *p; p++) {
        if (*p == '/' || *p == '\\') {
            *p = 0;
#ifdef _WIN32
            _mkdir(tmp);
#else
            mkdir(tmp, 0755);
#endif
            *p = '/';
        }
    }
    return true;
}
bool vsp_writefile(const char* path, const char* data) {
    if (!path) return false;
    if (strncmp(path, "http://", 7) == 0 || strncmp(path, "https://", 8) == 0) {
        const char* r = vsp_http_request("PUT", path, "Content-Type: application/octet-stream", data ? data : "");
        return r != NULL;
    }
    if (strncmp(path, "file://", 7) == 0) path += 7;
    vsp_ensure_parent_dirs(path);
    FILE* f = fopen(path, "wb");
    if (!f) return false;
    size_t n = data ? strlen(data) : 0;
    size_t w = n ? fwrite(data, 1, n, f) : 0;
    fclose(f);
    return w == n;
}
bool vsp_appendfile(const char* path, const char* data) {
    if (!path) return false;
    FILE* f = fopen(path, "ab"); if (!f) return false;
    size_t n = data ? strlen(data) : 0;
    size_t w = n ? fwrite(data, 1, n, f) : 0;
    fclose(f); return w == n;
}
bool vsp_fileexists(const char* path) {
    if (!path) return false;
    FILE* f = fopen(path, "rb"); if (f) { fclose(f); return true; } return false;
}
bool vsp_deletefile(const char* path) { return path && remove(path) == 0; }

/* ============================================================
 * JSON helpers (compact, zero-allocation-required parser)
 * ============================================================ */
static const char* j_skip(const char* p) { while (*p && isspace((unsigned char)*p)) p++; return p; }
static const char* j_skip_string(const char* p) {
    if (*p != '"') return p;
    p++;
    while (*p) { if (*p == '\\' && p[1]) p += 2; else if (*p == '"') return p + 1; else p++; }
    return p;
}
static const char* j_skip_value(const char* p);
static const char* j_skip_container(const char* p) {
    char open = *p, close = open == '{' ? '}' : ']';
    int depth = 0; int in_str = 0;
    while (*p) {
        if (in_str) { if (*p == '\\' && p[1]) p++; else if (*p == '"') in_str = 0; }
        else if (*p == '"') in_str = 1;
        else if (*p == open) depth++;
        else if (*p == close) { depth--; if (depth == 0) return p + 1; }
        p++;
    }
    return p;
}
static const char* j_skip_value(const char* p) {
    p = j_skip(p);
    if (*p == '"') return j_skip_string(p);
    if (*p == '{' || *p == '[') return j_skip_container(p);
    while (*p && *p != ',' && *p != '}' && *p != ']' && !isspace((unsigned char)*p)) p++;
    return p;
}
static bool j_key_equals(const char* kstart, const char* kend, const char* key) {
    size_t n = (size_t)(kend - kstart);
    return strlen(key) == n && strncmp(kstart, key, n) == 0;
}
static const char* j_object_get(const char* obj, const char* key) {
    const char* p = j_skip(obj);
    if (*p != '{') return NULL;
    p++;
    while (*p) {
        p = j_skip(p);
        if (*p == '}') return NULL;
        if (*p != '"') return NULL;
        const char* ks = p + 1;
        const char* ke = j_skip_string(p);
        if (!*ke) return NULL;
        int found = j_key_equals(ks, ke - 1, key);
        p = j_skip(ke);
        if (*p != ':') return NULL;
        p = j_skip(p + 1);
        if (found) return p;
        p = j_skip_value(p);
        if (*p == ',') { p++; continue; }
        if (*p == '}') return NULL;
        return NULL;
    }
    return NULL;
}
static const char* j_array_get(const char* arr, int64_t idx) {
    const char* p = j_skip(arr);
    if (*p != '[') return NULL;
    p++;
    int64_t i = 0;
    while (*p) {
        p = j_skip(p);
        if (*p == ']') return NULL;
        if (i == idx) return p;
        p = j_skip_value(p);
        if (*p == ',') { p++; i++; continue; }
        return NULL;
    }
    return NULL;
}
static const char* j_path(const char* json, const char* path) {
    if (!json || !path) return NULL;
    const char* p = j_skip(json);
    char seg[256];
    const char* q = path;
    while (*q) {
        while (*q == '.' || *q == '/' || *q == '[') q++;
        if (!*q) break;
        size_t n = 0;
        while (*q && *q != '.' && *q != '/' && *q != '[' && *q != ']' && n < sizeof(seg) - 1) seg[n++] = *q++;
        seg[n] = 0;
        if (*q == ']') q++;
        p = j_skip(p);
        bool numeric = true;
        for (size_t i = 0; i < n; i++) if (!isdigit((unsigned char)seg[i])) numeric = false;
        if (numeric) p = j_array_get(p, atoll(seg));
        else p = j_object_get(p, seg);
        if (!p) return NULL;
    }
    return p;
}
const char* vsp_json_get(const char* json, const char* path) {
    const char* p = j_path(json, path);
    if (!p) return vsp_dup("");
    const char* e = j_skip_value(p);
    while (e > p && isspace((unsigned char)e[-1])) e--;
    return vsp_dupn(p, (size_t)(e - p));
}
static const char* j_unescape(const char* p) {
    if (!p) return vsp_dup("");
    p = j_skip(p);
    if (*p != '"') return vsp_dup("");
    p++;
    size_t cap = strlen(p) + 1, w = 0;
    char* out = (char*)malloc(cap);
    while (*p && *p != '"') {
        if (*p == '\\' && p[1]) {
            p++;
            switch (*p) {
                case 'n': out[w++] = '\n'; break;
                case 't': out[w++] = '\t'; break;
                case 'r': out[w++] = '\r'; break;
                case 'b': out[w++] = '\b'; break;
                case 'f': out[w++] = '\f'; break;
                case 'u': {
                    unsigned code = 0; for (int i = 0; i < 4 && p[1]; i++) { p++; code <<= 4; if (*p >= '0' && *p <= '9') code |= (unsigned)(*p - '0'); else if (*p >= 'a' && *p <= 'f') code |= (unsigned)(*p - 'a' + 10); else if (*p >= 'A' && *p <= 'F') code |= (unsigned)(*p - 'A' + 10); }
                    if (code < 0x80) out[w++] = (char)code;
                    else if (code < 0x800) { out[w++] = (char)(0xC0 | (code >> 6)); out[w++] = (char)(0x80 | (code & 0x3F)); }
                    else { out[w++] = (char)(0xE0 | (code >> 12)); out[w++] = (char)(0x80 | ((code >> 6) & 0x3F)); out[w++] = (char)(0x80 | (code & 0x3F)); }
                    break;
                }
                default: out[w++] = *p; break;
            }
            p++;
        } else out[w++] = *p++;
    }
    out[w] = 0;
    return out;
}
const char* vsp_json_str(const char* json, const char* path) { return j_unescape(j_path(json, path)); }
int64_t vsp_json_int(const char* json, const char* path) { const char* p = j_path(json, path); return p ? (int64_t)strtoll(p, NULL, 10) : 0; }
double vsp_json_float(const char* json, const char* path) { const char* p = j_path(json, path); return p ? atof(p) : 0.0; }
bool vsp_json_bool(const char* json, const char* path) { const char* p = j_path(json, path); return p && strncmp(p, "true", 4) == 0; }
int64_t vsp_json_array_len(const char* json, const char* path) {
    const char* p = path && *path ? j_path(json, path) : j_skip(json);
    if (!p) return 0;
    p = j_skip(p);
    if (*p != '[') return 0;
    p++;
    int64_t count = 0;
    while (*p) {
        p = j_skip(p);
        if (*p == ']') return count;
        count++;
        p = j_skip_value(p);
        p = j_skip(p);
        if (*p == ',') { p++; continue; }
        if (*p == ']') return count;
        return count;
    }
    return count;
}
const char* vsp_json_array_get(const char* raw, int64_t index) {
    const char* p = j_array_get(raw, index);
    if (!p) return vsp_dup("");
    const char* e = j_skip_value(p);
    while (e > p && isspace((unsigned char)e[-1])) e--;
    return vsp_dupn(p, (size_t)(e - p));
}
const char* vsp_json_escape(const char* s) {
    if (!s) return vsp_dup("");
    size_t n = strlen(s);
    char* out = (char*)malloc(n * 6 + 1);
    char* w = out;
    for (const unsigned char* p = (const unsigned char*)s; *p; p++) {
        switch (*p) {
            case '"': *w++ = '\\'; *w++ = '"'; break;
            case '\\': *w++ = '\\'; *w++ = '\\'; break;
            case '\n': *w++ = '\\'; *w++ = 'n'; break;
            case '\r': *w++ = '\\'; *w++ = 'r'; break;
            case '\t': *w++ = '\\'; *w++ = 't'; break;
            default:
                if (*p < 0x20) { w += sprintf(w, "\\u%04x", *p); }
                else *w++ = (char)*p;
        }
    }
    *w = 0;
    return out;
}

/* ============================================================
 * Cryptography: SHA-256, SHA-512, HMAC, PBKDF2, Base64, random
 * ============================================================ */
static uint32_t rotr32(uint32_t x, int n) { return (x >> n) | (x << (32 - n)); }
static uint64_t rotr64(uint64_t x, int n) { return (x >> n) | (x << (64 - n)); }
static const uint32_t K256[64] = {
    0x428a2f98,0x71374491,0xb5c0fbcf,0xe9b5dba5,0x3956c25b,0x59f111f1,0x923f82a4,0xab1c5ed5,0xd807aa98,0x12835b01,0x243185be,0x550c7dc3,0x72be5d74,0x80deb1fe,0x9bdc06a7,0xc19bf174,
    0xe49b69c1,0xefbe4786,0x0fc19dc6,0x240ca1cc,0x2de92c6f,0x4a7484aa,0x5cb0a9dc,0x76f988da,0x983e5152,0xa831c66d,0xb00327c8,0xbf597fc7,0xc6e00bf3,0xd5a79147,0x06ca6351,0x14292967,
    0x27b70a85,0x2e1b2138,0x4d2c6dfc,0x53380d13,0x650a7354,0x766a0abb,0x81c2c92e,0x92722c85,0xa2bfe8a1,0xa81a664b,0xc24b8b70,0xc76c51a3,0xd192e819,0xd6990624,0xf40e3585,0x106aa070,
    0x19a4c116,0x1e376c08,0x2748774c,0x34b0bcb5,0x391c0cb3,0x4ed8aa4a,0x5b9cca4f,0x682e6ff3,0x748f82ee,0x78a5636f,0x84c87814,0x8cc70208,0x90befffa,0xa4506ceb,0xbef9a3f7,0xc67178f2
};
static void sha256_raw(const uint8_t* data, size_t len, uint8_t out[32]) {
    uint32_t h[8] = {0x6a09e667,0xbb67ae85,0x3c6ef372,0xa54ff53a,0x510e527f,0x9b05688c,0x1f83d9ab,0x5be0cd19};
    size_t total = ((len + 9 + 63) / 64) * 64;
    uint8_t* msg = (uint8_t*)calloc(total, 1);
    memcpy(msg, data, len); msg[len] = 0x80;
    uint64_t bits = (uint64_t)len * 8;
    for (int i = 0; i < 8; i++) msg[total - 1 - i] = (uint8_t)(bits >> (8 * i));
    for (size_t off = 0; off < total; off += 64) {
        uint32_t w[64];
        for (int i = 0; i < 16; i++) w[i] = ((uint32_t)msg[off+i*4]<<24)|((uint32_t)msg[off+i*4+1]<<16)|((uint32_t)msg[off+i*4+2]<<8)|msg[off+i*4+3];
        for (int i = 16; i < 64; i++) {
            uint32_t s0 = rotr32(w[i-15],7)^rotr32(w[i-15],18)^(w[i-15]>>3);
            uint32_t s1 = rotr32(w[i-2],17)^rotr32(w[i-2],19)^(w[i-2]>>10);
            w[i] = w[i-16] + s0 + w[i-7] + s1;
        }
        uint32_t a=h[0],b=h[1],c=h[2],d=h[3],e=h[4],f=h[5],g=h[6],hh=h[7];
        for (int i = 0; i < 64; i++) {
            uint32_t S1 = rotr32(e,6)^rotr32(e,11)^rotr32(e,25);
            uint32_t ch = (e&f)^((~e)&g);
            uint32_t t1 = hh + S1 + ch + K256[i] + w[i];
            uint32_t S0 = rotr32(a,2)^rotr32(a,13)^rotr32(a,22);
            uint32_t maj = (a&b)^(a&c)^(b&c);
            uint32_t t2 = S0 + maj;
            hh=g; g=f; f=e; e=d+t1; d=c; c=b; b=a; a=t1+t2;
        }
        h[0]+=a; h[1]+=b; h[2]+=c; h[3]+=d; h[4]+=e; h[5]+=f; h[6]+=g; h[7]+=hh;
    }
    for (int i = 0; i < 8; i++) { out[i*4]=(uint8_t)(h[i]>>24); out[i*4+1]=(uint8_t)(h[i]>>16); out[i*4+2]=(uint8_t)(h[i]>>8); out[i*4+3]=(uint8_t)h[i]; }
    free(msg);
}
static void sha512_raw(const uint8_t* data, size_t len, uint8_t out[64]) {
    static const uint64_t K[80] = {
        0x428a2f98d728ae22ULL,0x7137449123ef65cdULL,0xb5c0fbcfec4d3b2fULL,0xe9b5dba58189dbbcULL,0x3956c25bf348b538ULL,0x59f111f1b605d019ULL,0x923f82a4af194f9bULL,0xab1c5ed5da6d8118ULL,
        0xd807aa98a3030242ULL,0x12835b0145706fbeULL,0x243185be4ee4b28cULL,0x550c7dc3d5ffb4e2ULL,0x72be5d74f27b896fULL,0x80deb1fe3b1696b1ULL,0x9bdc06a725c71235ULL,0xc19bf174cf692694ULL,
        0xe49b69c19ef14ad2ULL,0xefbe4786384f25e3ULL,0x0fc19dc68b8cd5b5ULL,0x240ca1cc77ac9c65ULL,0x2de92c6f592b0275ULL,0x4a7484aa6ea6e483ULL,0x5cb0a9dcbd41fbd4ULL,0x76f988da831153b5ULL,
        0x983e5152ee66dfabULL,0xa831c66d2db43210ULL,0xb00327c898fb213fULL,0xbf597fc7beef0ee4ULL,0xc6e00bf33da88fc2ULL,0xd5a79147930aa725ULL,0x06ca6351e003826fULL,0x142929670a0e6e70ULL,
        0x27b70a8546d22ffcULL,0x2e1b21385c26c926ULL,0x4d2c6dfc5ac42aedULL,0x53380d139d95b3dfULL,0x650a73548baf63deULL,0x766a0abb3c77b2a8ULL,0x81c2c92e47edaee6ULL,0x92722c851482353bULL,
        0xa2bfe8a14cf10364ULL,0xa81a664bbc423001ULL,0xc24b8b70d0f89791ULL,0xc76c51a30654be30ULL,0xd192e819d6ef5218ULL,0xd69906245565a910ULL,0xf40e35855771202aULL,0x106aa07032bbd1b8ULL,
        0x19a4c116b8d2d0c8ULL,0x1e376c085141ab53ULL,0x2748774cdf8eeb99ULL,0x34b0bcb5e19b48a8ULL,0x391c0cb3c5c95a63ULL,0x4ed8aa4ae3418acbULL,0x5b9cca4f7763e373ULL,0x682e6ff3d6b2b8a3ULL,
        0x748f82ee5defb2fcULL,0x78a5636f43172f60ULL,0x84c87814a1f0ab72ULL,0x8cc702081a6439ecULL,0x90befffa23631e28ULL,0xa4506cebde82bde9ULL,0xbef9a3f7b2c67915ULL,0xc67178f2e372532bULL,
        0xca273eceea26619cULL,0xd186b8c721c0c207ULL,0xeada7dd6cde0eb1eULL,0xf57d4f7fee6ed178ULL,0x06f067aa72176fbaULL,0x0a637dc5a2c898a6ULL,0x113f9804bef90daeULL,0x1b710b35131c471bULL,
        0x28db77f523047d84ULL,0x32caab7b40c72493ULL,0x3c9ebe0a15c9bebcULL,0x431d67c49c100d4cULL,0x4cc5d4becb3e42b6ULL,0x597f299cfc657e2aULL,0x5fcb6fab3ad6faecULL,0x6c44198c4a475817ULL
    };
    uint64_t h[8] = {0x6a09e667f3bcc908ULL,0xbb67ae8584caa73bULL,0x3c6ef372fe94f82bULL,0xa54ff53a5f1d36f1ULL,0x510e527fade682d1ULL,0x9b05688c2b3e6c1fULL,0x1f83d9abfb41bd6bULL,0x5be0cd19137e2179ULL};
    size_t total = ((len + 17 + 127) / 128) * 128;
    uint8_t* msg = (uint8_t*)calloc(total, 1);
    memcpy(msg, data, len); msg[len] = 0x80;
    uint64_t bits = (uint64_t)len * 8;
    for (int i = 0; i < 8; i++) msg[total - 1 - i] = (uint8_t)(bits >> (8 * i));
    for (size_t off = 0; off < total; off += 128) {
        uint64_t w[80];
        for (int i = 0; i < 16; i++) { uint64_t v = 0; for (int j = 0; j < 8; j++) v = (v << 8) | msg[off+i*8+j]; w[i] = v; }
        for (int i = 16; i < 80; i++) {
            uint64_t s0 = rotr64(w[i-15],1)^rotr64(w[i-15],8)^(w[i-15]>>7);
            uint64_t s1 = rotr64(w[i-2],19)^rotr64(w[i-2],61)^(w[i-2]>>6);
            w[i] = w[i-16] + s0 + w[i-7] + s1;
        }
        uint64_t a=h[0],b=h[1],c=h[2],d=h[3],e=h[4],f=h[5],g=h[6],hh=h[7];
        for (int i = 0; i < 80; i++) {
            uint64_t S1 = rotr64(e,14)^rotr64(e,18)^rotr64(e,41);
            uint64_t ch = (e&f)^((~e)&g);
            uint64_t t1 = hh + S1 + ch + K[i] + w[i];
            uint64_t S0 = rotr64(a,28)^rotr64(a,34)^rotr64(a,39);
            uint64_t maj = (a&b)^(a&c)^(b&c);
            uint64_t t2 = S0 + maj;
            hh=g; g=f; f=e; e=d+t1; d=c; c=b; b=a; a=t1+t2;
        }
        h[0]+=a; h[1]+=b; h[2]+=c; h[3]+=d; h[4]+=e; h[5]+=f; h[6]+=g; h[7]+=hh;
    }
    for (int i = 0; i < 8; i++) for (int j = 0; j < 8; j++) out[i*8+j] = (uint8_t)(h[i] >> (56 - 8*j));
    free(msg);
}
static const char* vsp_hexbytes(const uint8_t* data, size_t n) {
    static const char* hex = "0123456789abcdef";
    char* out = (char*)malloc(n * 2 + 1);
    for (size_t i = 0; i < n; i++) { out[i*2] = hex[data[i] >> 4]; out[i*2+1] = hex[data[i] & 15]; }
    out[n*2] = 0;
    return out;
}
const char* vsp_sha256(const char* data) { uint8_t d[32]; sha256_raw((const uint8_t*)(data ? data : ""), data ? strlen(data) : 0, d); return vsp_hexbytes(d, 32); }
const char* vsp_sha512(const char* data) { uint8_t d[64]; sha512_raw((const uint8_t*)(data ? data : ""), data ? strlen(data) : 0, d); return vsp_hexbytes(d, 64); }
const char* vsp_hmac_sha256(const char* key, const char* data) {
    if (!key) key = ""; if (!data) data = "";
    uint8_t k[64]; memset(k, 0, 64);
    size_t kl = strlen(key);
    if (kl > 64) sha256_raw((const uint8_t*)key, kl, k); else memcpy(k, key, kl);
    size_t dl = strlen(data);
    uint8_t* inner = (uint8_t*)malloc(64 + dl);
    for (int i = 0; i < 64; i++) inner[i] = k[i] ^ 0x36;
    memcpy(inner + 64, data, dl);
    uint8_t ih[32]; sha256_raw(inner, 64 + dl, ih); free(inner);
    uint8_t outer[64 + 32];
    for (int i = 0; i < 64; i++) outer[i] = k[i] ^ 0x5c;
    memcpy(outer + 64, ih, 32);
    uint8_t oh[32]; sha256_raw(outer, 96, oh);
    return vsp_hexbytes(oh, 32);
}
const char* vsp_pbkdf2(const char* password, const char* salt, int64_t iterations) {
    if (!password) password = ""; if (!salt) salt = "";
    if (iterations < 1) iterations = 1;
    if (iterations > 2000000) iterations = 2000000;
    uint8_t k[64]; memset(k, 0, 64);
    size_t kl = strlen(password);
    if (kl > 64) sha256_raw((const uint8_t*)password, kl, k); else memcpy(k, password, kl);
    uint8_t* msg = (uint8_t*)malloc(64 + strlen(salt) + 4);
    for (int i = 0; i < 64; i++) msg[i] = k[i] ^ 0x36;
    memcpy(msg + 64, salt, strlen(salt));
    msg[64 + strlen(salt)] = 0; msg[64 + strlen(salt) + 1] = 0; msg[64 + strlen(salt) + 2] = 0; msg[64 + strlen(salt) + 3] = 1;
    uint8_t u[32]; sha256_raw(msg, 64 + strlen(salt) + 4, u);
    uint8_t t[32]; memcpy(t, u, 32);
    uint8_t outerbase[64]; for (int i = 0; i < 64; i++) outerbase[i] = k[i] ^ 0x5c;
    for (int64_t it = 1; it < iterations; it++) {
        uint8_t in[96]; memcpy(in, outerbase, 64); memcpy(in + 64, u, 32);
        uint8_t o[32]; sha256_raw(in, 96, o);
        uint8_t in2[96]; memcpy(in2, outerbase, 64); memcpy(in2 + 64, o, 32);
        uint8_t in3[64 + 32]; for (int i = 0; i < 64; i++) in3[i] = k[i] ^ 0x36; memcpy(in3 + 64, o, 32);
        sha256_raw(in3, 96, u);
        for (int i = 0; i < 32; i++) t[i] ^= u[i];
    }
    free(msg);
    return vsp_hexbytes(t, 32);
}
static const char* B64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const char* vsp_base64_encode(const char* data) {
    if (!data) data = "";
    size_t n = strlen(data);
    char* out = (char*)malloc(((n + 2) / 3) * 4 + 1);
    size_t w = 0;
    for (size_t i = 0; i < n; i += 3) {
        uint32_t v = ((uint32_t)(uint8_t)data[i]) << 16;
        if (i + 1 < n) v |= ((uint32_t)(uint8_t)data[i+1]) << 8;
        if (i + 2 < n) v |= (uint32_t)(uint8_t)data[i+2];
        out[w++] = B64[(v >> 18) & 63]; out[w++] = B64[(v >> 12) & 63];
        out[w++] = i + 1 < n ? B64[(v >> 6) & 63] : '=';
        out[w++] = i + 2 < n ? B64[v & 63] : '=';
    }
    out[w] = 0; return out;
}
const char* vsp_base64_decode(const char* data) {
    if (!data) return vsp_dup("");
    size_t n = strlen(data);
    char* out = (char*)malloc(n * 3 / 4 + 4);
    size_t w = 0; uint32_t acc = 0; int bits = 0;
    for (size_t i = 0; i < n; i++) {
        char c = data[i];
        if (isspace((unsigned char)c)) continue;
        if (c == '=') break;
        const char* pos = strchr(B64, c);
        if (!pos) continue;
        acc = (acc << 6) | (uint32_t)(pos - B64);
        bits += 6;
        if (bits >= 8) { bits -= 8; out[w++] = (char)((acc >> bits) & 0xFF); }
    }
    out[w] = 0; return out;
}
const char* vsp_randomhex(int64_t bytes) {
    if (bytes < 0) bytes = 0; if (bytes > 65536) bytes = 65536;
    uint8_t* b = (uint8_t*)malloc((size_t)bytes + 1);
#ifdef _WIN32
    HCRYPTPROV prov;
    if (CryptAcquireContextA(&prov, NULL, NULL, PROV_RSA_FULL, CRYPT_VERIFYCONTEXT)) {
        CryptGenRandom(prov, (DWORD)bytes, b); CryptReleaseContext(prov, 0);
    } else for (int64_t i = 0; i < bytes; i++) b[i] = (uint8_t)(vsp_rng_next() & 255);
#else
    FILE* f = fopen("/dev/urandom", "rb");
    if (f) { size_t r = fread(b, 1, (size_t)bytes, f); (void)r; fclose(f); }
    else for (int64_t i = 0; i < bytes; i++) b[i] = (uint8_t)(vsp_rng_next() & 255);
#endif
    return vsp_hexbytes(b, (size_t)bytes);
}
const char* vsp_uuid(void) {
    const char* h = vsp_randomhex(16);
    char* out = (char*)malloc(37);
    memcpy(out, h, 8); out[8] = '-'; memcpy(out + 9, h + 8, 4); out[13] = '-'; memcpy(out + 14, h + 12, 4); out[18] = '-';
    memcpy(out + 19, h + 16, 4); out[23] = '-'; memcpy(out + 24, h + 20, 12); out[36] = 0;
    out[14] = '4';
    char v = out[19]; out[19] = "89ab"[(v >= '0' && v <= '9') ? (v - '0') & 3 : (v & 3)];
    return out;
}
const char* vsp_hex(int64_t v) { char b[32]; snprintf(b, sizeof b, "0x%llx", (unsigned long long)v); return vsp_dup(b); }
const char* vsp_bin(int64_t v) {
    char b[66]; b[0] = '0'; b[1] = 'b'; int p = 2;
    bool started = false;
    for (int i = 62; i >= 0; i--) { int bit = (int)(((uint64_t)v >> i) & 1); if (bit) started = true; if (started) b[p++] = (char)('0' + bit); }
    if (!started) b[p++] = '0';
    b[p] = 0; return vsp_dup(b);
}

/* ============================================================
 * Tasks, mutexes
 * ============================================================ */
struct VspTask {
#ifdef _WIN32
    HANDLE thread;
#else
    pthread_t thread;
#endif
    int started;
    void* (*fn)(void*);
    void* arg;
    int64_t i;
    double f;
    void* p;
};
VspTask* vsp_task_new(void) { return (VspTask*)calloc(1, sizeof(VspTask)); }
#ifdef _WIN32
static DWORD WINAPI vsp_task_trampoline(LPVOID ptr) { VspTask* t = (VspTask*)ptr; t->fn(t->arg); return 0; }
void vsp_task_start(VspTask* t, void* (*fn)(void*), void* arg) {
    t->fn = fn; t->arg = arg;
    t->thread = CreateThread(NULL, 0, vsp_task_trampoline, t, 0, NULL);
    t->started = t->thread != NULL;
    if (!t->started) fn(arg);
}
static void vsp_task_join(VspTask* t) { if (t && t->started) { WaitForSingleObject(t->thread, INFINITE); CloseHandle(t->thread); t->started = 0; } }
#else
static void* vsp_task_trampoline(void* ptr) { VspTask* t = (VspTask*)ptr; t->fn(t->arg); return NULL; }
void vsp_task_start(VspTask* t, void* (*fn)(void*), void* arg) {
    t->fn = fn; t->arg = arg;
    t->started = pthread_create(&t->thread, NULL, vsp_task_trampoline, t) == 0;
    if (!t->started) fn(arg);
}
static void vsp_task_join(VspTask* t) { if (t && t->started) { pthread_join(t->thread, NULL); t->started = 0; } }
#endif
void vsp_task_set_i(VspTask* t, int64_t v) { t->i = v; }
void vsp_task_set_f(VspTask* t, double v) { t->f = v; }
void vsp_task_set_p(VspTask* t, void* v) { t->p = v; }
int64_t vsp_await_i(VspTask* t) { vsp_task_join(t); return t->i; }
double vsp_await_f(VspTask* t) { vsp_task_join(t); return t->f; }
bool vsp_await_b(VspTask* t) { vsp_task_join(t); return t->i != 0; }
const char* vsp_await_s(VspTask* t) { vsp_task_join(t); return t->p ? (const char*)t->p : ""; }
void vsp_await_void(VspTask* t) { vsp_task_join(t); }
void* vsp_mutex_new(void) {
#ifdef _WIN32
    CRITICAL_SECTION* cs = (CRITICAL_SECTION*)malloc(sizeof(CRITICAL_SECTION)); InitializeCriticalSection(cs); return cs;
#else
    pthread_mutex_t* m = (pthread_mutex_t*)malloc(sizeof(pthread_mutex_t)); pthread_mutex_init(m, NULL); return m;
#endif
}
void vsp_lock(void* m) {
#ifdef _WIN32
    if (m) EnterCriticalSection((CRITICAL_SECTION*)m);
#else
    if (m) pthread_mutex_lock((pthread_mutex_t*)m);
#endif
}
void vsp_unlock(void* m) {
#ifdef _WIN32
    if (m) LeaveCriticalSection((CRITICAL_SECTION*)m);
#else
    if (m) pthread_mutex_unlock((pthread_mutex_t*)m);
#endif
}

/* ============================================================
 * String lists / split / join
 * ============================================================ */
VspListStr* vsp_list_str_new(void) { VspListStr* l = (VspListStr*)calloc(1, sizeof(VspListStr)); return l; }
static void vsp_list_str_grow(VspListStr* l) {
    if (l->len < l->cap) return;
    l->cap = l->cap ? l->cap * 2 : 8;
    l->data = (const char**)realloc(l->data, sizeof(const char*) * (size_t)l->cap);
}
void vsp_list_str_push(VspListStr* l, const char* v) { vsp_list_str_grow(l); l->data[l->len++] = v ? v : ""; }
const char* vsp_list_str_pop(VspListStr* l) { if (!l || l->len <= 0) return ""; return l->data[--l->len]; }
const char* vsp_list_str_get(VspListStr* l, int64_t i) { if (!l || i < 0 || i >= l->len) return ""; return l->data[i]; }
void vsp_list_str_set(VspListStr* l, int64_t i, const char* v) { if (l && i >= 0 && i < l->len) l->data[i] = v ? v : ""; }
int64_t vsp_list_str_len(VspListStr* l) { return l ? l->len : 0; }
void vsp_list_str_clear(VspListStr* l) { if (l) l->len = 0; }
VspListStr* vsp_split(const char* s, const char* sep) {
    VspListStr* l = vsp_list_str_new();
    if (!s) return l;
    if (!sep || !*sep) { vsp_list_str_push(l, s); return l; }
    size_t sl = strlen(sep);
    const char* p = s;
    const char* hit;
    while ((hit = strstr(p, sep))) {
        vsp_list_str_push(l, vsp_dupn(p, (size_t)(hit - p)));
        p = hit + sl;
    }
    vsp_list_str_push(l, vsp_dup(p));
    return l;
}
const char* vsp_join_str(VspListStr* l, const char* sep) {
    if (!l) return vsp_dup("");
    if (!sep) sep = "";
    const char* out = vsp_dup("");
    for (int64_t i = 0; i < l->len; i++) {
        if (i > 0) out = vsp_concat(out, sep);
        out = vsp_concat(out, l->data[i]);
    }
    return out;
}

/* ============================================================
 * LAN multiplayer (TCP, length-prefixed broadcast)
 * ============================================================ */
#ifdef _WIN32
static SOCKET lan_server = INVALID_SOCKET;
static SOCKET lan_peers[64];
static int lan_peer_count = 0;
static volatile int lan_running = 0;
static CRITICAL_SECTION lan_cs;
static int lan_cs_ready = 0;
static void lan_init_net(void) {
    static int wsa = 0;
    if (!wsa) { WSADATA d; WSAStartup(MAKEWORD(2, 2), &d); wsa = 1; }
    if (!lan_cs_ready) { InitializeCriticalSection(&lan_cs); lan_cs_ready = 1; }
}
static void lan_close_socket(SOCKET s) { closesocket(s); }
static void lan_sock_close(int s) { closesocket((SOCKET)s); }
#else
static int lan_server = -1;
static int lan_peers[64];
static int lan_peer_count = 0;
static volatile int lan_running = 0;
static pthread_mutex_t lan_cs = PTHREAD_MUTEX_INITIALIZER;
static void lan_init_net(void) {}
static void lan_close_socket(int s) { close(s); }
static void lan_sock_close(int s) { shutdown(s, SHUT_RDWR); close(s); }
#endif
#ifdef _WIN32
typedef SOCKET lan_sock_t;
#define LAN_INVALID INVALID_SOCKET
#else
typedef int lan_sock_t;
#define LAN_INVALID (-1)
#endif
static void lan_lock(void) {
#ifdef _WIN32
    lan_init_net(); EnterCriticalSection(&lan_cs);
#else
    pthread_mutex_lock(&lan_cs);
#endif
}
static void lan_unlock(void) {
#ifdef _WIN32
    LeaveCriticalSection(&lan_cs);
#else
    pthread_mutex_unlock(&lan_cs);
#endif
}
static int lan_send_frame(lan_sock_t s, const char* msg) {
    uint32_t n = (uint32_t)strlen(msg);
    uint32_t be = htonl(n);
    if (send(s, (const char*)&be, 4, 0) != 4) return 0;
    uint32_t sent = 0;
    while (sent < n) {
        int r = send(s, msg + sent, (int)(n - sent), 0);
        if (r <= 0) return 0;
        sent += (uint32_t)r;
    }
    return 1;
}
#ifdef _WIN32
static DWORD WINAPI lan_accept_loop(LPVOID unused) {
    (void)unused;
    while (lan_running) {
        fd_set fds; FD_ZERO(&fds); FD_SET(lan_server, &fds);
        struct timeval tv = {0, 100000};
        if (select(0, &fds, NULL, NULL, &tv) > 0) {
            SOCKET c = accept(lan_server, NULL, NULL);
            if (c != INVALID_SOCKET) {
                lan_lock();
                if (lan_peer_count < 64) lan_peers[lan_peer_count++] = c; else closesocket(c);
                int count = lan_peer_count;
                lan_unlock();
                if (count > 0) printf("[LAN] Player connected (%d online)\n", count);
            }
        }
    }
    return 0;
}
#else
static void* lan_accept_loop(void* unused) {
    (void)unused;
    while (lan_running) {
        fd_set fds; FD_ZERO(&fds); FD_SET(lan_server, &fds);
        struct timeval tv = {0, 100000};
        if (select(lan_server + 1, &fds, NULL, NULL, &tv) > 0) {
            int c = accept(lan_server, NULL, NULL);
            if (c >= 0) {
                lan_lock();
                if (lan_peer_count < 64) lan_peers[lan_peer_count++] = c; else close(c);
                int count = lan_peer_count;
                lan_unlock();
                if (count > 0) printf("[LAN] Player connected (%d online)\n", count);
            }
        }
    }
    return NULL;
}
#endif
bool vsp_lan_open(int64_t port) {
    lan_init_net();
    if (port < 1 || port > 65535) port = 7777;
    lan_server = socket(AF_INET, SOCK_STREAM, 0);
    if (lan_server == LAN_INVALID) return false;
    int yes = 1;
    setsockopt(lan_server, SOL_SOCKET, SO_REUSEADDR, (const char*)&yes, sizeof yes);
    struct sockaddr_in addr; memset(&addr, 0, sizeof addr);
    addr.sin_family = AF_INET; addr.sin_addr.s_addr = htonl(INADDR_ANY); addr.sin_port = htons((uint16_t)port);
    if (bind(lan_server, (struct sockaddr*)&addr, sizeof addr) != 0) { lan_sock_close((int)lan_server); lan_server = LAN_INVALID; return false; }
    if (listen(lan_server, 16) != 0) { lan_sock_close((int)lan_server); lan_server = LAN_INVALID; return false; }
#ifdef _WIN32
    lan_peer_count = 0;
    lan_running = 1;
    CreateThread(NULL, 0, lan_accept_loop, NULL, 0, NULL);
    printf("[LAN] Open on port %lld. Friends can join at:\n", (long long)port);
    char host[256]; gethostname(host, sizeof host);
    struct addrinfo hints, *res = NULL; memset(&hints, 0, sizeof hints); hints.ai_family = AF_INET; hints.ai_socktype = SOCK_STREAM;
    if (getaddrinfo(host, NULL, &hints, &res) == 0) {
        for (struct addrinfo* p = res; p; p = p->ai_next) {
            struct sockaddr_in* in = (struct sockaddr_in*)p->ai_addr;
            char ip[64]; if (inet_ntop(AF_INET, &in->sin_addr, ip, sizeof ip)) printf("      %s:%lld\n", ip, (long long)port);
        }
        freeaddrinfo(res);
    }
#else
    lan_peer_count = 0;
    lan_running = 1;
    pthread_t th; pthread_create(&th, NULL, lan_accept_loop, NULL); pthread_detach(th);
    printf("[LAN] Open on port %lld. Friends can join at <this-computer-ip>:%lld\n", (long long)port, (long long)port);
#endif
    fflush(stdout);
    return true;
}
bool vsp_lan_join(const char* host, int64_t port) {
    lan_init_net();
    if (!host || !*host) host = "127.0.0.1";
    if (port < 1 || port > 65535) port = 7777;
    struct addrinfo hints, *res = NULL; memset(&hints, 0, sizeof hints);
    hints.ai_family = AF_INET; hints.ai_socktype = SOCK_STREAM;
    char ps[16]; snprintf(ps, sizeof ps, "%lld", (long long)port);
    if (getaddrinfo(host, ps, &hints, &res) != 0) return false;
    lan_sock_t s = LAN_INVALID;
    for (struct addrinfo* p = res; p && s == LAN_INVALID; p = p->ai_next) {
        s = socket(p->ai_family, p->ai_socktype, p->ai_protocol);
        if (s == LAN_INVALID) continue;
        if (connect(s, p->ai_addr, (int)p->ai_addrlen) != 0) { lan_sock_close((int)s); s = LAN_INVALID; }
    }
    freeaddrinfo(res);
    if (s == LAN_INVALID) return false;
    lan_lock();
    if (lan_peer_count < 64) lan_peers[lan_peer_count++] = s; else { lan_unlock(); lan_sock_close((int)s); return false; }
    lan_unlock();
    printf("[LAN] Connected to %s:%lld\n", host, (long long)port); fflush(stdout);
    return true;
}
int64_t vsp_lan_send(const char* msg) {
    if (!msg) return 0;
    lan_lock();
    int sent = 0;
    for (int i = 0; i < lan_peer_count; i++) {
        if (lan_send_frame(lan_peers[i], msg)) sent++;
        else {
            lan_sock_close((int)lan_peers[i]);
            lan_peers[i] = lan_peers[--lan_peer_count];
            i--;
        }
    }
    lan_unlock();
    return sent;
}
static int lan_recv_exact(lan_sock_t s, char* buf, uint32_t n) {
    uint32_t got = 0;
    while (got < n) {
        int r = recv(s, buf + got, (int)(n - got), 0);
        if (r <= 0) return 0;
        got += (uint32_t)r;
    }
    return 1;
}
const char* vsp_lan_recv(void) {
    if (lan_peer_count <= 0) return vsp_dup("");
    lan_lock();
    const char* latest = vsp_dup("");
    for (int i = 0; i < lan_peer_count; i++) {
        for (;;) {
            fd_set fds; FD_ZERO(&fds); FD_SET(lan_peers[i], &fds);
            struct timeval tv = {0, 0};
#ifdef _WIN32
            int ready = select(0, &fds, NULL, NULL, &tv);
#else
            int ready = select(lan_peers[i] + 1, &fds, NULL, NULL, &tv);
#endif
            if (ready <= 0) break;
            uint32_t be = 0;
            if (!lan_recv_exact(lan_peers[i], (char*)&be, 4)) {
                lan_sock_close((int)lan_peers[i]);
                lan_peers[i] = lan_peers[--lan_peer_count]; i--; break;
            }
            uint32_t n = ntohl(be);
            if (n > 4 * 1024 * 1024) { lan_sock_close((int)lan_peers[i]); lan_peers[i] = lan_peers[--lan_peer_count]; i--; break; }
            char* buf = (char*)malloc(n + 1);
            if (!lan_recv_exact(lan_peers[i], buf, n)) { free(buf); lan_sock_close((int)lan_peers[i]); lan_peers[i] = lan_peers[--lan_peer_count]; i--; break; }
            buf[n] = 0; latest = buf;
        }
    }
    lan_unlock();
    return latest;
}
int64_t vsp_lan_clients(void) { lan_lock(); int c = lan_peer_count; lan_unlock(); return c; }
void vsp_lan_close(void) {
    lan_lock();
    lan_running = 0;
    for (int i = 0; i < lan_peer_count; i++) lan_sock_close((int)lan_peers[i]);
    lan_peer_count = 0;
    if (lan_server != LAN_INVALID) { lan_sock_close((int)lan_server); lan_server = LAN_INVALID; }
    lan_unlock();
}
