/* Vesper Runtime — HTTP client and media helpers. */
#include "vesper_runtime.h"

#ifdef _WIN32
#include <direct.h>
static wchar_t* vsp_widen(const char* s) {
    if (!s) s = "";
    int n = MultiByteToWideChar(CP_UTF8, 0, s, -1, NULL, 0);
    if (n <= 0) n = 1;
    wchar_t* w = (wchar_t*)calloc((size_t)n + 1, sizeof(wchar_t));
    MultiByteToWideChar(CP_UTF8, 0, s, -1, w, n);
    return w;
}
static const char* vsp_http_request_impl(const char* method, const char* url, const char* headers, const char* body, size_t* out_len) {
    if (!url) return NULL;
    wchar_t* wurl = vsp_widen(url);
    URL_COMPONENTS uc; memset(&uc, 0, sizeof uc); uc.dwStructSize = sizeof uc;
    wchar_t host[512], path[4096]; host[0] = 0; path[0] = 0;
    uc.lpszHostName = host; uc.dwHostNameLength = 512;
    uc.lpszUrlPath = path; uc.dwUrlPathLength = 4096;
    uc.lpszExtraInfo = NULL; uc.dwExtraInfoLength = 0;
    if (!WinHttpCrackUrl(wurl, 0, 0, &uc)) { free(wurl); return NULL; }
    HINTERNET session = WinHttpOpen(L"Vesper/0.1", WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_NO_PROXY_NAME, WINHTTP_NO_PROXY_BYPASS, 0);
    if (!session) session = WinHttpOpen(L"Vesper/0.1", WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_NO_PROXY_NAME, WINHTTP_NO_PROXY_BYPASS, 0);
    if (!session) { free(wurl); return NULL; }
    WinHttpSetTimeouts(session, 10000, 15000, 30000, 60000);
    HINTERNET conn = WinHttpConnect(session, host, uc.nPort, 0);
    if (!conn) { WinHttpCloseHandle(session); free(wurl); return NULL; }
    wchar_t* wmethod = vsp_widen(method ? method : "GET");
    DWORD flags = (uc.nScheme == INTERNET_SCHEME_HTTPS) ? WINHTTP_FLAG_SECURE : 0;
    HINTERNET req = WinHttpOpenRequest(conn, wmethod, path, NULL, WINHTTP_NO_REFERER, WINHTTP_DEFAULT_ACCEPT_TYPES, flags);
    if (!req) { free(wmethod); WinHttpCloseHandle(conn); WinHttpCloseHandle(session); free(wurl); return NULL; }
    if (headers && *headers) {
        wchar_t* wh = vsp_widen(headers);
        WinHttpAddRequestHeaders(req, wh, (DWORD)-1L, WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE);
        free(wh);
    }
    DWORD blen = body ? (DWORD)strlen(body) : 0;
    BOOL ok = WinHttpSendRequest(req, WINHTTP_NO_ADDITIONAL_HEADERS, 0, (LPVOID)(body ? body : ""), blen, blen, 0);
    if (ok) ok = WinHttpReceiveResponse(req, NULL);
    char* out = NULL;
    if (ok) {
        size_t cap = 4096, len = 0;
        out = (char*)malloc(cap);
        for (;;) {
            DWORD avail = 0;
            if (!WinHttpQueryDataAvailable(req, &avail)) break;
            if (avail == 0) break;
            if (len + avail + 1 > cap) { while (len + avail + 1 > cap) cap *= 2; out = (char*)realloc(out, cap); }
            DWORD got = 0;
            if (!WinHttpReadData(req, out + len, avail, &got) || got == 0) break;
            len += got;
        }
        out[len] = 0;
        if (out_len) *out_len = len;
    }
    WinHttpCloseHandle(req); WinHttpCloseHandle(conn); WinHttpCloseHandle(session);
    free(wmethod); free(wurl);
    return out;
}
#else
static const char* vsp_shell_single_quote(const char* s) {
    if (!s) s = "";
    size_t n = strlen(s);
    char* out = (char*)malloc(n * 4 + 3);
    char* w = out; *w++ = '\'';
    for (const char* p = s; *p; p++) { if (*p == '\'') { memcpy(w, "'\\''", 4); w += 4; } else *w++ = *p; }
    *w++ = '\''; *w = 0; return out;
}
static const char* vsp_http_request_impl(const char* method, const char* url, const char* headers, const char* body, size_t* out_len) {
    if (!url) return NULL;
    char tmpbody[] = "/tmp/vesper_body_XXXXXX";
    int fd = mkstemp(tmpbody);
    if (fd < 0) return NULL;
    if (body) { size_t n = strlen(body); ssize_t r = write(fd, body, n); (void)r; }
    close(fd);
    char tmpout[] = "/tmp/vesper_out_XXXXXX";
    int ofd = mkstemp(tmpout); if (ofd >= 0) close(ofd);
    const char* qurl = vsp_shell_single_quote(url);
    const char* qmeth = vsp_shell_single_quote(method ? method : "GET");
    char cmd[32768];
    snprintf(cmd, sizeof cmd, "curl -sS -L -m 60 -X %s", qmeth);
    size_t used = strlen(cmd);
    if (headers && *headers) {
        char* hcopy = vsp_str_c(headers);
        char* dup = (char*)malloc(strlen(hcopy) + 1); strcpy(dup, hcopy);
        char* line = dup;
        while (line && *line) {
            char* nl = strchr(line, '\n');
            if (nl) *nl = 0;
            size_t ll = strlen(line);
            while (ll > 0 && (line[ll-1] == '\r' || line[ll-1] == ' ')) line[--ll] = 0;
            if (ll > 0) {
                const char* qh = vsp_shell_single_quote(line);
                used += (size_t)snprintf(cmd + used, sizeof cmd - used, " -H %s", qh);
            }
            line = nl ? nl + 1 : NULL;
        }
        free(dup);
    }
    if (body) used += (size_t)snprintf(cmd + used, sizeof cmd - used, " --data-binary @%s", tmpbody);
    snprintf(cmd + used, sizeof cmd - used, " %s -o %s", qurl, tmpout);
    int rc = system(cmd);
    remove(tmpbody);
    if (rc != 0) { remove(tmpout); return NULL; }
    FILE* f = fopen(tmpout, "rb");
    if (!f) return NULL;
    fseek(f, 0, SEEK_END); long sz = ftell(f); fseek(f, 0, SEEK_SET); if (sz < 0) sz = 0;
    char* out = (char*)malloc((size_t)sz + 1);
    size_t got = fread(out, 1, (size_t)sz, f); out[got] = 0; fclose(f);
    remove(tmpout);
    if (out_len) *out_len = got;
    return out;
}
#endif

const char* vsp_http_request(const char* method, const char* url, const char* headers, const char* body) {
    return vsp_http_request_impl(method, url, headers, body, NULL);
}
const char* vsp_httpget(const char* url) {
    const char* r = vsp_http_request_impl("GET", url, "User-Agent: Vesper/0.1\r\nAccept: */*", NULL, NULL);
    return r ? r : vsp_str_c("");
}
const char* vsp_httppost(const char* url, const char* body, const char* content_type) {
    char hdr[512];
    snprintf(hdr, sizeof hdr, "Content-Type: %s\r\nUser-Agent: Vesper/0.1\r\n", content_type && *content_type ? content_type : "application/json");
    const char* r = vsp_http_request_impl("POST", url, hdr, body ? body : "", NULL);
    return r ? r : vsp_str_c("");
}
const char* vsp_downloadfile(const char* url, const char* savepath) {
    if (!url) return vsp_str_c("");
    char derived[1024];
    if (!savepath || !*savepath) {
        const char* name = strrchr(url, '/');
        name = name ? name + 1 : "download.bin";
        if (!*name) name = "download.bin";
        const char* q = strchr(name, '?'); size_t n = q ? (size_t)(q - name) : strlen(name);
        if (n > sizeof derived - 1) n = sizeof derived - 1;
        memcpy(derived, name, n); derived[n] = 0;
        savepath = derived;
    }
    size_t len = 0;
    const char* data = vsp_http_request_impl("GET", url, "User-Agent: Vesper/0.1\r\n", NULL, &len);
    if (!data) return vsp_str_c("");
    size_t blen = len;
    FILE* f = fopen(savepath, "wb");
    if (!f) { free((void*)data); return vsp_str_c(""); }
    fwrite(data, 1, blen, f); fclose(f);
    free((void*)data);
    return vsp_str_c(savepath);
}

bool vsp_playmedia(const char* src, int64_t kind) {
    (void)kind;
    if (!src || !*src) return false;
    { const char* he = getenv("VSP_HEADLESS"); if (he && *he && strcmp(he, "0") != 0) { printf("[media] open %s\n", src); fflush(stdout); return true; } }
#ifdef _WIN32
    wchar_t* w = vsp_widen(src);
    HINSTANCE r = ShellExecuteW(NULL, L"open", w, NULL, NULL, SW_SHOWNORMAL);
    free(w);
    return ((INT_PTR)r > 32);
#elif defined(__APPLE__)
    char cmd[4096]; snprintf(cmd, sizeof cmd, "open \"%s\" >/dev/null 2>&1 &", src); return system(cmd) == 0;
#else
    char cmd[4096]; snprintf(cmd, sizeof cmd, "xdg-open \"%s\" >/dev/null 2>&1 &", src); return system(cmd) == 0;
#endif
}
