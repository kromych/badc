#!/usr/bin/env node
// Model Context Protocol (MCP) server for the badc WebAssembly playground.
//
// Modes:
//   node playground/mcp_server.mjs                # stdio MCP (headless WASM)
//   node playground/mcp_server.mjs --serve 8099   # stdio MCP + live browser playground + /mcp HTTP
//   node playground/mcp_server.mjs --http 8099    # Streamable HTTP MCP (/mcp) + live browser playground
//
// Zero external dependencies; requires Node 22+ and playground/site/badc_playground.wasm.
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { extname, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { createPlaygroundMcp } from "./mcp_core.mjs";

const SITE_DIR = resolve(fileURLToPath(new URL("./site/", import.meta.url)));
const MAX_HTTP_BODY = 8 * 1024 * 1024;
const MAX_HTTP_DRAIN = 16 * 1024 * 1024;
const MIME = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".mjs": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".wasm": "application/wasm",
  ".json": "application/json; charset=utf-8",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".ico": "image/x-icon",
};

function parsePort(raw, fallback = 8099) {
  if (typeof raw === "string" && !raw.trim()) return fallback;
  const n = Number(raw);
  return Number.isInteger(n) && n >= 0 && n <= 65535 ? n : fallback;
}

function parseArgs(argv) {
  const opts = { stdio: true, httpPort: null, wasmPath: null, help: false };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--help" || a === "-h") {
      opts.help = true;
    } else if (a === "--serve") {
      const next = argv[i + 1];
      opts.httpPort = next && !next.startsWith("-") ? parsePort(argv[++i]) : 8099;
      opts.stdio = true;
    } else if (a.startsWith("--serve=")) {
      opts.httpPort = parsePort(a.slice("--serve=".length));
      opts.stdio = true;
    } else if (a === "--http") {
      const next = argv[i + 1];
      opts.httpPort = next && !next.startsWith("-") ? parsePort(argv[++i]) : 8099;
      opts.stdio = false;
    } else if (a.startsWith("--http=")) {
      opts.httpPort = parsePort(a.slice("--http=".length));
      opts.stdio = false;
    } else if (a === "--wasm" && argv[i + 1]) {
      opts.wasmPath = argv[++i];
    } else if (a.startsWith("--wasm=")) {
      opts.wasmPath = a.slice("--wasm=".length);
    }
  }
  return opts;
}

function isLoopbackHost(hostname) {
  return hostname === "127.0.0.1" || hostname === "localhost" || hostname === "::1" || hostname === "[::1]";
}

function isAllowedHostHeader(hostHeader) {
  if (!hostHeader) return true;
  if (/[\s/@?#\\]/.test(hostHeader)) return false;
  try {
    const u = new URL(`http://${hostHeader}`);
    return !u.username && !u.password && u.pathname === "/" && !u.search && !u.hash && isLoopbackHost(u.hostname);
  } catch {
    return false;
  }
}

function isAllowedOrigin(origin) {
  if (!origin) return true;
  try {
    const u = new URL(origin);
    return (
      (u.protocol === "http:" || u.protocol === "https:") &&
      !u.username &&
      !u.password &&
      isLoopbackHost(u.hostname)
    );
  } catch {
    return false;
  }
}

function readJsonBody(req) {
  return new Promise((resolveBody, rejectBody) => {
    let size = 0;
    let tooLarge = false;
    let settled = false;
    const chunks = [];
    const fail = (err) => {
      if (settled) return;
      settled = true;
      rejectBody(err);
    };
    req.on("data", (chunk) => {
      if (settled) return;
      size += chunk.length;
      if (size > MAX_HTTP_BODY) {
        tooLarge = true;
        chunks.length = 0;
        if (size > MAX_HTTP_DRAIN) {
          req.pause();
          fail(Object.assign(new Error("Request body exceeds 8 MiB limit"), { status: 413, forceClose: true }));
        }
        return;
      }
      chunks.push(chunk);
    });
    req.on("end", () => {
      if (settled) return;
      if (tooLarge) {
        fail(Object.assign(new Error("Request body exceeds 8 MiB limit"), { status: 413 }));
        return;
      }
      try {
        settled = true;
        const raw = Buffer.concat(chunks).toString("utf8");
        resolveBody(raw ? JSON.parse(raw) : {});
      } catch {
        settled = false;
        fail(Object.assign(new Error("Invalid JSON body"), { status: 400 }));
      }
    });
    req.on("error", fail);
  });
}

export async function startHttpServer(mcp, port = 0) {
  const sseClients = new Set();

  function broadcastState(payload, excludeClientId = null) {
    const data = `event: state\ndata: ${JSON.stringify(payload)}\n\n`;
    for (const client of sseClients) {
      if (excludeClientId && client.id === excludeClientId) continue;
      try {
        client.res.write(data);
      } catch {
        sseClients.delete(client);
      }
    }
    mcp.setLiveBrowserCount(sseClients.size);
  }

  const heartbeat = setInterval(() => {
    for (const client of sseClients) {
      try {
        client.res.write(": ping\n\n");
      } catch {
        sseClients.delete(client);
      }
    }
    mcp.setLiveBrowserCount(sseClients.size);
  }, 20000);
  heartbeat.unref();

  let nextClientId = 1;

  const server = createServer(async (req, res) => {
    let reqUrl;
    try {
      reqUrl = new URL(req.url || "/", "http://127.0.0.1");
    } catch {
      res.writeHead(400, { "content-type": "application/json; charset=utf-8" });
      res.end(JSON.stringify({ error: "Malformed request URL" }));
      return;
    }
    const pathname = reqUrl.pathname;
    const origin = req.headers.origin || "";

    // Streamable HTTP MCP endpoint + live browser sync bridge endpoints.
    if (pathname === "/mcp" || pathname === "/_mcp_state" || pathname === "/_mcp_events") {
      if (!isAllowedHostHeader(req.headers.host || "") || !isAllowedOrigin(origin)) {
        res.writeHead(403, { "content-type": "application/json; charset=utf-8" });
        res.end(JSON.stringify({ error: "Forbidden host or origin (loopback only)" }));
        return;
      }
      if (origin) {
        res.setHeader("access-control-allow-origin", origin);
        res.setHeader("vary", "Origin");
      }
      res.setHeader("access-control-allow-methods", "GET, POST, DELETE, OPTIONS");
      res.setHeader("access-control-allow-headers", "content-type, accept, mcp-session-id, mcp-protocol-version");
      res.setHeader("cache-control", "no-store");

      if (req.method === "OPTIONS") {
        res.writeHead(204);
        res.end();
        return;
      }

      if (pathname === "/mcp") {
        if (req.method === "POST") {
          try {
            const payload = await readJsonBody(req);
            if (Array.isArray(payload)) {
              const responses = [];
              for (const item of payload) {
                const r = await mcp.handleJsonRpc(item);
                if (r !== null) responses.push(r);
              }
              if (responses.length === 0) {
                res.writeHead(202);
                res.end();
              } else {
                res.writeHead(200, { "content-type": "application/json; charset=utf-8" });
                res.end(JSON.stringify(responses));
              }
              return;
            }
            const reply = await mcp.handleJsonRpc(payload);
            if (reply === null) {
              res.writeHead(202);
              res.end();
            } else {
              res.writeHead(200, { "content-type": "application/json; charset=utf-8" });
              res.end(JSON.stringify(reply));
            }
          } catch (err) {
            const status = err?.status || 500;
            const headers = { "content-type": "application/json; charset=utf-8" };
            if (status === 413) headers.connection = "close";
            res.writeHead(status, headers);
            res.end(
              JSON.stringify({
                jsonrpc: "2.0",
                id: null,
                error: { code: status === 400 ? -32700 : -32603, message: err?.message || "Server error" },
              }),
              () => {
                if (err?.forceClose) req.socket?.destroy();
              }
            );
          }
          return;
        }
        if (req.method === "DELETE") {
          res.writeHead(204);
          res.end();
          return;
        }
        res.writeHead(405, { "content-type": "application/json; charset=utf-8", allow: "POST, DELETE, OPTIONS" });
        res.end(JSON.stringify({ error: "Use POST /mcp with JSON-RPC 2.0 payloads." }));
        return;
      }

      if (pathname === "/_mcp_events" && req.method === "GET") {
        const clientId = reqUrl.searchParams.get("clientId") || `b_${nextClientId++}`;
        res.writeHead(200, {
          "content-type": "text/event-stream; charset=utf-8",
          "cache-control": "no-store",
          connection: "keep-alive",
        });
        const client = { id: clientId, res };
        sseClients.add(client);
        mcp.setLiveBrowserCount(sseClients.size);
        res.write(
          `event: state\ndata: ${JSON.stringify({ reason: "hello", autoRun: false, snapshot: mcp.getPublicSnapshot() })}\n\n`
        );
        req.on("close", () => {
          sseClients.delete(client);
          mcp.setLiveBrowserCount(sseClients.size);
        });
        return;
      }

      if (pathname === "/_mcp_state") {
        if (req.method === "GET") {
          res.writeHead(200, { "content-type": "application/json; charset=utf-8" });
          res.end(JSON.stringify({ ok: true, snapshot: mcp.getPublicSnapshot() }));
          return;
        }
        if (req.method === "POST") {
          try {
            const body = await readJsonBody(req);
            const applied = mcp.applyExternalState(body.state || body);
            if (!applied.ok) {
              res.writeHead(400, { "content-type": "application/json; charset=utf-8" });
              res.end(JSON.stringify(applied));
              return;
            }
            broadcastState(
              { reason: "browser_edit", autoRun: false, snapshot: mcp.getPublicSnapshot() },
              body.clientId || null
            );
            res.writeHead(200, { "content-type": "application/json; charset=utf-8" });
            res.end(JSON.stringify(applied));
          } catch (err) {
            const status = err?.status || 500;
            const headers = { "content-type": "application/json; charset=utf-8" };
            if (status === 413) headers.connection = "close";
            res.writeHead(status, headers);
            res.end(JSON.stringify({ ok: false, error: err?.message || "Sync error" }), () => {
              if (err?.forceClose) req.socket?.destroy();
            });
          }
          return;
        }
      }

      res.writeHead(405);
      res.end();
      return;
    }

    // Static playground site files (with no-store + live bridge meta tag injection on index.html).
    if (req.method !== "GET" && req.method !== "HEAD") {
      res.writeHead(405);
      res.end();
      return;
    }
    const relPath = pathname === "/" ? "index.html" : pathname.replace(/^\/+/, "");
    const absPath = resolve(SITE_DIR, relPath);
    if (absPath !== SITE_DIR && !absPath.startsWith(SITE_DIR + sep)) {
      res.writeHead(403);
      res.end("Forbidden");
      return;
    }
    try {
      let body = await readFile(absPath);
      const ext = extname(absPath).toLowerCase();
      if (relPath === "index.html") {
        const html = body
          .toString("utf8")
          .replace("</head>", '  <meta name="badc-mcp-bridge" content="1" />\n</head>');
        body = Buffer.from(html, "utf8");
      }
      res.writeHead(200, {
        "content-type": MIME[ext] || "application/octet-stream",
        "cache-control": "no-store, must-revalidate",
      });
      res.end(req.method === "HEAD" ? undefined : body);
    } catch {
      res.writeHead(404, { "content-type": "text/plain; charset=utf-8" });
      res.end("Not found");
    }
  });

  await new Promise((resolveListen, rejectListen) => {
    server.once("error", rejectListen);
    server.listen(port, "127.0.0.1", () => {
      server.removeListener("error", rejectListen);
      resolveListen();
    });
  });

  const addr = server.address();
  const baseUrl = `http://127.0.0.1:${addr.port}/`;
  mcp.setBaseUrl(baseUrl);

  return {
    server,
    port: addr.port,
    baseUrl,
    broadcastState,
    async close() {
      clearInterval(heartbeat);
      for (const client of sseClients) {
        try {
          client.res.end();
        } catch {
          // Ignore close errors.
        }
      }
      sseClients.clear();
      await new Promise((resolveClose) => server.close(() => resolveClose()));
    },
  };
}

function attachStdioTransport(mcp, onClose) {
  let buf = "";
  let queue = Promise.resolve();

  function writeMessage(obj) {
    process.stdout.write(JSON.stringify(obj) + "\n");
  }

  function dispatchLine(line) {
    const trimmed = line.trim();
    if (!trimmed) return;
    queue = queue
      .then(async () => {
        let parsed;
        try {
          parsed = JSON.parse(trimmed);
        } catch {
          writeMessage({
            jsonrpc: "2.0",
            id: null,
            error: { code: -32700, message: "Parse error: invalid JSON" },
          });
          return;
        }
        const reply = await mcp.handleJsonRpc(parsed);
        if (reply !== null) writeMessage(reply);
      })
      .catch((err) => {
        process.stderr.write(`[badc-mcp] internal error: ${err?.stack || err}\n`);
      });
  }

  process.stdin.setEncoding("utf8");
  process.stdin.on("data", (chunk) => {
    buf += chunk;
    let nl;
    while ((nl = buf.indexOf("\n")) !== -1) {
      const line = buf.slice(0, nl);
      buf = buf.slice(nl + 1);
      dispatchLine(line);
    }
  });

  process.stdin.on("end", () => {
    if (buf.trim()) dispatchLine(buf);
    queue.finally(() => onClose());
  });
}

async function main() {
  const opts = parseArgs(process.argv.slice(2));
  if (opts.help) {
    process.stderr.write(
      [
        "badc playground MCP server (stdio + optional live browser sync / Streamable HTTP)",
        "",
        "Usage:",
        "  node playground/mcp_server.mjs                # stdio MCP only (headless WASM)",
        "  node playground/mcp_server.mjs --serve 8099   # stdio MCP + live browser UI + /mcp HTTP",
        "  node playground/mcp_server.mjs --http 8099    # Streamable HTTP MCP (/mcp) + live browser UI",
        "  node playground/mcp_server.mjs --wasm PATH    # custom path to badc_playground.wasm",
      ].join("\n") + "\n"
    );
    process.exit(0);
  }

  let httpBridge = null;
  const mcp = createPlaygroundMcp({
    wasmPath: opts.wasmPath || undefined,
    onStateChange: (ev) => {
      if (httpBridge) httpBridge.broadcastState(ev);
    },
  });

  if (opts.httpPort !== null) {
    httpBridge = await startHttpServer(mcp, opts.httpPort);
    process.stderr.write(
      `[badc-mcp] Live playground: ${httpBridge.baseUrl} | Streamable HTTP MCP: ${httpBridge.baseUrl}mcp\n`
    );
  }

  let shuttingDown = false;
  async function shutdown() {
    if (shuttingDown) return;
    shuttingDown = true;
    try {
      if (httpBridge) await httpBridge.close();
      await mcp.close();
    } finally {
      process.exit(0);
    }
  }

  process.on("SIGINT", shutdown);
  process.on("SIGTERM", shutdown);

  if (opts.stdio) {
    attachStdioTransport(mcp, shutdown);
  }
}

const isMain = process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  main().catch((err) => {
    process.stderr.write(`[badc-mcp] fatal: ${err?.stack || err}\n`);
    process.exit(1);
  });
}
