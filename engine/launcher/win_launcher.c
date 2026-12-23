/*
 * Vesper Engine Windows launcher.
 * Finds the bundled Java runtime and the Engine jar, then starts the Kotlin desktop Studio.
 * Build: x86_64-w64-mingw32-gcc -O2 -mwindows -municode -o vesper-engine.exe win_launcher.c
 */
#define UNICODE
#define _UNICODE
#define _WIN32_WINNT 0x0601
#include <windows.h>
#include <wchar.h>

#define MAXBUF 32768

static int file_exists(const wchar_t *p) {
    DWORD a = GetFileAttributesW(p);
    return a != INVALID_FILE_ATTRIBUTES && !(a & FILE_ATTRIBUTE_DIRECTORY);
}

static void dir_of(const wchar_t *path, wchar_t *out, size_t n) {
    wcsncpy(out, path, n - 1);
    out[n - 1] = 0;
    wchar_t *slash = wcsrchr(out, L'\\');
    if (slash) *slash = 0;
}

static void join_path(wchar_t *out, size_t n, const wchar_t *dir, const wchar_t *rel) {
    _snwprintf(out, n, L"%ls\\%ls", dir, rel);
    out[n - 1] = 0;
}

/* Skip argv[0] in the raw command line (handles quotes). */
static const wchar_t *skip_program(const wchar_t *raw) {
    const wchar_t *p = raw;
    while (*p == L' ' || *p == L'\t') p++;
    if (*p == L'"') {
        p++;
        while (*p && *p != L'"') p++;
        if (*p == L'"') p++;
    } else {
        while (*p && *p != L' ' && *p != L'\t') p++;
    }
    return p;
}

int WINAPI wWinMain(HINSTANCE hInst, HINSTANCE hPrev, PWSTR lpCmd, int nShow) {
    (void)hInst; (void)hPrev; (void)lpCmd; (void)nShow;

    wchar_t exePath[MAX_PATH];
    if (!GetModuleFileNameW(NULL, exePath, MAX_PATH)) {
        MessageBoxW(NULL, L"Vesper Engine could not find its own location.", L"Vesper Engine", MB_ICONERROR);
        return 1;
    }
    wchar_t exeDir[MAX_PATH];
    dir_of(exePath, exeDir, MAX_PATH);

    /* 1. Find the Engine jar. */
    const wchar_t *jarRels[] = {
        L"app\\vesper-engine.jar",
        L"vesper-engine.jar",
        L"..\\app\\vesper-engine.jar",
        L"..\\engine\\vesper-engine.jar",
        NULL
    };
    wchar_t jarPath[MAX_PATH] = L"";
    for (int i = 0; jarRels[i]; i++) {
        wchar_t cand[MAX_PATH];
        join_path(cand, MAX_PATH, exeDir, jarRels[i]);
        if (file_exists(cand)) { wcscpy(jarPath, cand); break; }
    }
    if (!jarPath[0]) {
        MessageBoxW(NULL,
            L"Vesper Engine could not find app\\vesper-engine.jar.\n\nReinstall Vesper Engine, or run it from the folder that contains vesper-engine.exe and app\\.",
            L"Vesper Engine", MB_ICONERROR);
        return 1;
    }

    /* 2. Find Java: bundled runtime first, then JAVA_HOME, then PATH. */
    wchar_t javaPath[MAX_PATH] = L"";
    const wchar_t *javaRels[] = {
        L"runtime\\bin\\javaw.exe",
        L"..\\runtime\\bin\\javaw.exe",
        L"runtime\\bin\\java.exe",
        L"..\\runtime\\bin\\java.exe",
        NULL
    };
    for (int i = 0; javaRels[i]; i++) {
        wchar_t cand[MAX_PATH];
        join_path(cand, MAX_PATH, exeDir, javaRels[i]);
        if (file_exists(cand)) { wcscpy(javaPath, cand); break; }
    }
    if (!javaPath[0]) {
        wchar_t jh[MAX_PATH];
        if (GetEnvironmentVariableW(L"JAVA_HOME", jh, MAX_PATH) > 0) {
            wchar_t cand[MAX_PATH];
            join_path(cand, MAX_PATH, jh, L"bin\\javaw.exe");
            if (file_exists(cand)) wcscpy(javaPath, cand);
            else {
                join_path(cand, MAX_PATH, jh, L"bin\\java.exe");
                if (file_exists(cand)) wcscpy(javaPath, cand);
            }
        }
    }
    if (!javaPath[0]) {
        if (SearchPathW(NULL, L"javaw.exe", NULL, MAX_PATH, javaPath, NULL) == 0) {
            if (SearchPathW(NULL, L"java.exe", NULL, MAX_PATH, javaPath, NULL) == 0) javaPath[0] = 0;
        }
    }
    if (!javaPath[0]) {
        MessageBoxW(NULL,
            L"Vesper Engine could not find a Java runtime.\n\nReinstall Vesper Engine (it includes its own runtime), or install Java 17 or newer.",
            L"Vesper Engine", MB_ICONERROR);
        return 1;
    }

    /* 3. Let the Studio's Run/Build buttons find vesper.exe next to the launcher. */
    wchar_t vesperExe[MAX_PATH];
    if (GetEnvironmentVariableW(L"VSP_VESPER_EXE", vesperExe, MAX_PATH) == 0) {
        wchar_t cand[MAX_PATH];
        join_path(cand, MAX_PATH, exeDir, L"vesper.exe");
        if (file_exists(cand)) SetEnvironmentVariableW(L"VSP_VESPER_EXE", cand);
    }

    /* 4. Build the java command line. */
    static wchar_t cmdline[MAXBUF];
    const wchar_t *tail = skip_program(GetCommandLineW());
    _snwprintf(cmdline, MAXBUF,
        L"\"%ls\" --enable-native-access=ALL-UNNAMED -Dfile.encoding=UTF-8 -jar \"%ls\"%ls",
        javaPath, jarPath, tail);
    cmdline[MAXBUF - 1] = 0;

    STARTUPINFOW si;
    PROCESS_INFORMATION pi;
    ZeroMemory(&si, sizeof(si));
    si.cb = sizeof(si);
    ZeroMemory(&pi, sizeof(pi));
    if (!CreateProcessW(javaPath, cmdline, NULL, NULL, FALSE, 0, NULL, NULL, &si, &pi)) {
        wchar_t msg[1024];
        _snwprintf(msg, 1024, L"Vesper Engine could not start Java.\n\n%ls", cmdline);
        MessageBoxW(NULL, msg, L"Vesper Engine", MB_ICONERROR);
        return 1;
    }
    WaitForSingleObject(pi.hProcess, INFINITE);
    DWORD code = 0;
    GetExitCodeProcess(pi.hProcess, &code);
    CloseHandle(pi.hProcess);
    CloseHandle(pi.hThread);
    return (int)code;
}
