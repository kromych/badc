// A multi-phase in-memory SQLite workload for the perf harness: bulk
// insert, aggregation, sorting, index creation and lookup, joins,
// subqueries, update / delete, and a second populated table. The hot
// path is the bytecode engine (VDBE), the B-tree, the sorter, and the
// page cache, all serviced from the in-memory pager so the wall-clock
// reflects compiled code rather than disk I/O. Self-times via
// bench_clock.h and prints "in N ms".
//
// The statements come from a published compiler-comparison benchmark
// driven through the sqlite3 CLI shell. The shell-only directives
// (`.timer on`, `.quit`) and the leading comments are dropped here: the
// fixture drives the SQL through sqlite3_exec and times the whole batch
// itself. Phases that depend on randomblob feed only output that the
// fixture does not check, so the row-count guards below stay
// deterministic.
//
// The SQLite amalgamation is included directly so the fixture is a
// single translation unit. The harness puts demos/sqlite3 on the
// include search path and passes the feature knobs the amalgamation
// needs to parse without the headers badc does not ship.
#include <stdint.h>
#include <stdio.h>
#include "bench_clock.h"

#include "sqlite3.c"

#include "bench_sql.h"

// A single scalar query, returning the first column of the first row.
static long long scalar(sqlite3 *db, const char *sql, int *ok) {
    sqlite3_stmt *q;
    if (sqlite3_prepare_v2(db, sql, -1, &q, NULL) != SQLITE_OK) {
        *ok = 0;
        return 0;
    }
    long long v = 0;
    if (sqlite3_step(q) == SQLITE_ROW) {
        v = sqlite3_column_int64(q, 0);
    } else {
        *ok = 0;
    }
    sqlite3_finalize(q);
    return v;
}

int main(void) {
    // The harness builds with SQLITE_OMIT_AUTOINIT, so the library must
    // be initialized explicitly before the first sqlite3_open.
    if (sqlite3_initialize() != SQLITE_OK) {
        return 6;
    }
    sqlite3 *db;
    if (sqlite3_open(":memory:", &db) != SQLITE_OK) {
        return 1;
    }

    double t0 = bench_ms();

    char *err = NULL;
    if (sqlite3_exec(db, BENCH_SQL, NULL, NULL, &err) != SQLITE_OK) {
        fprintf(stderr, "sqlite_bench: exec failed: %s\n", err ? err : "?");
        return 2;
    }

    // Deterministic correctness guards. The bulk insert loads rows
    // 1..100000; the delete removes every seventh, leaving
    // 100000 - floor(100000/7) = 85715. A wrong count means the B-tree
    // or the row-update loop miscompiled, so fail rather than report a
    // fast time for work that did not happen.
    int ok = 1;
    long long after_delete = scalar(db, "SELECT COUNT(*) FROM test1;", &ok);
    long long test2_rows = scalar(db, "SELECT COUNT(*) FROM test2;", &ok);
    long long test3_rows = scalar(db, "SELECT COUNT(*) FROM test3;", &ok);

    double t1 = bench_ms();
    sqlite3_close(db);

    if (!ok || after_delete != 85715 || test2_rows != 10000 || test3_rows != 50000) {
        fprintf(stderr,
                "sqlite_bench: result check failed: test1=%lld (want 85715), "
                "test2=%lld (want 10000), test3=%lld (want 50000)\n",
                after_delete, test2_rows, test3_rows);
        return 7;
    }

    double ms = t1 - t0;
    printf("sqlite_bench test1=%lld test2=%lld test3=%lld in %.2f ms\n",
           after_delete, test2_rows, test3_rows, ms);
    return 0;
}
