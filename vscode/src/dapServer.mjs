// The debug adapter over Content-Length framed streams: run as
// `node vscode/src/dapServer.mjs`, it serves a DAP client on stdin and
// stdout.
import { pathToFileURL } from "node:url";
import { DapSession } from "./dapSession.mjs";

export function frame(msg) {
  const json = JSON.stringify(msg);
  return `Content-Length: ${Buffer.byteLength(json, "utf8")}\r\n\r\n${json}`;
}

// The messages framed in `buf`, and the bytes after the last whole one. A
// header without Content-Length, or a body that is not JSON, is skipped.
export function readFrames(buf) {
  const messages = [];
  for (;;) {
    const end = buf.indexOf("\r\n\r\n");
    if (end < 0) return { messages, rest: buf };
    const len = /Content-Length:\s*(\d+)/i.exec(buf.subarray(0, end).toString("ascii"))?.[1];
    if (len === undefined) {
      buf = buf.subarray(end + 4);
      continue;
    }
    if (buf.length < end + 4 + Number(len)) return { messages, rest: buf };
    try {
      messages.push(JSON.parse(buf.subarray(end + 4, end + 4 + Number(len)).toString("utf8")));
    } catch {
      // Not a message.
    }
    buf = buf.subarray(end + 4 + Number(len));
  }
}

export function attachDapStreams({ input, output, extRoot }) {
  const session = new DapSession({ extRoot, send: (msg) => output.write(frame(msg)) });
  let buf = Buffer.alloc(0);
  input.on("data", (chunk) => {
    const { messages, rest } = readFrames(Buffer.concat([buf, chunk]));
    buf = rest;
    for (const msg of messages) session.handle(msg);
  });
  input.on("end", () => session.dispose());
  return session;
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  attachDapStreams({ input: process.stdin, output: process.stdout });
}
