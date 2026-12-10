/* Smoke test for the version.dll proxy: imports version.dll the way Grimoire.exe does (the same three
 * functions) and prints kernel32.dll's file version. Build:
 *   i686-w64-mingw32-gcc -O2 -o proxy_smoke.exe tools/test/proxy_smoke.c -lversion
 * Run it from a folder holding the proxy's version.dll, under Wine with WINEDLLOVERRIDES="version=n,b";
 * `mods\loader.log` must appear there and the version must match a run without the proxy. */
#include <windows.h>
#include <stdio.h>
#include <stdlib.h>

int main(void) {
    char path[MAX_PATH];
    GetSystemDirectoryA(path, MAX_PATH);
    lstrcatA(path, "\\kernel32.dll");
    DWORD handle = 0, size = GetFileVersionInfoSizeA(path, &handle);
    if (!size) { printf("size failed\n"); return 1; }
    void *buf = malloc(size);
    if (!GetFileVersionInfoA(path, 0, size, buf)) { printf("info failed\n"); return 1; }
    VS_FIXEDFILEINFO *fi; UINT len;
    if (!VerQueryValueA(buf, "\\", (void **)&fi, &len)) { printf("query failed\n"); return 1; }
    printf("size=%lu version=%lu.%lu.%lu.%lu\n", size, HIWORD(fi->dwFileVersionMS), LOWORD(fi->dwFileVersionMS),
           HIWORD(fi->dwFileVersionLS), LOWORD(fi->dwFileVersionLS));
    return 0;
}
