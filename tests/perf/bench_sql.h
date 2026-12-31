// The full benchmark batch. sqlite3_exec runs the semicolon-separated
// statements in order; the `--` section markers are SQL line comments.
static const char *BENCH_SQL =
    "CREATE TABLE test1(a INTEGER PRIMARY KEY, b TEXT, c REAL, d INTEGER);\n"
    "BEGIN;\n"
    "WITH RECURSIVE cnt(x) AS (VALUES(1) UNION ALL SELECT x+1 FROM cnt WHERE x<100000)\n"
    "INSERT INTO test1 SELECT x, 'text_value_' || x, x * 1.5, x % 1000 FROM cnt;\n"
    "COMMIT;\n"

    "SELECT COUNT(*), SUM(c), AVG(c), MIN(c), MAX(c) FROM test1;\n"
    "SELECT d, COUNT(*), AVG(c) FROM test1 GROUP BY d ORDER BY COUNT(*) DESC LIMIT 20;\n"
    "SELECT d, SUM(c), AVG(a) FROM test1 GROUP BY d HAVING SUM(c) > 10000;\n"

    "SELECT a, b, c FROM test1 ORDER BY c DESC LIMIT 100;\n"
    "SELECT a, b, c FROM test1 ORDER BY b LIMIT 100;\n"
    "SELECT a, b FROM test1 ORDER BY c ASC, a DESC LIMIT 100;\n"

    "CREATE INDEX idx_test1_b ON test1(b);\n"
    "CREATE INDEX idx_test1_c ON test1(c);\n"
    "CREATE INDEX idx_test1_d ON test1(d);\n"
    "SELECT COUNT(*) FROM test1 WHERE b LIKE 'text_value_5%';\n"
    "SELECT * FROM test1 WHERE c BETWEEN 1000.0 AND 2000.0 LIMIT 10;\n"
    "SELECT * FROM test1 WHERE d = 500;\n"

    "CREATE TABLE test2 AS SELECT a, 'copy_' || b as b2, c * 2 as c2 FROM test1 WHERE a % 10 = 0;\n"
    "SELECT COUNT(*) FROM test1 INNER JOIN test2 ON test1.a = test2.a;\n"
    "SELECT t1.a, t1.b, t2.b2 FROM test1 t1 JOIN test2 t2 ON t1.a = t2.a WHERE t1.c > 50000 LIMIT 20;\n"

    "SELECT COUNT(*) FROM test1 WHERE a IN (SELECT a FROM test2);\n"
    "SELECT * FROM test1 WHERE c > (SELECT AVG(c2) FROM test2) LIMIT 10;\n"
    "SELECT a, b, c FROM test1 WHERE a NOT IN (SELECT a FROM test2) AND d < 100 LIMIT 10;\n"

    "BEGIN;\n"
    "UPDATE test1 SET c = c * 2 WHERE a % 3 = 0;\n"
    "COMMIT;\n"
    "BEGIN;\n"
    "UPDATE test1 SET b = 'updated_' || b WHERE d < 50;\n"
    "COMMIT;\n"
    "BEGIN;\n"
    "DELETE FROM test1 WHERE a % 7 = 0;\n"
    "COMMIT;\n"

    "SELECT d % 100 as bucket, COUNT(*), SUM(c), AVG(c), MIN(a), MAX(a)\n"
    "FROM test1 GROUP BY d % 100 ORDER BY SUM(c) DESC LIMIT 20;\n"

    "CREATE TABLE test3(id INTEGER PRIMARY KEY, val TEXT, num REAL);\n"
    "BEGIN;\n"
    "WITH RECURSIVE cnt(x) AS (VALUES(1) UNION ALL SELECT x+1 FROM cnt WHERE x<50000)\n"
    "INSERT INTO test3 SELECT x, hex(randomblob(8)), (x * 7 % 1000) * 0.01 FROM cnt;\n"
    "COMMIT;\n"
    "SELECT t1.a, t3.val FROM test1 t1 JOIN test3 t3 ON (t1.a % 50000 + 1) = t3.id LIMIT 100;\n"
    "SELECT num, COUNT(*) FROM test3 GROUP BY CAST(num * 10 AS INTEGER) ORDER BY COUNT(*) DESC LIMIT 20;\n";
