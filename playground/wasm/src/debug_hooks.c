/* Linked only into debug-wasm programs. The worker inserts enter/leave
 * around each user function and line before each statement. Keep the
 * stack and the breakpoint test inside Wasm between stops. */
__attribute__((import_module("playground"), import_name("__debug_stop")))
extern void __debug_stop(unsigned site, unsigned fp);

enum { MAX_DEPTH = 4096, MAX_SITE = 262144 };
static unsigned depth, stop_depth;
static struct { unsigned site, fp; } frames[MAX_DEPTH + 1];
static unsigned char enabled[MAX_SITE + 1];

void __badc_dbg_enter(void) {
    if (depth >= MAX_DEPTH) {
        __debug_stop(0, 0);
        return;
    }
    ++depth;
    frames[depth].site = 0;
}

void __badc_dbg_leave(void) { --depth; }

void __badc_dbg_line(unsigned site, unsigned fp) {
    frames[depth].site = site;
    frames[depth].fp = fp;
    if (depth <= stop_depth || (site <= MAX_SITE && enabled[site]))
        __debug_stop(site, fp);
}

/* Slot zero selects the deepest frame at which stepping should stop.
 * Zero depth runs freely, UINT_MAX steps into the next statement. */
unsigned __badc_dbg_arm(unsigned site, unsigned value) {
    if (site == 0) stop_depth = value;
    else if (site <= MAX_SITE) enabled[site] = value != 0;
    return MAX_SITE;
}

unsigned __badc_dbg_frame(unsigned n, unsigned fp) {
    if (n == 0) return depth;
    if (n > depth || n > MAX_DEPTH) return 0;
    return fp ? frames[n].fp : frames[n].site;
}
