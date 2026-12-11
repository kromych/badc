#!/usr/bin/env node
// Standalone Content-Length framed Debug Adapter Protocol (DAP) stdio server
// powered by `BadcDapSession` and `badc_playground.wasm`.
// Usable by any DAP client (VS Code, Neovim dap, Helix, Emacs) and by tests.
import { fileURLToPath } from "node:url";
import { BadcDapSession } from "./dapSession.mjs";
import { BadcWasmClient } from "./wasmClient.mjs";

export function attachDapStreams({ input, output, wasmClient, defaultTarget, defaultFlags }) {
  const sendMessage = (msg) => {
    const json = JSON.stringify(msg);
    const bytes = Buffer.byteLength(json, "utf8");
    output.write(`Content-Length: ${bytes}\r\n\r\n${json}`);
  };

  const session = new BadcDapSession({
    wasmClient,
    sendMessage,
    defaultTarget,
    defaultFlags,
  });

  let buf = Buffer.alloc(0);
  const processBuffer = () => {
    for (;;) {
      const headerEnd = buf.indexOf("\r\n\r\n");
      if (headerEnd < 0) return;
      const header = buf.subarray(0, headerEnd).toString("ascii");
      const m = /Content-Length:\s*(\d+)/i.exec(header);
      if (!m) {
        buf = buf.subarray(headerEnd + 4);
        continue;
      }
      const len = Number(m[1]);
      const bodyStart = headerEnd + 4;
      if (buf.length < bodyStart + len) return;
      const bodyStr = buf.subarray(bodyStart, bodyStart + len).toString("utf8");
      buf = buf.subarray(bodyStart + len);
      try {
        const msg = JSON.parse(bodyStr);
        session.handleMessage(msg);
      } catch {
        // Ignore malformed JSON frames.
      }
    }
  };

  input.on("data", (chunk) => {
    buf = Buffer.concat([buf, chunk]);
    processBuffer();
  });
  input.on("end", () => {
    session.dispose().catch(() => {});
  });

  return session;
}

const isMain = process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1];
if (isMain) {
  const client = new BadcWasmClient();
  attachDapStreams({
    input: process.stdin,
    output: process.stdout,
    wasmClient: client,
  });
}
