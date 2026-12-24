//! The Node.js process the WebAssembly tests run modules in. It serves one
//! JSON request per line: a module run as a WASI Preview 1 command, a call
//! of one of its exports, or the thread-local storage switch check.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, ExitStatus, Stdio};
use std::thread::JoinHandle;
use std::time::Duration;

const WORKER_JS: &str = r#"
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const readline = require('node:readline');
const { WASI } = require('node:wasi');

const nullIn = fs.openSync(os.devNull, 'r');
const nullOut = fs.openSync(os.devNull, 'w');
const reply = (r) => process.stdout.write(JSON.stringify(r) + '\n');
const failure = (e) => ({
  ok: false,
  kind: e && e.name ? String(e.name) : 'Error',
  msg: e && e.message ? String(e.message) : String(e),
  stack: e && e.stack ? String(e.stack) : '',
});

// The WASI imports, each adding its name to `refused` when it returns ENOSYS.
function recording(imports, refused) {
  const calls = imports.wasi_snapshot_preview1;
  const wrapped = {};
  for (const name of Object.keys(calls)) {
    wrapped[name] = (...args) => {
      const errno = calls[name](...args);
      if (errno === 52) refused.add(name);
      return errno;
    };
  }
  return { wasi_snapshot_preview1: wrapped };
}

function hostImports(preset) {
  if (preset !== 'host_add') return {};
  return { host: { add_pair: (a, b) => (a | 0) + (b | 0), mul_d: (a, b) => a * b } };
}

function reserve(mem, need, is64) {
  if (mem.buffer.byteLength < need) {
    const pages = Math.ceil((need - mem.buffer.byteLength) / 65536);
    mem.grow(is64 ? BigInt(pages) : pages);
  }
}

// The argument strings and their null-terminated pointer array, placed at
// the 16-byte-aligned __heap_base.
function stageArgv(inst, argv, is64) {
  const heap = inst.exports.__heap_base;
  const raw = heap ? (is64 ? Number(heap.value) : heap.value >>> 0) : 65536;
  const base = Math.ceil(raw / 16) * 16;
  const ptrSize = is64 ? 8 : 4;
  reserve(inst.exports.memory, base + 4096, is64);
  const u8 = new Uint8Array(inst.exports.memory.buffer);
  const dv = new DataView(inst.exports.memory.buffer);
  let cur = base + (argv.length + 1) * ptrSize;
  argv.forEach((s, i) => {
    const enc = Buffer.from(s, 'utf8');
    if (is64) dv.setBigUint64(base + i * 8, BigInt(cur), true);
    else dv.setUint32(base + i * 4, cur, true);
    u8.set(enc, cur);
    u8[cur + enc.length] = 0;
    cur += enc.length + 1;
  });
  if (is64) dv.setBigUint64(base + argv.length * 8, 0n, true);
  else dv.setUint32(base + argv.length * 4, 0, true);
  return is64 ? BigInt(base) : base;
}

function runWasi(mod, req) {
  const files = [];
  const refused = new Set();
  const capture = (suffix) => {
    const name = path.join(os.tmpdir(), `badc-wasi-${process.pid}-${Math.random().toString(36).slice(2)}${suffix}`);
    files.push({ name, fd: fs.openSync(name, 'w+') });
    return files[files.length - 1].fd;
  };
  try {
    const wasi = new WASI({
      version: 'preview1',
      returnOnExit: true,
      args: req.args.length > 0 ? req.args : ['prog'],
      env: req.env,
      preopens: req.preopens,
      stdin: nullIn,
      stdout: req.capture ? capture('.out') : nullOut,
      stderr: req.capture ? capture('.err') : nullOut,
    });
    const imports = recording(wasi.getImportObject(), refused);
    const exit = wasi.start(new WebAssembly.Instance(mod, imports));
    const out = files.map((f) => { fs.closeSync(f.fd); f.fd = null; return fs.readFileSync(f.name, 'utf8'); });
    return { ok: true, exit: exit | 0, stdout: out[0] || '', stderr: out[1] || '', refused: [...refused].join(',') };
  } catch (e) {
    return { ...failure(e), refused: [...refused].join(',') };
  } finally {
    for (const f of files) {
      if (f.fd !== null) fs.closeSync(f.fd);
      fs.rmSync(f.name, { force: true });
    }
  }
}

// __wasm_init_tls on a second block, then each block's sums through __tls_base.
function runTlsSwitch(inst, is64) {
  const ex = inst.exports;
  const mainBase = ex.__tls_base.value;
  const size = Number(ex.__tls_size.value);
  const align = Math.max(Number(ex.__tls_align.value), 16);
  const second = Math.ceil((Number(ex.__heap_base.value) + 4096) / align) * align;
  reserve(ex.memory, second + size + 4096, is64);
  const secondPtr = is64 ? BigInt(second) : second;
  const r0 = Number(ex.check_and_bump(10));
  ex.__wasm_init_tls(secondPtr);
  const r1 = Number(ex.check_and_bump(20));
  const r2 = Number(ex.check_and_bump(30));
  ex.__tls_base.value = mainBase;
  const r3 = Number(ex.read_sum());
  ex.__tls_base.value = secondPtr;
  const r4 = Number(ex.read_sum());
  return { ok: true, vals: [r0, r1, r2, r3, r4, size, Number(ex.__tls_align.value)] };
}

function runCall(inst, req) {
  const fn = inst.exports[req.entry];
  if (typeof fn !== 'function') return { ok: false, kind: 'MissingExport', msg: 'no export ' + req.entry };
  const argv = req.argv.length > 0 ? req.argv : ['prog'];
  let res;
  if (Array.isArray(req.args)) res = fn(...req.args);
  else if (fn.length >= 2) res = fn(argv.length, stageArgv(inst, argv, req.is64));
  else if (fn.length === 1) res = fn(argv.length);
  else res = fn();
  return { ok: true, ret: res === undefined ? 0 : Number(res) | 0 };
}

readline.createInterface({ input: process.stdin, crlfDelay: Infinity }).on('line', (line) => {
  if (!line) return;
  try {
    const req = JSON.parse(line);
    const mod = new WebAssembly.Module(Buffer.from(req.wasm, 'base64'));
    if (req.mode === 'wasi') return reply(runWasi(mod, req));
    const inst = new WebAssembly.Instance(mod, hostImports(req.imports));
    if (typeof inst.exports.__wasm_call_ctors === 'function') inst.exports.__wasm_call_ctors();
    reply(req.mode === 'tls_switch' ? runTlsSwitch(inst, req.is64) : runCall(inst, req));
  } catch (e) {
    reply(failure(e));
  }
});
"#;

/// The descriptor limit a worker runs under on Unix: macOS's default soft
/// limit, the lowest among the hosts, so a run that would exhaust any
/// host's limit fails on every Unix host.
const FD_LIMIT: u32 = 256;

/// WASI modules a worker runs before it is replaced. `node:wasi` opens each
/// preopened directory when an instance is created and closes it when the
/// instance is collected, which the tests do not wait for; a test passes at
/// most three, and node itself holds about 20 descriptors.
const WASI_MODULES_PER_WORKER: usize = 32;

/// The outcome of a call of an export.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum CallResult {
    Ok(i32),
    Err { kind: String, msg: String },
}

/// The WASI calls node implements on every host but Windows, where uvwasi
/// returns ENOSYS for them.
const ABSENT_ON_WINDOWS: &[&str] = &["fd_readdir"];

/// The outcome of a WASI command, with the calls the host answered with
/// ENOSYS.
#[derive(Debug)]
pub(super) enum WasiRunResult {
    Ok {
        exit: i32,
        stdout: String,
        refused: Vec<String>,
    },
    Err {
        kind: String,
        msg: String,
        stack: String,
        refused: Vec<String>,
    },
}

impl WasiRunResult {
    /// Why the run differs from an exit with the low 8 bits of `expected`,
    /// the POSIX wait status a WASI exit code maps to; `None` when it agrees.
    pub(super) fn exit_mismatch(&self, expected: i32) -> Option<String> {
        let low = expected & 0xff;
        match self {
            Self::Ok { exit, .. } if exit & 0xff == low => None,
            Self::Ok { exit, .. } => Some(format!("expected exit {expected} ({low}), got {exit}")),
            Self::Err { kind, msg, .. } => Some(format!("{kind}: {msg}")),
        }
    }

    /// The calls of a run on a Windows host that node refused, when each is
    /// one [`ABSENT_ON_WINDOWS`] names: a run that failed after them checked
    /// what the host cannot do.
    pub(super) fn host_lacks(&self) -> Option<String> {
        let (Self::Ok { refused, .. } | Self::Err { refused, .. }) = self;
        let absent = |c: &String| ABSENT_ON_WINDOWS.contains(&c.as_str());
        (cfg!(windows) && !refused.is_empty() && refused.iter().all(absent))
            .then(|| refused.join(", "))
    }
}

/// The fixtures of a corpus whose failed runs the host could not support,
/// by the calls it refused.
#[derive(Default)]
pub(super) struct Unsupported(BTreeMap<String, Vec<&'static str>>);

impl Unsupported {
    /// Whether the failed run `result` of `fixture` is one the host could not
    /// support; it is then recorded.
    pub(super) fn record(&mut self, result: &WasiRunResult, fixture: &'static str) -> bool {
        let lacks = result.host_lacks();
        if let Some(calls) = &lacks {
            self.0.entry(calls.clone()).or_default().push(fixture);
        }
        lacks.is_some()
    }

    /// Records the fixtures as the calling test's skips, `config` naming the
    /// configuration they ran in.
    #[track_caller]
    pub(super) fn report(&self, config: &str) {
        for (calls, fixtures) in &self.0 {
            let (n, names) = (fixtures.len(), fixtures.join(", "));
            super::skip(&format!(
                "node's WASI lacks {calls}: {n} fixtures ({config}): {names}"
            ));
        }
    }
}

/// A node process and the requests it has served.
struct Process {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    stderr: JoinHandle<Vec<u8>>,
    served: usize,
    wasi_modules: usize,
}

impl Process {
    fn start(script: &str) -> Self {
        let mut cmd = if cfg!(unix) {
            let mut sh = Command::new("/bin/sh");
            let limit = format!("ulimit -S -n {FD_LIMIT}; ulimit -H -n {FD_LIMIT};");
            sh.arg("-c")
                .arg(format!(r#"{limit} exec node "$@""#))
                .arg("node");
            sh
        } else {
            Command::new("node")
        };
        let mut child = cmd
            .arg("--no-warnings")
            .arg("-e")
            .arg(script)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn the node worker");
        let mut stderr = child.stderr.take().expect("node worker stderr");
        Self {
            stdin: child.stdin.take().expect("node worker stdin"),
            stdout: BufReader::new(child.stdout.take().expect("node worker stdout")),
            stderr: std::thread::spawn(move || {
                let mut text = Vec::new();
                let _ = stderr.read_to_end(&mut text);
                text
            }),
            child,
            served: 0,
            wasi_modules: 0,
        }
    }

    fn exchange(&mut self, line: &str) -> std::io::Result<String> {
        self.stdin.write_all(line.as_bytes())?;
        self.stdin.flush()?;
        let mut reply = String::new();
        if self.stdout.read_line(&mut reply)? == 0 {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        Ok(reply)
    }

    /// Ends the process and returns its exit status and its stderr.
    fn finish(mut self) -> (Option<ExitStatus>, String) {
        drop(self.stdin);
        let mut status = None;
        for _ in 0..50 {
            status = self.child.try_wait().ok().flatten();
            if status.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        if status.is_none() {
            let _ = self.child.kill();
            status = self.child.wait().ok();
        }
        let stderr = self.stderr.join().unwrap_or_default();
        (status, String::from_utf8_lossy(&stderr).into_owned())
    }
}

/// A node worker, started at its first request and replaced after
/// [`WASI_MODULES_PER_WORKER`] WASI modules.
pub(super) struct NodeWorker {
    process: Option<Process>,
    script: &'static str,
}

impl NodeWorker {
    /// A worker, or `None` where `node` does not run, recorded as a skip of
    /// the calling test.
    #[track_caller]
    pub(super) fn spawn() -> Option<Self> {
        super::requires("node", super::node_runs()).then_some(Self {
            process: None,
            script: WORKER_JS,
        })
    }

    fn request(&mut self, line: &str, wasi: bool) -> Reply {
        if wasi
            && self
                .process
                .as_ref()
                .is_some_and(|p| p.wasi_modules == WASI_MODULES_PER_WORKER)
        {
            let (status, stderr) = self.process.take().expect("a worker").finish();
            assert!(
                status.is_some_and(|s| s.success()),
                "the node worker ended with {}; its stderr:\n{stderr}",
                describe(status)
            );
        }
        let process = (self.process).get_or_insert_with(|| Process::start(self.script));
        process.served += 1;
        process.wasi_modules += usize::from(wasi);
        match process.exchange(line) {
            Ok(reply) => Reply::parse(&reply),
            Err(e) => {
                let served = process.served;
                let (status, stderr) = self.process.take().expect("a worker").finish();
                panic!(
                    "the node worker failed request {served} ({e}) and ended with {}; \
                     its stderr:\n{stderr}",
                    describe(status)
                )
            }
        }
    }

    /// Calls `entry` of the `wasm32` module `wasm` with `args`, or else with
    /// `argc` and the `argv` it takes, and with the host imports `imports`
    /// names.
    pub(super) fn call(
        &mut self,
        wasm: &[u8],
        entry: &str,
        argv: &[&str],
        args: Option<&[i64]>,
        imports: &str,
    ) -> CallResult {
        let mut req = Request::new("call", wasm);
        req.str("entry", entry);
        req.strs("argv", argv);
        req.str("imports", imports);
        if let Some(args) = args {
            req.ints("args", args);
        }
        self.request(&req.finish(), false).call_result()
    }

    /// Calls `main` of the `wasm32` or, given `is64`, `wasm64` module `wasm`
    /// with `argv`.
    pub(super) fn call_main(&mut self, wasm: &[u8], is64: bool, argv: &[&str]) -> CallResult {
        let mut req = Request::new("call", wasm);
        req.str("entry", "main");
        req.strs("argv", argv);
        req.bool("is64", is64);
        self.request(&req.finish(), false).call_result()
    }

    /// The values the thread-local storage switch check reads; the reply
    /// line when the module fails it.
    pub(super) fn tls_switch(&mut self, wasm: &[u8], is64: bool) -> Result<Vec<i32>, String> {
        let mut req = Request::new("tls_switch", wasm);
        req.bool("is64", is64);
        let reply = self.request(&req.finish(), false);
        reply.ints("vals").ok_or(reply.line)
    }

    /// Runs `wasm` as a WASI command with `args`, `env`, and the directories
    /// `preopens` maps, its stdout returned when `capture` is set.
    pub(super) fn wasi(
        &mut self,
        wasm: &[u8],
        args: &[&str],
        env: &[(&str, &str)],
        preopens: &[(&str, &str)],
        capture: bool,
    ) -> WasiRunResult {
        let mut req = Request::new("wasi", wasm);
        req.strs("args", args);
        req.map("env", env);
        req.map("preopens", preopens);
        req.bool("capture", capture);
        let reply = self.request(&req.finish(), true);
        let refused = reply.str("refused");
        let refused = refused.split(',').filter(|c| !c.is_empty());
        let refused = refused.map(str::to_string).collect();
        match reply.int("exit") {
            Some(exit) if reply.ok() => WasiRunResult::Ok {
                exit,
                stdout: reply.str("stdout"),
                refused,
            },
            _ => WasiRunResult::Err {
                kind: reply.str("kind"),
                msg: reply.str("msg"),
                stack: reply.str("stack"),
                refused,
            },
        }
    }
}

impl Drop for NodeWorker {
    fn drop(&mut self) {
        if let Some(process) = self.process.take() {
            process.finish();
        }
    }
}

fn describe(status: Option<ExitStatus>) -> String {
    status.map_or_else(|| "an unknown status".to_string(), |s| s.to_string())
}

/// A request line: a JSON object.
struct Request(String);

impl Request {
    fn new(mode: &str, wasm: &[u8]) -> Self {
        let mut req = Self(String::with_capacity(wasm.len() * 4 / 3 + 256));
        req.str("mode", mode);
        req.key("wasm");
        req.0.push('"');
        encode_base64(wasm, &mut req.0);
        req.0.push('"');
        req
    }

    fn key(&mut self, key: &str) {
        self.0.push(if self.0.is_empty() { '{' } else { ',' });
        push_json_str(&mut self.0, key);
        self.0.push(':');
    }

    fn str(&mut self, key: &str, value: &str) {
        self.key(key);
        push_json_str(&mut self.0, value);
    }

    fn bool(&mut self, key: &str, value: bool) {
        self.key(key);
        self.0.push_str(if value { "true" } else { "false" });
    }

    fn strs(&mut self, key: &str, values: &[&str]) {
        self.key(key);
        self.0.push('[');
        for (i, v) in values.iter().enumerate() {
            if i > 0 {
                self.0.push(',');
            }
            push_json_str(&mut self.0, v);
        }
        self.0.push(']');
    }

    fn ints(&mut self, key: &str, values: &[i64]) {
        self.key(key);
        let list: Vec<String> = values.iter().map(i64::to_string).collect();
        self.0.push('[');
        self.0.push_str(&list.join(","));
        self.0.push(']');
    }

    fn map(&mut self, key: &str, pairs: &[(&str, &str)]) {
        self.key(key);
        self.0.push('{');
        for (i, (k, v)) in pairs.iter().enumerate() {
            if i > 0 {
                self.0.push(',');
            }
            push_json_str(&mut self.0, k);
            self.0.push(':');
            push_json_str(&mut self.0, v);
        }
        self.0.push('}');
    }

    fn finish(mut self) -> String {
        self.0.push_str("}\n");
        self.0
    }
}

fn encode_base64(input: &[u8], out: &mut String) {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    for chunk in input.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, &b)| n | (u32::from(b) << (16 - 8 * i)));
        for i in 0..4 {
            out.push(if i <= chunk.len() {
                TABLE[((n >> (18 - 6 * i)) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
}

fn push_json_str(out: &mut String, s: &str) {
    use std::fmt::Write as _;
    out.push('"');
    for c in s.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            c if u32::from(c) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// A member value of a reply object.
enum Value {
    Str(String),
    Num(f64),
    Bool(bool),
    Nums(Vec<f64>),
}

/// A reply line: a flat JSON object as `JSON.stringify` writes it.
struct Reply {
    line: String,
    members: Vec<(String, Value)>,
}

impl Reply {
    fn parse(line: &str) -> Self {
        let line = line.trim_end().to_string();
        let members = parse_object(&line)
            .unwrap_or_else(|| panic!("the node worker replied with malformed JSON: {line}"));
        Self { line, members }
    }

    fn get(&self, key: &str) -> Option<&Value> {
        self.members.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    fn ok(&self) -> bool {
        matches!(self.get("ok"), Some(Value::Bool(true)))
    }

    fn int(&self, key: &str) -> Option<i32> {
        match self.get(key) {
            Some(&Value::Num(n)) => Some(n as i32),
            _ => None,
        }
    }

    fn ints(&self, key: &str) -> Option<Vec<i32>> {
        match self.get(key) {
            Some(Value::Nums(v)) if self.ok() => Some(v.iter().map(|&n| n as i32).collect()),
            _ => None,
        }
    }

    fn str(&self, key: &str) -> String {
        match self.get(key) {
            Some(Value::Str(s)) => s.clone(),
            _ => String::new(),
        }
    }

    fn call_result(&self) -> CallResult {
        match self.int("ret") {
            Some(ret) if self.ok() => CallResult::Ok(ret),
            _ => CallResult::Err {
                kind: self.str("kind"),
                msg: self.str("msg"),
            },
        }
    }
}

fn parse_object(line: &str) -> Option<Vec<(String, Value)>> {
    let mut chars = line.chars().peekable();
    let mut members = Vec::new();
    (chars.next()? == '{').then_some(())?;
    if chars.peek() == Some(&'}') {
        return Some(members);
    }
    loop {
        let key = parse_string(&mut chars)?;
        (chars.next()? == ':').then_some(())?;
        let value = match *chars.peek()? {
            '"' => Value::Str(parse_string(&mut chars)?),
            '[' => {
                chars.next();
                let text: String = chars.by_ref().take_while(|&c| c != ']').collect();
                let nums = text.split(',').filter(|s| !s.is_empty());
                Value::Nums(nums.map(|s| s.parse().ok()).collect::<Option<_>>()?)
            }
            _ => {
                let mut text = String::new();
                while let Some(&c) = chars.peek().filter(|&&c| c != ',' && c != '}') {
                    text.push(c);
                    chars.next();
                }
                match text.as_str() {
                    "true" => Value::Bool(true),
                    "false" => Value::Bool(false),
                    _ => Value::Num(text.parse().ok()?),
                }
            }
        };
        members.push((key, value));
        match chars.next()? {
            ',' => {}
            '}' => return Some(members),
            _ => return None,
        }
    }
}

fn parse_string(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> Option<String> {
    (chars.next()? == '"').then_some(())?;
    let mut out = String::new();
    let mut units = Vec::new();
    loop {
        let c = chars.next()?;
        if c == '\\' && chars.peek() == Some(&'u') {
            chars.next();
            let hex: String = chars.by_ref().take(4).collect();
            units.push(u16::from_str_radix(&hex, 16).ok()?);
            continue;
        }
        out.extend(char::decode_utf16(units.drain(..)).map(|r| r.unwrap_or('\u{fffd}')));
        match c {
            '"' => return Some(out),
            '\\' => out.push(match chars.next()? {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                'b' => '\u{8}',
                'f' => '\u{c}',
                other => other,
            }),
            c => out.push(c),
        }
    }
}

/// `(module (memory (export "memory") 1) (func (export "_start")))`.
const START_ONLY: [u8; 50] = [
    0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00, 0x01, 0x04, 0x01, 0x60, 0x00, 0x00, 0x03, 0x02,
    0x01, 0x00, 0x05, 0x03, 0x01, 0x00, 0x01, 0x07, 0x13, 0x02, 0x06, 0x6d, 0x65, 0x6d, 0x6f, 0x72,
    0x79, 0x02, 0x00, 0x06, 0x5f, 0x73, 0x74, 0x61, 0x72, 0x74, 0x00, 0x00, 0x0a, 0x04, 0x01, 0x02,
    0x00, 0x0b,
];

#[test]
fn a_worker_keeps_its_wasi_descriptors_under_its_limit() {
    let Some(mut worker) = NodeWorker::spawn() else {
        return;
    };
    let dir = std::env::temp_dir().to_string_lossy().into_owned();
    let preopens = [
        ("/", dir.as_str()),
        ("/tmp", dir.as_str()),
        (".", dir.as_str()),
    ];
    for i in 0..FD_LIMIT {
        match worker.wasi(&START_ONLY, &["start"], &[], &preopens, i % 2 == 0) {
            WasiRunResult::Ok {
                exit: 0, stdout, ..
            } => assert_eq!(stdout, "", "run {i}"),
            other => panic!("run {i}: {other:?}"),
        }
    }
}

#[test]
fn a_worker_that_exits_reports_its_status_and_stderr() {
    let Some(mut worker) = NodeWorker::spawn() else {
        return;
    };
    worker.script = "process.stderr.write('no requests served'); process.exit(3);";
    let run = std::panic::AssertUnwindSafe(|| worker.call_main(&START_ONLY, false, &[]));
    let panic = std::panic::catch_unwind(run).expect_err("a request to an exited worker");
    let msg = panic
        .downcast_ref::<String>()
        .expect("a formatted panic message");
    assert!(
        msg.contains(": 3;") && msg.ends_with("no requests served"),
        "{msg}"
    );
}

/// `_start` calls `proc_raise` with signal 255, which WASI Preview 1 does
/// not define and uvwasi answers with ENOSYS, and drops the result.
const RAISE_UNDEFINED: [u8; 100] = [
    0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00, 0x01, 0x09, 0x02, 0x60, 0x01, 0x7f, 0x01, 0x7f,
    0x60, 0x00, 0x00, 0x02, 0x25, 0x01, 0x16, 0x77, 0x61, 0x73, 0x69, 0x5f, 0x73, 0x6e, 0x61, 0x70,
    0x73, 0x68, 0x6f, 0x74, 0x5f, 0x70, 0x72, 0x65, 0x76, 0x69, 0x65, 0x77, 0x31, 0x0a, 0x70, 0x72,
    0x6f, 0x63, 0x5f, 0x72, 0x61, 0x69, 0x73, 0x65, 0x00, 0x00, 0x03, 0x02, 0x01, 0x01, 0x05, 0x03,
    0x01, 0x00, 0x01, 0x07, 0x13, 0x02, 0x06, 0x6d, 0x65, 0x6d, 0x6f, 0x72, 0x79, 0x02, 0x00, 0x06,
    0x5f, 0x73, 0x74, 0x61, 0x72, 0x74, 0x00, 0x01, 0x0a, 0x0a, 0x01, 0x08, 0x00, 0x41, 0xff, 0x01,
    0x10, 0x00, 0x1a, 0x0b,
];

#[test]
fn a_worker_reports_the_calls_its_host_refused() {
    let Some(mut worker) = NodeWorker::spawn() else {
        return;
    };
    let res = worker.wasi(&RAISE_UNDEFINED, &["raise"], &[], &[], false);
    let refused =
        matches!(&res, WasiRunResult::Ok { exit: 0, refused, .. } if refused == &["proc_raise"]);
    assert!(refused, "{res:?}");
    assert_eq!(res.host_lacks(), None);
}

#[test]
fn only_a_windows_host_lacks_the_calls_uvwasi_leaves_out_there() {
    let lacks = |refused: &[&str]| {
        let refused = refused.iter().map(|c| c.to_string()).collect();
        let (kind, msg, stack) = (String::new(), String::new(), String::new());
        WasiRunResult::Err {
            kind,
            msg,
            stack,
            refused,
        }
        .host_lacks()
    };
    let windows = |calls: &str| cfg!(windows).then(|| calls.to_string());
    assert_eq!(lacks(&["fd_readdir"]), windows("fd_readdir"));
    assert_eq!(lacks(&["fd_readdir", "proc_raise"]), None);
    assert_eq!(lacks(&["fd_fdstat_set_flags"]), None);
    assert_eq!(lacks(&[]), None);
}
