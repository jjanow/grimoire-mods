/* postflood.exe N: posts N WM_MOUSEMOVE messages (a circle over the main menu, game pixels) and then one at
 * (512, 700) to every thread of Grimoire.exe with PostThreadMessageA, as the game's window procedure forwards a
 * fast mouse's moves to the game thread (s23, game-fixes `mouse_moves`). Run in the game's prefix while it runs:
 *   i686-w64-mingw32-gcc -O2 -o postflood.exe postflood.c
 *   WINEPREFIX=$GRIM_TEST_DIR/compat/pfx ".../Proton Hotfix/files/bin/wine" postflood.exe 3000
 * Threads without a message queue refuse the post; the window thread drops thread messages. */
#include <windows.h>
#include <tlhelp32.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int main(int argc, char **argv) {
    int n = argc > 1 ? atoi(argv[1]) : 1000;
    DWORD pid = 0;
    HANDLE s = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
    PROCESSENTRY32 pe = {sizeof pe};
    for (BOOL ok = Process32First(s, &pe); ok; ok = Process32Next(s, &pe))
        if (!_stricmp(pe.szExeFile, "Grimoire.exe")) pid = pe.th32ProcessID;
    CloseHandle(s);
    if (!pid) { printf("Grimoire.exe not running\n"); return 1; }
    s = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
    THREADENTRY32 te = {sizeof te};
    for (BOOL ok = Thread32First(s, &te); ok; ok = Thread32Next(s, &te)) {
        if (te.th32OwnerProcessID != pid) continue;
        int sent = 0;
        for (int i = 0; i < n; i++) {
            double a = i / 400.0 * 6.2831853;
            int x = 512 + (int)(260 * cos(a)), y = 384 + (int)(200 * sin(a));
            if (PostThreadMessageA(te.th32ThreadID, WM_MOUSEMOVE, 0, MAKELPARAM(x, y))) sent++;
            else break;
        }
        if (sent) PostThreadMessageA(te.th32ThreadID, WM_MOUSEMOVE, 0, MAKELPARAM(512, 700));
        printf("thread %lu: %d posted\n", te.th32ThreadID, sent);
    }
    CloseHandle(s);
    return 0;
}
