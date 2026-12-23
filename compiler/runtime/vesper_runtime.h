/* Vesper Runtime — portable native support library for AOT-compiled Vesper apps. */
#ifndef VESPER_RUNTIME_H
#define VESPER_RUNTIME_H

#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include <math.h>
#include <time.h>
#include <errno.h>
#include <ctype.h>
#include <stdarg.h>

#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <shellapi.h>
#include <winhttp.h>
#include <winsock2.h>
#include <ws2tcpip.h>
#else
#include <unistd.h>
#include <pthread.h>
#include <sys/socket.h>
#include <sys/select.h>
#include <netinet/in.h>
#include <arpa/inet.h>
#include <netdb.h>
#include <limits.h>
#endif

#ifdef __cplusplus
extern "C" {
#endif

/* ---------- memory / strings ---------- */
void* vsp_alloc(int64_t bytes);
void vsp_free(void* p);
const char* vsp_str_c(const char* s);
const char* vsp_str_i(int64_t v);
const char* vsp_str_f(double v);
const char* vsp_str_b(bool v);
const char* vsp_concat(const char* a, const char* b);
const char* vsp_concat3(const char* a, const char* b, const char* c);
int64_t vsp_strlen(const char* s);
bool vsp_streq(const char* a, const char* b);
bool vsp_strneq(const char* a, const char* b);
int vsp_strcmp(const char* a, const char* b);
const char* vsp_upper(const char* s);
const char* vsp_lower(const char* s);
const char* vsp_trim(const char* s);
const char* vsp_substr(const char* s, int64_t start, int64_t len);
bool vsp_contains(const char* s, const char* needle);
bool vsp_startswith(const char* s, const char* prefix);
bool vsp_endswith(const char* s, const char* suffix);
int64_t vsp_indexof(const char* s, const char* needle);
const char* vsp_urldecode(const char* s);
const char* vsp_listdir(const char* path);
const char* vsp_replace(const char* s, const char* from, const char* to);
const char* vsp_urlencode(const char* s);
const char* vsp_striptags(const char* html);
int64_t vsp_parse_i(const char* s);
double vsp_parse_f(const char* s);
const char* vsp_chr(int64_t code);
int64_t vsp_ord(const char* s);

/* ---------- console / process ---------- */
void vsp_print_i(int64_t v);
void vsp_print_f(double v);
void vsp_print_b(bool v);
void vsp_print_s(const char* s);
void vsp_eprint_s(const char* s);
const char* vsp_readline(const char* prompt);
void vsp_exit(int64_t code);
void vsp_sleep_ms(int64_t ms);
double vsp_time(void);
int64_t vsp_clock_ms(void);
double vsp_random(void);
int64_t vsp_randomint(int64_t lo, int64_t hi);
const char* vsp_appdir(void);
const char* vsp_cwd(void);
const char* vsp_env(const char* name);
int64_t vsp_shell(const char* cmd);
const char* vsp_shelloutput(const char* cmd);

/* ---------- files / network ---------- */
const char* vsp_readfile(const char* path);
bool vsp_writefile(const char* path, const char* data);
bool vsp_appendfile(const char* path, const char* data);
bool vsp_fileexists(const char* path);
bool vsp_deletefile(const char* path);
const char* vsp_http_request(const char* method, const char* url, const char* headers, const char* body);
const char* vsp_httpget(const char* url);
const char* vsp_httppost(const char* url, const char* body, const char* content_type);
const char* vsp_downloadfile(const char* url, const char* savepath);
void vsp_runtime_init(int argc, char** argv);
bool vsp_headless(int argc, char** argv);
int64_t vsp_argc(void);
const char* vsp_argv(int64_t index);
bool vsp_openurl(const char* url);

/* ---------- JSON ---------- */
const char* vsp_json_get(const char* json, const char* path);
const char* vsp_json_str(const char* json, const char* path);
int64_t vsp_json_int(const char* json, const char* path);
double vsp_json_float(const char* json, const char* path);
bool vsp_json_bool(const char* json, const char* path);
int64_t vsp_json_array_len(const char* json, const char* path);
const char* vsp_json_array_get(const char* raw_array, int64_t index);
const char* vsp_json_escape(const char* s);

/* ---------- crypto ---------- */
const char* vsp_sha256(const char* data);
const char* vsp_sha512(const char* data);
const char* vsp_hmac_sha256(const char* key, const char* data);
const char* vsp_pbkdf2(const char* password, const char* salt, int64_t iterations);
const char* vsp_base64_encode(const char* data);
const char* vsp_base64_decode(const char* data);
const char* vsp_randomhex(int64_t bytes);
const char* vsp_uuid(void);
const char* vsp_hex(int64_t v);
const char* vsp_bin(int64_t v);

/* ---------- tasks / threads ---------- */
typedef struct VspTask VspTask;
VspTask* vsp_task_new(void);
void vsp_task_start(VspTask* t, void* (*fn)(void*), void* arg);
int64_t vsp_await_i(VspTask* t);
double vsp_await_f(VspTask* t);
bool vsp_await_b(VspTask* t);
const char* vsp_await_s(VspTask* t);
void vsp_await_void(VspTask* t);
void vsp_task_set_i(VspTask* t, int64_t v);
void vsp_task_set_f(VspTask* t, double v);
void vsp_task_set_p(VspTask* t, void* v);
void* vsp_mutex_new(void);
void vsp_lock(void* m);
void vsp_unlock(void* m);

/* ---------- media ---------- */
bool vsp_playmedia(const char* src, int64_t kind);

/* ---------- LAN multiplayer ---------- */
bool vsp_lan_open(int64_t port);
bool vsp_lan_join(const char* host, int64_t port);
int64_t vsp_lan_send(const char* msg);
const char* vsp_lan_recv(void);
int64_t vsp_lan_clients(void);
void vsp_lan_close(void);

/* ---------- dynamic lists (string specialization) ---------- */
typedef struct VspListStr VspListStr;
struct VspListStr { const char** data; int64_t len; int64_t cap; };
VspListStr* vsp_list_str_new(void);
void vsp_list_str_push(VspListStr* l, const char* v);
const char* vsp_list_str_pop(VspListStr* l);
const char* vsp_list_str_get(VspListStr* l, int64_t i);
void vsp_list_str_set(VspListStr* l, int64_t i, const char* v);
int64_t vsp_list_str_len(VspListStr* l);
void vsp_list_str_clear(VspListStr* l);
VspListStr* vsp_split(const char* s, const char* sep);
const char* vsp_join_str(VspListStr* l, const char* sep);

/* ---------- UI (native Win32; text fallback elsewhere) ---------- */
typedef struct VspWidget VspWidget;
void vsp_set_ui(bool on);
void vsp_set_game(bool on);
void vsp_set_fullscreen_key(int64_t key, bool on);
VspWidget* vsp_ui_window(const char* title, int64_t w, int64_t h);
VspWidget* vsp_ui_frame(int64_t x, int64_t y, int64_t w, int64_t h, const char* color);
VspWidget* vsp_ui_label(const char* text, int64_t x, int64_t y, int64_t size, const char* color, int64_t w, int64_t h);
VspWidget* vsp_ui_button(const char* text, int64_t x, int64_t y, int64_t w, int64_t h, void* cb, const char* color, const char* textcolor);
VspWidget* vsp_ui_input(const char* placeholder, int64_t x, int64_t y, int64_t w, int64_t h, const char* value);
VspWidget* vsp_ui_textbox(const char* text, int64_t x, int64_t y, int64_t w, int64_t h, bool readonly);
void vsp_ui_begin_column(int64_t x, int64_t y, int64_t w, int64_t item_h, int64_t gap);
void vsp_ui_begin_row(int64_t x, int64_t y, int64_t item_w, int64_t item_h, int64_t gap);
void vsp_ui_end_layout(void);
void vsp_ui_onclick(VspWidget* w, void* cb);
const char* vsp_ui_inputvalue(VspWidget* w);
void vsp_ui_settext(VspWidget* w, const char* text);
void vsp_ui_setcolor(VspWidget* w, const char* color);
void vsp_ui_show(VspWidget* w, bool show);
void vsp_ui_settitle(const char* title);
void vsp_ui_close(void);
bool vsp_ui_has_window(void);
int vsp_ui_run(void);

/* ---------- 2D/3D game canvas ---------- */
void vsp_gfx_loop(void* update_fn);
void vsp_gfx_clear(const char* color);
void vsp_gfx_rect(double x, double y, double w, double h, const char* color);
void vsp_gfx_circle(double x, double y, double r, const char* color);
void vsp_gfx_line(double x1, double y1, double x2, double y2, double width, const char* color);
void vsp_gfx_poly(double x1, double y1, double x2, double y2, double x3, double y3, const char* color);
void vsp_gfx_text(const char* text, double x, double y, double size, const char* color);
bool vsp_gfx_key(int64_t key);
bool vsp_gfx_mouse_down(void);
double vsp_gfx_mouse_x(void);
double vsp_gfx_mouse_y(void);
int64_t vsp_gfx_width(void);
int64_t vsp_gfx_height(void);
void vsp_gfx_set_title(const char* title);
void vsp_gfx_quit(void);

/* ---------- HTTP server (used by Vesper Engine, built in Vesper) ---------- */
void vsp_http_serve(int64_t port, const char* (*handler)(const char* request));

#ifdef __cplusplus
}
#endif
#endif
