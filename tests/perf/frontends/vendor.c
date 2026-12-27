// Keep the vendor libraries and calls with library-specific types common to all drivers.
#include <stdlib.h>
#include <string.h>
#include "vendor.h"
#include "miniz.h"
#include "tweetnacl.h"
#include "quickjs.h"
#include "sqlite3.h"
#define STB_PERLIN_IMPLEMENTATION
#include "stb_perlin.h"
#include "../bench_sql.h"

void randombytes(unsigned char *x, unsigned long long n) {
    for (unsigned long long i = 0; i < n; ++i) x[i] = (unsigned char)i;
}

int perf_sha(const unsigned char *buf) {
    unsigned char hash[64];
    return crypto_hash(hash, buf, 128) ? -1 : hash[0];
}

int perf_deflate(const unsigned char *src, unsigned char *dec) {
    static unsigned char compressed[32768];
    mz_ulong clen = sizeof compressed, dlen = 16384;
    if (mz_compress(compressed, &clen, src, 16384) != MZ_OK ||
        mz_uncompress(dec, &dlen, compressed, clen) != MZ_OK ||
        dlen != 16384 || memcmp(dec, src, dlen)) return -1;
    return (int)clen;
}

float perf_noise(float x, float y, float z) {
    return stb_perlin_noise3(x, y, z, 0, 0, 0);
}

static sqlite3 *db;
static sqlite3_stmt *insert;

static int open_db(void) {
    return sqlite3_initialize() || sqlite3_open(":memory:", &db);
}

static int execute(const char *sql) {
    return sqlite3_exec(db, sql, NULL, NULL, NULL);
}

static int scalar(const char *sql) {
    sqlite3_stmt *query;
    if (sqlite3_prepare_v2(db, sql, -1, &query, NULL)) return -1;
    int result = sqlite3_step(query) == SQLITE_ROW ? sqlite3_column_int(query, 0) : -1;
    sqlite3_finalize(query);
    return result;
}

int perf_open(void) {
    return open_db() || execute("CREATE TABLE t(k INTEGER PRIMARY KEY, v INTEGER); BEGIN;") ||
           sqlite3_prepare_v2(db, "INSERT INTO t(k, v) VALUES(?, ?);", -1, &insert, NULL);
}

int perf_insert(int k, int v) {
    return sqlite3_bind_int(insert, 1, k) || sqlite3_bind_int(insert, 2, v) ||
           sqlite3_step(insert) != SQLITE_DONE || sqlite3_reset(insert);
}

int perf_total(void) {
    if (sqlite3_finalize(insert) || execute("COMMIT;")) return -1;
    sqlite3_stmt *query;
    const char *sql = "SELECT count(*), sum(v) FROM t WHERE v > 20000;";
    if (sqlite3_prepare_v2(db, sql, -1, &query, NULL)) return -1;
    int sum = -1;
    if (sqlite3_step(query) == SQLITE_ROW && sqlite3_column_int(query, 0) == 20844)
        sum = sqlite3_column_int(query, 1);
    sqlite3_finalize(query);
    perf_close();
    return sum;
}

int perf_batch(void) {
    return open_db() || execute(BENCH_SQL);
}

int perf_count(int table) {
    static const char *queries[] = {
        "SELECT COUNT(*) FROM test1;", "SELECT COUNT(*) FROM test2;", "SELECT COUNT(*) FROM test3;"
    };
    return table >= 1 && table <= 3 ? scalar(queries[table - 1]) : -1;
}

void perf_close(void) {
    sqlite3_close(db);
}

int perf_eval(void) {
    static const char src[] =
        "function fib(n){ return n < 2 ? n : fib(n - 1) + fib(n - 2); }\n"
        "fib(30);\n";
    JSRuntime *rt = JS_NewRuntime();
    if (!rt) return -1;
    JSContext *ctx = JS_NewContext(rt);
    if (!ctx) {
        JS_FreeRuntime(rt);
        return -1;
    }
    JSValue v = JS_Eval(ctx, src, sizeof src - 1, "<bench>", JS_EVAL_TYPE_GLOBAL);
    int32_t result = -1;
    if (JS_IsException(v) || JS_ToInt32(ctx, &result, v)) result = -1;
    JS_FreeValue(ctx, v);
    JS_FreeContext(ctx);
    JS_FreeRuntime(rt);
    return result;
}
