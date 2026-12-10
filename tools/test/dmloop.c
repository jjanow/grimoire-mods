/* dmloop (s44): replays Grimoire's DirectMusic track changes (0x609A40 / 0x490940 / 0x490BB0 / 0x490D70: loader
 * ClearCache + GetObject from memory, Stop, PlaySegment with a segment state the game never releases, GUID_Unload +
 * Release of the old segment) with music-fix's Wine additions, in a loop, without the game.
 * usage: dmloop.exe MIDIDIR CHANGES SEED MODE [LOGFILE]   (MIDIDIR: the game's MID entries as 02.mid..42.mid,
 * extracted into a scratch folder, never the repo; run it with dmloop_run.sh / dmloop_cmp.sh)
 *   MODE 0: no instrument download (the game alone)
 *        1: music-fix s25-s43 (SetParam(GUID_DownloadToAudioPath) before every play, drum kit once)
 *        2: music-fix s44 (programs read from the MIDI file, each instrument downloaded once from an own collection)
 *        3: 2 + the game's segment states released after Stop (experiment; no memory difference)
 * Build: i686-w64-mingw32-gcc -O1 -g -o dmloop.exe dmloop.c -lole32 -luuid */
#define COBJMACROS
#define INITGUID
#include <windows.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <dmusici.h>

static IDirectMusicPerformance8 *perf;
static IDirectMusicLoader8 *loader;
static int mode;

struct slot { IDirectMusicSegment8 *seg; IDirectMusicSegmentState *state; int st; };
static struct slot slots[64];
static int cur = -1;
static char *mids[64]; static DWORD midlen[64]; static int nmid;

static void load_mids(const char *dir)
{
    char path[MAX_PATH];
    for (int i = 2; i <= 42; i++) {
        snprintf(path, sizeof path, "%s\\%02d.mid", dir, i);
        FILE *f = fopen(path, "rb"); if (!f) continue;
        fseek(f, 0, SEEK_END); long n = ftell(f); fseek(f, 0, SEEK_SET);
        mids[nmid] = malloc(n); fread(mids[nmid], 1, n, f); fclose(f); midlen[nmid++] = n;
    }
    printf("loaded %d midis\n", nmid);
}

static void stop_slot(int i) /* 0x490CB0 */
{
    if (slots[i].seg && slots[i].st) {
        HRESULT hr = IDirectMusicPerformance8_Stop(perf, (IDirectMusicSegment *)slots[i].seg, NULL, 0, 0);
        if (SUCCEEDED(hr)) slots[i].st = 3;
        if (mode == 3 && slots[i].state) { IDirectMusicSegmentState_Release(slots[i].state); slots[i].state = NULL; }
        if (mode) { /* music-fix: All Notes Off */
            REFERENCE_TIME lat; DWORD bump = 50;
            IDirectMusicPerformance8_GetLatencyTime(perf, &lat);
            IDirectMusicPerformance8_GetBumperLength(perf, &bump);
            for (int ch = 0; ch < 16; ch++) for (int k = 0; k < 2; k++) {
                DMUS_MIDI_PMSG *m;
                if (FAILED(IDirectMusicPerformance8_AllocPMsg(perf, sizeof(*m), (DMUS_PMSG **)&m))) continue;
                m->rtTime = lat + (bump + 20) * 10000; m->dwFlags = DMUS_PMSGF_REFTIME | DMUS_PMSGF_TOOL_IMMEDIATE;
                m->dwPChannel = ch; m->dwType = DMUS_PMSGT_MIDI; m->bStatus = 0xB0; m->bByte1 = k ? 0x7B : 0x40; m->bByte2 = 0;
                if (FAILED(IDirectMusicPerformance8_SendPMsg(perf, (DMUS_PMSG *)m))) IDirectMusicPerformance8_FreePMsg(perf, (DMUS_PMSG *)m);
            }
        }
    }
    cur = -1;
}

static int free_one(void) /* 0x490E60 -> 0x490D70: first used slot gets GUID_Unload and Release */
{
    for (int i = 0; i < 64; i++) if (slots[i].seg) {
        IDirectMusicSegment8_SetParam(slots[i].seg, &GUID_Unload, -1, 0, 0, (IUnknown *)perf);
        IDirectMusicSegment8_Release(slots[i].seg);
        slots[i].seg = NULL; slots[i].state = NULL; slots[i].st = 0;
        return 1;
    }
    return 0;
}

static int load_seg(int m) /* 0x490940 */
{
    int i; for (i = 0; i < 64 && slots[i].st; i++); if (i == 64) return -1;
    DMUS_OBJECTDESC d = {0};
    d.dwSize = sizeof d; d.dwValidData = DMUS_OBJ_CLASS | DMUS_OBJ_MEMORY;
    d.guidClass = CLSID_DirectMusicSegment; d.pbMemData = (BYTE *)mids[m]; d.llMemLength = midlen[m];
    IDirectMusicLoader8_ClearCache(loader, &GUID_DirectMusicAllTypes);
    IDirectMusicSegment8 *seg;
    HRESULT hr = IDirectMusicLoader8_GetObject(loader, &d, &IID_IDirectMusicSegment8, (void **)&seg);
    if (FAILED(hr)) { printf("load %d hr %#lx\n", m, hr); return -1; }
    IDirectMusicSegment8_SetParam(seg, &GUID_StandardMIDIFile, -1, 0, 0, (IUnknown *)perf);
    IDirectMusicSegment8_SetParam(seg, &GUID_Download, -1, 0, 0, (IUnknown *)perf);
    slots[i].seg = seg; slots[i].state = NULL; slots[i].st = 1;
    return i;
}

static void download_drums(void)
{
    IDirectMusicLoader8 *l; IDirectMusicCollection *c; IDirectMusicInstrument *inst;
    IDirectMusicDownloadedInstrument *dl; IDirectMusicPort *port; DWORD g, mc;
    if (FAILED(CoCreateInstance(&CLSID_DirectMusicLoader, NULL, CLSCTX_INPROC_SERVER, &IID_IDirectMusicLoader8, (void **)&l))) return;
    DMUS_OBJECTDESC d = {0};
    d.dwSize = sizeof d; d.dwValidData = DMUS_OBJ_OBJECT | DMUS_OBJ_CLASS;
    d.guidObject = GUID_DefaultGMCollection; d.guidClass = CLSID_DirectMusicCollection;
    if (FAILED(IDirectMusicLoader8_GetObject(l, &d, &IID_IDirectMusicCollection, (void **)&c))) { printf("no GM\n"); return; }
    if (FAILED(IDirectMusicCollection_GetInstrument(c, 0x80000000, &inst))) { printf("no drums\n"); return; }
    HRESULT hr = IDirectMusicPerformance8_DownloadInstrument(perf, inst, 9, &dl, NULL, 0, &port, &g, &mc);
    printf("drums hr %#lx\n", hr);
}

static int drums_done;
static IDirectMusicCollection *own_coll;
static unsigned char have[129]; /* 0..127 melodic, 128 = drum kit */
static int cur_mid = -1;
static DWORD be32(const unsigned char *p) { return p[0] << 24 | p[1] << 16 | p[2] << 8 | p[3]; }
/* program numbers used by a Standard MIDI File (bit set), drums always */
static void midi_programs(const unsigned char *d, DWORD n, unsigned char *want)
{
    DWORD o = 0;
    if (n < 14 || memcmp(d, "MThd", 4)) return;
    o = 8 + be32(d + 4);
    while (o + 8 <= n) {
        DWORD len = be32(d + o + 4), p = o + 8, end = o + 8 + len;
        if (end > n) end = n;
        if (!memcmp(d + o, "MTrk", 4)) {
            unsigned char run = 0;
            while (p < end) {
                while (p < end && (d[p] & 0x80)) p++; p++; /* delta */
                if (p >= end) break;
                unsigned char st = d[p];
                if (st & 0x80) { p++; if (st < 0xF0) run = st; } else st = run;
                if (st == 0xFF) { if (p >= end) break; p++; DWORD l = 0; while (p < end && (d[p] & 0x80)) l = l << 7 | (d[p++] & 0x7F); if (p < end) l = l << 7 | d[p++]; p += l; }
                else if (st == 0xF0 || st == 0xF7) { DWORD l = 0; while (p < end && (d[p] & 0x80)) l = l << 7 | (d[p++] & 0x7F); if (p < end) l = l << 7 | d[p++]; p += l; }
                else if ((st & 0xF0) == 0xC0 || (st & 0xF0) == 0xD0) { if ((st & 0xF0) == 0xC0 && p < end) want[d[p] & 0x7F] = 1; p += 1; }
                else if (st & 0x80) p += 2;
                else break;
            }
        }
        o = o + 8 + len;
    }
}
static void download_own(int m)
{
    if (!own_coll) {
        IDirectMusicLoader8 *l;
        if (FAILED(CoCreateInstance(&CLSID_DirectMusicLoader, NULL, CLSCTX_INPROC_SERVER, &IID_IDirectMusicLoader8, (void **)&l))) return;
        DMUS_OBJECTDESC d = {0};
        d.dwSize = sizeof d; d.dwValidData = DMUS_OBJ_OBJECT | DMUS_OBJ_CLASS;
        d.guidObject = GUID_DefaultGMCollection; d.guidClass = CLSID_DirectMusicCollection;
        if (FAILED(IDirectMusicLoader8_GetObject(l, &d, &IID_IDirectMusicCollection, (void **)&own_coll))) { printf("no GM\n"); return; }
    }
    unsigned char want[129] = {0};
    want[128] = 1; want[0] = 1;
    midi_programs((unsigned char *)mids[m], midlen[m], want);
    for (int k = 0; k < 129; k++) if (want[k] && !have[k]) {
        IDirectMusicInstrument *inst; IDirectMusicDownloadedInstrument *dl; IDirectMusicPort *port; DWORD g, mc;
        have[k] = 1;
        if (FAILED(IDirectMusicCollection_GetInstrument(own_coll, k == 128 ? 0x80000000 : k, &inst))) { printf("no patch %d\n", k); continue; }
        HRESULT hr = IDirectMusicPerformance8_DownloadInstrument(perf, inst, k == 128 ? 9 : 0, &dl, NULL, 0, &port, &g, &mc);
        if (FAILED(hr)) printf("patch %d hr %#lx\n", k, hr);
    }
}
static void play_slot(int i) /* 0x490BB0 (+ music-fix's PlaySegment detour) */
{
    if (cur != -1) stop_slot(cur);
    if (mode == 3 && slots[i].state) { IDirectMusicSegmentState_Release(slots[i].state); slots[i].state = NULL; }
    if (mode == 1) IDirectMusicSegment8_SetParam(slots[i].seg, &GUID_DownloadToAudioPath, -1, 0, 0, (IUnknown *)perf);
    if (mode == 1 && !drums_done) { drums_done = 1; download_drums(); }
    if (mode >= 2) download_own(cur_mid);
    IDirectMusicSegmentState *st = NULL;
    HRESULT hr = IDirectMusicPerformance8_PlaySegment(perf, (IDirectMusicSegment *)slots[i].seg, 0, 0, &st);
    if (FAILED(hr)) { printf("play hr %#lx\n", hr); return; }
    slots[i].state = st; slots[i].st = 2; cur = i; /* the game never releases the state */
    Sleep(200);
}

int main(int argc, char **argv)
{
    if (argc < 5) return 1;
    int changes = atoi(argv[2]); srand(atoi(argv[3])); mode = atoi(argv[4]);
    if (argc > 5) freopen(argv[5], "w", stdout);
    setvbuf(stdout, NULL, _IONBF, 0);
    load_mids(argv[1]);
    CoInitialize(NULL);
    if (FAILED(CoCreateInstance(&CLSID_DirectMusicPerformance, NULL, CLSCTX_INPROC_SERVER, &IID_IDirectMusicPerformance8, (void **)&perf))) return 2;
    IDirectMusic *dm = NULL;
    HRESULT hr = IDirectMusicPerformance8_Init(perf, &dm, NULL, NULL);
    printf("init %#lx\n", hr);
    hr = IDirectMusicPerformance8_AddPort(perf, NULL); printf("addport %#lx\n", hr);
    CoCreateInstance(&CLSID_DirectMusicLoader, NULL, CLSCTX_INPROC_SERVER, &IID_IDirectMusicLoader8, (void **)&loader);
    DWORD t0 = GetTickCount();
    for (int n = 0; n < changes; n++) {
        int m = rand() % nmid;
        /* 0x609A40: stop current (0x6099B0: Stop + free one slot), load, play */
        if (cur != -1) { stop_slot(cur); free_one(); }
        free_one(); /* 0x490E60 again inside 0x609A40, before the load */
        int i = load_seg(m); cur_mid = m;
        if (i < 0) { printf("no slot\n"); continue; }
        play_slot(i);
        /* a loop restart now and then (0x609560 -> 0x490BB0 on the same segment) */
        if (rand() % 3 == 0 && slots[i].seg) { Sleep(rand() % 300); play_slot(i); }
        Sleep(rand() % 400);
        if (n % 20 == 0) {
            printf("change %d (track %d) t=%lus\n", n, m + 2, (GetTickCount() - t0) / 1000);
        }
    }
    printf("done %d changes\n", changes);
    IDirectMusicPerformance8_CloseDown(perf);
    return 0;
}
