use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use badc::{C5Error, HostCall, VmMemory, vm_arg_f32, vm_arg_f64, vm_ret_f32, vm_ret_f64};

use crate::{now_ms, read_lp_str, read_u32_le};

pub(crate) const PLAYGROUND_HEADER_H: &str =
    include_str!("../../../tools/libplayground/include/playground.h");

pub(crate) const SUSP_WAIT_FRAME: u64 = 1;
pub(crate) const SUSP_PRESENT: u64 = 2;

const PGFX_MAGIC: u32 = 0x5047_4658; // "PGFX"
const PGFX_VERSION: u16 = 1;
const FRAME_FLAG_INTERACTIVE: u16 = 1;

const MAX_CANVAS_DIM: i32 = 2048;
const MAX_CMDBUF_BYTES: usize = 24 * 1024 * 1024;
const MAX_CMDS_PER_FRAME: u32 = 65_536;
const MAX_TEXTURES: usize = 128;
const MAX_TEX_BYTES: usize = 64 * 1024 * 1024;
const MAX_MESHES: usize = 256;
const MAX_MESH_VERTS: usize = 1_000_000;
const MAX_MESH_BYTES: usize = 64 * 1024 * 1024;
const MAX_SHADERS: usize = 64;
const MAX_SHADER_SRC_BYTES: usize = 64 * 1024;
const MAX_TARGETS: usize = 16;
const MAX_CONTROLS: usize = 64;
const MAX_EVENTS: usize = 256;
const MAX_POLY_VERTS: usize = 65_536;
const MAX_QUADS_VERTS: usize = 262_144;
const MAX_IMM_VERTS_3D: usize = 262_144;
const MAX_TEXT_BYTES: usize = 4096;
// The page triangulates a filled polygon of n vertices in O(n^2): a frame's
// fills may sum n^2 to this, 6 to 14 ms of the page's time once compiled.
const MAX_FILL_COST_PER_FRAME: u64 = 1 << 22;
const MAX_TEXT_BYTES_PER_FRAME: usize = 64 * 1024;

const PIXFMT_RGBA8: i32 = 0;
const PIXFMT_XRGB8: i32 = 1;
const PIXFMT_RGB8: i32 = 2;
const PIXFMT_R8: i32 = 3;

const CAP_2D: u32 = 1 << 0;
const CAP_WEBGL2: u32 = 1 << 1;
const CAP_CONTROLS: u32 = 1 << 3;

const OP_INIT: u16 = 0x0001;
const OP_CLEAR: u16 = 0x0002;
const OP_CLEAR_DEPTH: u16 = 0x0003;
const OP_BLEND: u16 = 0x0004;
const OP_CLIP: u16 = 0x0005;
const OP_UNCLIP: u16 = 0x0006;
const OP_SAVE: u16 = 0x0007;
const OP_RESTORE: u16 = 0x0008;
const OP_TRANSLATE: u16 = 0x0009;
const OP_ROTATE: u16 = 0x000A;
const OP_SCALE: u16 = 0x000B;

const OP_BLIT: u16 = 0x0010;
const OP_TEX_CREATE: u16 = 0x0011;
const OP_TEX_UPDATE: u16 = 0x0012;
const OP_TEX_DESTROY: u16 = 0x0013;

const OP_RECT: u16 = 0x0020;
const OP_RECT_STROKE: u16 = 0x0021;
const OP_CIRCLE: u16 = 0x0022;
const OP_CIRCLE_STROKE: u16 = 0x0023;
const OP_LINE: u16 = 0x0024;
const OP_TRI: u16 = 0x0025;
const OP_POLY: u16 = 0x0026;
const OP_QUADS_2D: u16 = 0x0027;
const OP_SPRITE: u16 = 0x0028;
const OP_TEXT: u16 = 0x0029;

const OP_BEGIN_3D: u16 = 0x0030;
const OP_END_3D: u16 = 0x0031;
const OP_STATE_3D: u16 = 0x0032;
const OP_AMBIENT_3D: u16 = 0x0033;
const OP_LIGHT_3D: u16 = 0x0034;
const OP_MATERIAL_3D: u16 = 0x0035;
const OP_MESH_CREATE: u16 = 0x0036;
const OP_MESH_UPDATE: u16 = 0x0037;
const OP_MESH_DESTROY: u16 = 0x0038;
const OP_DRAW_MESH: u16 = 0x0039;
const OP_DRAW_VERTS_3D: u16 = 0x003A;

const OP_SHADER_CREATE: u16 = 0x0040;
const OP_SHADER_USE: u16 = 0x0041;
const OP_SHADER_DESTROY: u16 = 0x0042;
const OP_DRAW_FULLSCREEN: u16 = 0x0043;
const OP_UNIFORM_F: u16 = 0x0044;
const OP_UNIFORM_I: u16 = 0x0045;
const OP_UNIFORM_TEX: u16 = 0x0046;
const OP_TARGET_CREATE: u16 = 0x0047;
const OP_TARGET_BIND: u16 = 0x0048;
const OP_TARGET_DESTROY: u16 = 0x0049;

const OP_CONTROL_SPEC: u16 = 0x0050;

const CTRL_SLIDER_F: u32 = 0;
const CTRL_SLIDER_I: u32 = 1;
const CTRL_CHECKBOX: u32 = 2;
const CTRL_BUTTON: u32 = 3;
const CTRL_SELECT: u32 = 4;

const IDENTITY_MAT4: [f32; 16] = [
    1.0, 0.0, 0.0, 0.0, //
    0.0, 1.0, 0.0, 0.0, //
    0.0, 0.0, 1.0, 0.0, //
    0.0, 0.0, 0.0, 1.0,
];

/// The most arguments a function of `<playground.h>` takes.
pub(crate) const MAX_ARGS: usize = 10;

/// The memory of the program that calls `<playground.h>`: the interpreter's,
/// or that of a program running as a Wasm module.
pub(crate) trait ProgramMemory {
    fn read_bytes(&self, addr: u64, len: usize) -> Result<Cow<'_, [u8]>, C5Error>;
    fn write_bytes(&mut self, addr: u64, data: &[u8]) -> Result<(), C5Error>;
    /// The bytes before the NUL at or after `addr`, at most `max_len`.
    fn read_cstring(&self, addr: u64, max_len: usize) -> Result<Vec<u8>, C5Error>;
}

impl ProgramMemory for VmMemory<'_> {
    fn read_bytes(&self, addr: u64, len: usize) -> Result<Cow<'_, [u8]>, C5Error> {
        VmMemory::read_bytes(self, addr, len).map(Cow::Borrowed)
    }
    fn write_bytes(&mut self, addr: u64, data: &[u8]) -> Result<(), C5Error> {
        VmMemory::write_bytes(self, addr, data)
    }
    fn read_cstring(&self, addr: u64, max_len: usize) -> Result<Vec<u8>, C5Error> {
        VmMemory::read_cstring(self, addr, max_len)
    }
}

struct ControlState {
    kind: u32,
    value: f64,
    clicked: bool,
    spec_emitted: bool,
}

struct ControlSpec<'a> {
    id: &'a str,
    label: &'a str,
    opts: &'a str,
    kind: u32,
    min_v: f64,
    max_v: f64,
    def_v: f64,
    step: f64,
}

struct TexEntry {
    w: i32,
    h: i32,
    bytes: usize,
    owned_by_target: bool,
}

pub(crate) struct PlaygroundGfx {
    initialized: bool,
    used: bool,
    width: i32,
    height: i32,
    caps: u32,
    start_ms: f64,
    time_s: f64,
    has_host_time: bool,
    dt_s: f32,
    stop_requested: bool,

    // Input state
    keys_down: BTreeSet<i32>,
    keys_pressed: BTreeSet<i32>,
    keys_released: BTreeSet<i32>,
    mouse_x: f32,
    mouse_y: f32,
    mouse_dx: f32,
    mouse_dy: f32,
    mouse_wheel: f32,
    mouse_buttons: u32,
    events: VecDeque<[u8; 32]>,

    // Declarative interactive controls
    controls: BTreeMap<String, ControlState>,

    // Resource handle registries and memory accounting
    next_id: i32,
    textures: BTreeMap<i32, TexEntry>,
    tex_bytes: usize,
    meshes: BTreeMap<i32, usize>,
    mesh_bytes: usize,
    shaders: BTreeSet<i32>,
    targets: BTreeMap<i32, (i32, usize)>,

    // Per-frame binary command stream (16-byte header reserved at index 0)
    cmdbuf: Vec<u8>,
    cmd_count: u32,
    overflow_warned: bool,
    // The frame's work on the page: polygon fills and text.
    fill_cost: u64,
    text_bytes: usize,
    budget_warned: bool,
    // pg_present waits for the page's next frame, as a swap waits for vsync.
    suspendable: bool,
}

impl PlaygroundGfx {
    pub(crate) fn new(suspendable: bool) -> Self {
        let mut cmdbuf = Vec::with_capacity(4096);
        cmdbuf.resize(16, 0);
        Self {
            initialized: false,
            used: false,
            width: 640,
            height: 480,
            caps: CAP_2D | CAP_WEBGL2 | CAP_CONTROLS,
            start_ms: now_ms(),
            time_s: 0.0,
            has_host_time: false,
            dt_s: 1.0 / 60.0,
            stop_requested: false,
            keys_down: BTreeSet::new(),
            keys_pressed: BTreeSet::new(),
            keys_released: BTreeSet::new(),
            mouse_x: 0.0,
            mouse_y: 0.0,
            mouse_dx: 0.0,
            mouse_dy: 0.0,
            mouse_wheel: 0.0,
            mouse_buttons: 0,
            events: VecDeque::new(),
            controls: BTreeMap::new(),
            next_id: 1,
            textures: BTreeMap::new(),
            tex_bytes: 0,
            meshes: BTreeMap::new(),
            mesh_bytes: 0,
            shaders: BTreeSet::new(),
            targets: BTreeMap::new(),
            cmdbuf,
            cmd_count: 0,
            overflow_warned: false,
            fill_cost: 0,
            text_bytes: 0,
            budget_warned: false,
            suspendable,
        }
    }

    pub(crate) fn supplies(name: &str) -> bool {
        FUNCTIONS.iter().any(|(n, ..)| *n == name)
    }

    pub(crate) fn was_used(&self) -> bool {
        self.used
    }

    pub(crate) fn stop_requested(&self) -> bool {
        self.stop_requested
    }

    /// Flush any pending commands on program exit (e.g. a static draw script
    /// that did not explicitly call `pg_present()`).
    pub(crate) fn flush_on_exit(&mut self) {
        if self.cmd_count > 0 {
            self.flush(false);
        }
    }

    /// Decode and apply an input snapshot from `wasm_run_resume` or
    /// `wasm_debug_cmd("resume_frame")`.
    pub(crate) fn apply_input(&mut self, data: &[u8]) {
        if data.is_empty() {
            return;
        }
        let mut pos = 0usize;
        let Some(flags) = read_u32_le(data, &mut pos) else {
            return;
        };
        self.stop_requested = (flags & 1) != 0;
        let Some(caps) = read_u32_le(data, &mut pos) else {
            return;
        };
        if caps != 0 {
            self.caps = caps;
        }
        let (Some(w), Some(h)) = (read_i32_le(data, &mut pos), read_i32_le(data, &mut pos)) else {
            return;
        };
        if w > 0 && h > 0 {
            self.width = w.clamp(1, MAX_CANVAS_DIM);
            self.height = h.clamp(1, MAX_CANVAS_DIM);
        }
        if let Some(dt) = read_f32_le(data, &mut pos)
            && dt.is_finite()
            && dt >= 0.0
        {
            self.dt_s = dt.min(0.25);
        }
        if let Some(ts) = read_f64_le(data, &mut pos)
            && ts.is_finite()
            && ts >= 0.0
        {
            self.time_s = ts;
            self.has_host_time = true;
        }
        if let (Some(mx), Some(my), Some(dx), Some(dy), Some(wheel), Some(btns)) = (
            read_f32_le(data, &mut pos),
            read_f32_le(data, &mut pos),
            read_f32_le(data, &mut pos),
            read_f32_le(data, &mut pos),
            read_f32_le(data, &mut pos),
            read_u32_le(data, &mut pos),
        ) {
            self.mouse_x = mx;
            self.mouse_y = my;
            self.mouse_dx = dx;
            self.mouse_dy = dy;
            self.mouse_wheel = wheel;
            self.mouse_buttons = btns;
        } else {
            return;
        }

        // Keys currently down -> derive pressed / released transitions.
        let Some(key_count) = read_u32_le(data, &mut pos) else {
            return;
        };
        let mut next_down = BTreeSet::new();
        for _ in 0..key_count.min(256) {
            let Some(k) = read_i32_le(data, &mut pos) else {
                break;
            };
            next_down.insert(k);
        }
        self.keys_pressed = next_down.difference(&self.keys_down).copied().collect();
        self.keys_released = self.keys_down.difference(&next_down).copied().collect();
        self.keys_down = next_down;

        // Raw 32-byte PgEvent entries.
        let Some(evt_count) = read_u32_le(data, &mut pos) else {
            return;
        };
        for _ in 0..evt_count.min(MAX_EVENTS as u32) {
            let Some(end) = pos.checked_add(32) else {
                break;
            };
            if end > data.len() {
                break;
            }
            let mut ev = [0u8; 32];
            ev.copy_from_slice(&data[pos..end]);
            pos = end;
            if self.events.len() >= MAX_EVENTS {
                self.events.pop_front();
            }
            self.events.push_back(ev);
        }

        // Control updates: (id: lp_str, kind: u32, value: f64).
        let Some(ctrl_count) = read_u32_le(data, &mut pos) else {
            return;
        };
        for _ in 0..ctrl_count.min(MAX_CONTROLS as u32) {
            let (Some(id), Some(kind), Some(val)) = (
                read_lp_str(data, &mut pos),
                read_u32_le(data, &mut pos),
                read_f64_le(data, &mut pos),
            ) else {
                break;
            };
            if !val.is_finite() {
                continue;
            }
            if let Some(st) = self.controls.get_mut(id) {
                if st.kind == kind {
                    if kind == CTRL_BUTTON {
                        if val > 0.0 {
                            st.clicked = true;
                        }
                    } else {
                        st.value = val;
                    }
                }
            } else if self.controls.len() < MAX_CONTROLS {
                self.controls.insert(
                    id.to_string(),
                    ControlState {
                        kind,
                        value: val,
                        clicked: kind == CTRL_BUTTON && val > 0.0,
                        spec_emitted: false,
                    },
                );
            }
        }
    }

    fn alloc_id(&mut self) -> Option<i32> {
        let next = self.next_id.checked_add(1)?;
        let id = self.next_id;
        self.next_id = next;
        Some(id)
    }

    fn ensure_init(&mut self, default_w: i32, default_h: i32) {
        if !self.initialized {
            self.initialized = true;
            self.used = true;
            self.width = default_w.clamp(1, MAX_CANVAS_DIM);
            self.height = default_h.clamp(1, MAX_CANVAS_DIM);
            self.start_ms = now_ms();
            let (w, h) = (self.width, self.height);
            self.push_cmd(OP_INIT, 0, |p| {
                p.extend_from_slice(&w.to_le_bytes());
                p.extend_from_slice(&h.to_le_bytes());
                p.extend_from_slice(&0u32.to_le_bytes());
                p.extend_from_slice(&0u32.to_le_bytes());
            });
        }
    }

    fn push_cmd(&mut self, op: u16, flags: u16, write_payload: impl FnOnce(&mut Vec<u8>)) -> bool {
        if op != OP_INIT {
            self.ensure_init(640, 480);
        }
        self.used = true;
        if self.cmd_count >= MAX_CMDS_PER_FRAME || self.cmdbuf.len() >= MAX_CMDBUF_BYTES {
            self.warn_overflow();
            return false;
        }
        let start = self.cmdbuf.len();
        self.cmdbuf.extend_from_slice(&op.to_le_bytes());
        self.cmdbuf.extend_from_slice(&flags.to_le_bytes());
        self.cmdbuf.extend_from_slice(&0u32.to_le_bytes());
        let payload_start = self.cmdbuf.len();
        write_payload(&mut self.cmdbuf);
        let payload_len = self.cmdbuf.len() - payload_start;
        let pad = (4 - (payload_len & 3)) & 3;
        if self.cmdbuf.len() + pad > MAX_CMDBUF_BYTES {
            self.cmdbuf.truncate(start);
            self.warn_overflow();
            return false;
        }
        self.cmdbuf.resize(self.cmdbuf.len() + pad, 0);
        self.cmdbuf[start + 4..start + 8].copy_from_slice(&(payload_len as u32).to_le_bytes());
        self.cmd_count += 1;
        true
    }

    fn warn_overflow(&mut self) {
        if !self.overflow_warned {
            self.overflow_warned = true;
            crate::write_stderr_notice(
                "[playground] frame command buffer limit reached (24 MiB / 65536 cmds); excess commands dropped\n",
            );
        }
    }

    fn flush(&mut self, interactive: bool) {
        let total = self.cmdbuf.len() as u32;
        let frame_flags: u16 = if interactive {
            FRAME_FLAG_INTERACTIVE
        } else {
            0
        };
        self.cmdbuf[0..4].copy_from_slice(&PGFX_MAGIC.to_le_bytes());
        self.cmdbuf[4..6].copy_from_slice(&PGFX_VERSION.to_le_bytes());
        self.cmdbuf[6..8].copy_from_slice(&frame_flags.to_le_bytes());
        self.cmdbuf[8..12].copy_from_slice(&self.cmd_count.to_le_bytes());
        self.cmdbuf[12..16].copy_from_slice(&total.to_le_bytes());
        crate::submit_gfx_buffer(&self.cmdbuf);
        self.cmdbuf.truncate(16);
        self.cmdbuf[0..16].fill(0);
        self.cmd_count = 0;
        self.fill_cost = 0;
        self.text_bytes = 0;
    }

    fn charge_fill(&mut self, verts: u64) -> bool {
        let cost = self.fill_cost.saturating_add(verts * verts);
        if cost > MAX_FILL_COST_PER_FRAME {
            self.warn_budget("polygon fills");
            return false;
        }
        self.fill_cost = cost;
        true
    }

    fn charge_text(&mut self, len: usize) -> bool {
        let bytes = self.text_bytes.saturating_add(len);
        if bytes > MAX_TEXT_BYTES_PER_FRAME {
            self.warn_budget("text");
            return false;
        }
        self.text_bytes = bytes;
        true
    }

    fn warn_budget(&mut self, what: &str) {
        if !self.budget_warned {
            self.budget_warned = true;
            crate::write_stderr_notice(&format!(
                "[playground] a frame's {what} exceed its budget (polygon fills: \
                 {MAX_FILL_COST_PER_FRAME} for the sum of the squared vertex counts; \
                 text: {MAX_TEXT_BYTES_PER_FRAME} bytes); the excess is dropped\n"
            ));
        }
    }

    fn read_mat4_or_identity(ptr: u64, mem: &dyn ProgramMemory) -> Result<[u8; 64], C5Error> {
        if ptr == 0 {
            let mut out = [0u8; 64];
            for (i, f) in IDENTITY_MAT4.iter().enumerate() {
                out[i * 4..i * 4 + 4].copy_from_slice(&f.to_le_bytes());
            }
            return Ok(out);
        }
        let bytes = mem.read_bytes(ptr, 64)?;
        let mut out = [0u8; 64];
        out.copy_from_slice(&bytes);
        Ok(out)
    }

    fn read_pixels_as_rgba8(
        ptr: u64,
        w: i32,
        h: i32,
        stride_bytes: i32,
        fmt: i32,
        mem: &dyn ProgramMemory,
    ) -> Result<Vec<u8>, C5Error> {
        let (wu, hu) = (w as usize, h as usize);
        let bpp = match fmt {
            PIXFMT_RGBA8 | PIXFMT_XRGB8 => 4usize,
            PIXFMT_RGB8 => 3usize,
            PIXFMT_R8 => 1usize,
            _ => {
                return Err(C5Error::Runtime(format!("pg: unknown pixel format {fmt}")));
            }
        };
        let row_bytes = wu
            .checked_mul(bpp)
            .ok_or_else(|| C5Error::Runtime("pg: pixel row size overflow".to_string()))?;
        let stride = if stride_bytes <= 0 {
            row_bytes
        } else {
            let s = stride_bytes as usize;
            if s < row_bytes {
                return Err(C5Error::Runtime(format!(
                    "pg: stride {s} is smaller than row size {row_bytes}"
                )));
            }
            s
        };
        let src_total = if hu == 0 {
            0
        } else {
            (hu - 1)
                .checked_mul(stride)
                .and_then(|v| v.checked_add(row_bytes))
                .ok_or_else(|| C5Error::Runtime("pg: pixel buffer size overflow".to_string()))?
        };
        let src = mem.read_bytes(ptr, src_total)?;
        let dst_len = wu
            .checked_mul(hu)
            .and_then(|n| n.checked_mul(4))
            .ok_or_else(|| C5Error::Runtime("pg: RGBA buffer size overflow".to_string()))?;
        let mut out = Vec::with_capacity(dst_len);
        for row in 0..hu {
            let rstart = row * stride;
            let row_slice = &src[rstart..rstart + row_bytes];
            match fmt {
                PIXFMT_RGBA8 => out.extend_from_slice(row_slice),
                PIXFMT_XRGB8 => {
                    for &px in row_slice.as_chunks::<4>().0 {
                        let v = u32::from_le_bytes(px);
                        out.push(((v >> 16) & 0xFF) as u8);
                        out.push(((v >> 8) & 0xFF) as u8);
                        out.push((v & 0xFF) as u8);
                        out.push(255);
                    }
                }
                PIXFMT_RGB8 => {
                    for &px in row_slice.as_chunks::<3>().0 {
                        out.push(px[0]);
                        out.push(px[1]);
                        out.push(px[2]);
                        out.push(255);
                    }
                }
                PIXFMT_R8 => {
                    for &l in row_slice {
                        out.extend_from_slice(&[l, l, l, 255]);
                    }
                }
                _ => unreachable!(),
            }
        }
        Ok(out)
    }

    fn emit_control_spec(&mut self, spec: &ControlSpec<'_>, val: f64) {
        self.push_cmd(OP_CONTROL_SPEC, 0, |p| {
            p.extend_from_slice(&spec.kind.to_le_bytes());
            p.extend_from_slice(&spec.min_v.to_le_bytes());
            p.extend_from_slice(&spec.max_v.to_le_bytes());
            p.extend_from_slice(&val.to_le_bytes());
            p.extend_from_slice(&spec.step.to_le_bytes());
            p.extend_from_slice(&(spec.id.len() as u32).to_le_bytes());
            p.extend_from_slice(&(spec.label.len() as u32).to_le_bytes());
            p.extend_from_slice(&(spec.opts.len() as u32).to_le_bytes());
            p.extend_from_slice(spec.id.as_bytes());
            p.extend_from_slice(spec.label.as_bytes());
            p.extend_from_slice(spec.opts.as_bytes());
        });
    }

    fn register_or_read_control(&mut self, spec: ControlSpec<'_>) -> (f64, bool) {
        if spec.id.is_empty() {
            return (spec.def_v, false);
        }
        if let Some(st) = self.controls.get_mut(spec.id)
            && st.kind == spec.kind
        {
            let val = st.value;
            let clicked = st.clicked;
            st.clicked = false;
            let need_spec = !st.spec_emitted;
            st.spec_emitted = true;
            if need_spec {
                self.emit_control_spec(&spec, val);
            }
            return (val, clicked);
        }
        if self.controls.contains_key(spec.id) || self.controls.len() < MAX_CONTROLS {
            self.controls.insert(
                spec.id.to_string(),
                ControlState {
                    kind: spec.kind,
                    value: spec.def_v,
                    clicked: false,
                    spec_emitted: true,
                },
            );
            self.emit_control_spec(&spec, spec.def_v);
        }
        (spec.def_v, false)
    }

    /// Calls the function `name` of `<playground.h>`, one of [`FUNCTIONS`].
    pub(crate) fn call(
        &mut self,
        name: &str,
        args: &[i64],
        mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let Some(&(_, _, handler)) = FUNCTIONS.iter().find(|(n, ..)| *n == name) else {
            return Err(C5Error::Runtime(format!("pg: unknown function `{name}`")));
        };
        handler(self, &Args { name, args }, mem)
    }

    /// Calls `FUNCTIONS[index]` with the arguments at the start of `slots`,
    /// as the numbers a Wasm import receives, and leaves its result in
    /// `slots[0]`. A pointer is an address of the calling program's memory.
    pub(crate) fn call_numeric(
        &mut self,
        index: usize,
        slots: &mut [f64; MAX_ARGS],
        mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let Some(&(name, signature, handler)) = FUNCTIONS.get(index) else {
            return Err(C5Error::Runtime(format!("pg: no function {index}")));
        };
        let (params, result) = signature.split_once(':').unwrap_or((signature, "v"));
        let mut args = [0i64; MAX_ARGS];
        for ((arg, slot), kind) in args.iter_mut().zip(slots.iter()).zip(params.bytes()) {
            *arg = match kind {
                b'f' => vm_ret_f32(*slot as f32),
                b'd' => vm_ret_f64(*slot),
                b'p' => i64::from(*slot as i64 as u32),
                _ => *slot as i64,
            };
        }
        let args = &args[..params.len()];
        let done = handler(self, &Args { name, args }, mem)?;
        if let HostCall::Return(raw) = done {
            slots[0] = match result {
                "f" => f64::from(vm_arg_f32(raw)),
                "d" => vm_arg_f64(raw),
                "u" => f64::from(raw as u32),
                _ => f64::from(raw as i32),
            };
        }
        Ok(done)
    }

    /// The names of [`FUNCTIONS`], in order.
    pub(crate) fn function_names() -> Vec<&'static str> {
        FUNCTIONS.iter().map(|(n, ..)| *n).collect()
    }
}

/// The handler of a function of `<playground.h>`.
type Handler =
    fn(&mut PlaygroundGfx, &Args<'_>, &mut dyn ProgramMemory) -> Result<HostCall, C5Error>;

/// The functions of `<playground.h>` the module supplies, the types of their
/// parameters and result, and their handlers. A type is `p` for a pointer,
/// `i` for `int32_t` or `uint32_t`, `f` for `float`, `d` for `double`; a
/// result is also `u` for `uint32_t` or `v` for none.
const FUNCTIONS: &[(&str, &str, Handler)] = &[
    ("pg_init", "iip:i", PlaygroundGfx::pg_init),
    ("pg_init_ex", "iipi:i", PlaygroundGfx::pg_init),
    ("pg_frame", ":i", PlaygroundGfx::pg_frame),
    ("pg_present", ":v", PlaygroundGfx::pg_present),
    ("pg_width", ":i", PlaygroundGfx::pg_width),
    ("pg_height", ":i", PlaygroundGfx::pg_height),
    ("pg_time", ":d", PlaygroundGfx::pg_time),
    ("pg_dt", ":f", PlaygroundGfx::pg_dt),
    ("pg_caps", ":u", PlaygroundGfx::pg_caps),
    ("pg_key_down", "i:i", PlaygroundGfx::pg_key_down),
    ("pg_key_pressed", "i:i", PlaygroundGfx::pg_key_pressed),
    ("pg_key_released", "i:i", PlaygroundGfx::pg_key_released),
    ("pg_mouse", "ppp:v", PlaygroundGfx::pg_mouse),
    ("pg_mouse_delta", "ppp:v", PlaygroundGfx::pg_mouse_delta),
    ("pg_poll_event", "p:i", PlaygroundGfx::pg_poll_event),
    ("pg_slider_f", "ppffff:f", PlaygroundGfx::pg_slider_f),
    ("pg_slider_i", "ppiii:i", PlaygroundGfx::pg_slider_i),
    ("pg_checkbox", "ppi:i", PlaygroundGfx::pg_checkbox),
    ("pg_button", "pp:i", PlaygroundGfx::pg_button),
    ("pg_select", "pppi:i", PlaygroundGfx::pg_select),
    ("pg_blit", "pii:v", PlaygroundGfx::pg_blit),
    ("pg_blit_ex", "piiiiffffi:v", PlaygroundGfx::pg_blit_ex),
    ("pg_tex_create", "iiiip:i", PlaygroundGfx::pg_tex_create),
    ("pg_tex_update", "iiiiiip:v", PlaygroundGfx::pg_tex_update),
    ("pg_tex_destroy", "i:v", PlaygroundGfx::pg_tex_destroy),
    ("pg_clear", "i:v", PlaygroundGfx::pg_clear),
    ("pg_save", ":v", PlaygroundGfx::pg_save),
    ("pg_restore", ":v", PlaygroundGfx::pg_restore),
    ("pg_translate", "ff:v", PlaygroundGfx::pg_translate),
    ("pg_rotate", "f:v", PlaygroundGfx::pg_rotate),
    ("pg_scale", "ff:v", PlaygroundGfx::pg_scale),
    ("pg_clip", "ffff:v", PlaygroundGfx::pg_clip),
    ("pg_unclip", ":v", PlaygroundGfx::pg_unclip),
    ("pg_blend", "i:v", PlaygroundGfx::pg_blend),
    ("pg_rect", "ffffi:v", PlaygroundGfx::pg_rect),
    ("pg_rect_stroke", "fffffi:v", PlaygroundGfx::pg_rect_stroke),
    ("pg_circle", "fffi:v", PlaygroundGfx::pg_circle),
    (
        "pg_circle_stroke",
        "ffffi:v",
        PlaygroundGfx::pg_circle_stroke,
    ),
    ("pg_line", "fffffi:v", PlaygroundGfx::pg_line),
    ("pg_tri", "ffffffi:v", PlaygroundGfx::pg_tri),
    ("pg_poly", "piif:v", PlaygroundGfx::pg_poly),
    ("pg_quads_2d", "pii:v", PlaygroundGfx::pg_quads_2d),
    ("pg_sprite", "iffffffffi:v", PlaygroundGfx::pg_sprite),
    ("pg_text", "fffip:v", PlaygroundGfx::pg_text),
    ("pg_3d_begin", "pp:v", PlaygroundGfx::pg_3d_begin),
    ("pg_3d_end", ":v", PlaygroundGfx::pg_3d_end),
    ("pg_3d_clear_depth", ":v", PlaygroundGfx::pg_3d_clear_depth),
    ("pg_3d_state", "i:v", PlaygroundGfx::pg_3d_state),
    ("pg_3d_ambient", "fff:v", PlaygroundGfx::pg_3d_ambient),
    ("pg_3d_light", "iifffffff:v", PlaygroundGfx::pg_3d_light),
    ("pg_3d_material", "iffi:v", PlaygroundGfx::pg_3d_material),
    ("pg_mesh_create", "pipii:i", PlaygroundGfx::pg_mesh_create),
    ("pg_mesh_update", "ipipi:v", PlaygroundGfx::pg_mesh_update),
    ("pg_mesh_destroy", "i:v", PlaygroundGfx::pg_mesh_destroy),
    ("pg_draw_mesh", "ipi:v", PlaygroundGfx::pg_draw_mesh),
    (
        "pg_draw_verts_3d",
        "pipi:v",
        PlaygroundGfx::pg_draw_verts_3d,
    ),
    ("pg_shader_create", "pp:i", PlaygroundGfx::pg_shader_create),
    ("pg_shader_use", "i:v", PlaygroundGfx::pg_shader_use),
    ("pg_shader_destroy", "i:v", PlaygroundGfx::pg_shader_destroy),
    (
        "pg_draw_fullscreen",
        ":v",
        PlaygroundGfx::pg_draw_fullscreen,
    ),
    ("pg_uniform_f", "ippi:v", PlaygroundGfx::pg_uniform_f),
    ("pg_uniform_i", "ipi:v", PlaygroundGfx::pg_uniform_i),
    ("pg_uniform_tex", "ipii:v", PlaygroundGfx::pg_uniform_tex),
    ("pg_target_create", "iii:i", PlaygroundGfx::pg_target_create),
    ("pg_target_bind", "i:v", PlaygroundGfx::pg_target_bind),
    ("pg_target_tex", "i:i", PlaygroundGfx::pg_target_tex),
    ("pg_target_destroy", "i:v", PlaygroundGfx::pg_target_destroy),
];

/// The arguments of a host call, in register form.
struct Args<'a> {
    name: &'a str,
    args: &'a [i64],
}

impl Args<'_> {
    fn arg(&self, i: usize) -> Result<i64, C5Error> {
        let name = self.name;
        (self.args.get(i).copied())
            .ok_or_else(|| C5Error::Runtime(format!("pg: {name}: missing argument {i}")))
    }
    fn arg_i32(&self, i: usize) -> Result<i32, C5Error> {
        Ok(self.arg(i)? as i32)
    }
    fn arg_u32(&self, i: usize) -> Result<u32, C5Error> {
        Ok(self.arg(i)? as u32)
    }
    fn arg_f32(&self, i: usize) -> Result<f32, C5Error> {
        Ok(vm_arg_f32(self.arg(i)?))
    }
}

/// The NUL-terminated string at `addr`, at most `max_len` bytes; empty for null.
fn read_opt_str(addr: u64, max_len: usize, mem: &dyn ProgramMemory) -> Result<String, C5Error> {
    if addr == 0 {
        return Ok(String::new());
    }
    let bytes = mem.read_cstring(addr, max_len)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

impl PlaygroundGfx {
    // The canvas, frames and time.
    fn pg_init(
        &mut self,
        args: &Args<'_>,
        mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let raw_w = args.arg_i32(0)?;
        let raw_h = args.arg_i32(1)?;
        let title = read_opt_str(args.arg(2)? as u64, 256, mem)?;
        let flags = if args.name == "pg_init_ex" {
            args.arg_u32(3)?
        } else {
            0
        };
        let w = if raw_w <= 0 {
            640
        } else {
            raw_w.clamp(1, MAX_CANVAS_DIM)
        };
        let h = if raw_h <= 0 {
            480
        } else {
            raw_h.clamp(1, MAX_CANVAS_DIM)
        };
        self.initialized = true;
        self.used = true;
        self.width = w;
        self.height = h;
        self.start_ms = now_ms();
        self.push_cmd(OP_INIT, 0, |p| {
            p.extend_from_slice(&w.to_le_bytes());
            p.extend_from_slice(&h.to_le_bytes());
            p.extend_from_slice(&flags.to_le_bytes());
            p.extend_from_slice(&(title.len() as u32).to_le_bytes());
            p.extend_from_slice(title.as_bytes());
        });
        Ok(HostCall::Return(1))
    }

    fn pg_frame(
        &mut self,
        _args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        self.ensure_init(640, 480);
        self.flush(true);
        Ok(HostCall::Suspend(SUSP_WAIT_FRAME))
    }

    fn pg_present(
        &mut self,
        _args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        self.ensure_init(640, 480);
        self.flush(false);
        if self.suspendable {
            return Ok(HostCall::Suspend(SUSP_PRESENT));
        }
        Ok(HostCall::Return(0))
    }

    fn pg_width(
        &mut self,
        _args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        Ok(HostCall::Return(i64::from(self.width)))
    }

    fn pg_height(
        &mut self,
        _args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        Ok(HostCall::Return(i64::from(self.height)))
    }

    fn pg_time(
        &mut self,
        _args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let t = if self.has_host_time {
            self.time_s
        } else {
            ((now_ms() - self.start_ms).max(0.0)) * 0.001
        };
        Ok(HostCall::Return(vm_ret_f64(t)))
    }

    fn pg_dt(
        &mut self,
        _args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        Ok(HostCall::Return(vm_ret_f32(self.dt_s)))
    }

    fn pg_caps(
        &mut self,
        _args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        Ok(HostCall::Return(i64::from(self.caps)))
    }

    // Input and events.
    fn pg_key_down(
        &mut self,
        args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let k = args.arg_i32(0)?;
        Ok(HostCall::Return(i64::from(self.keys_down.contains(&k))))
    }

    fn pg_key_pressed(
        &mut self,
        args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let k = args.arg_i32(0)?;
        Ok(HostCall::Return(i64::from(self.keys_pressed.contains(&k))))
    }

    fn pg_key_released(
        &mut self,
        args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let k = args.arg_i32(0)?;
        Ok(HostCall::Return(i64::from(self.keys_released.contains(&k))))
    }

    fn pg_mouse(
        &mut self,
        args: &Args<'_>,
        mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let (px, py, pb) = (
            args.arg(0)? as u64,
            args.arg(1)? as u64,
            args.arg(2)? as u64,
        );
        if px != 0 {
            mem.write_bytes(px, &self.mouse_x.to_le_bytes())?;
        }
        if py != 0 {
            mem.write_bytes(py, &self.mouse_y.to_le_bytes())?;
        }
        if pb != 0 {
            mem.write_bytes(pb, &self.mouse_buttons.to_le_bytes())?;
        }
        Ok(HostCall::Return(0))
    }

    fn pg_mouse_delta(
        &mut self,
        args: &Args<'_>,
        mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let (pdx, pdy, pw) = (
            args.arg(0)? as u64,
            args.arg(1)? as u64,
            args.arg(2)? as u64,
        );
        if pdx != 0 {
            mem.write_bytes(pdx, &self.mouse_dx.to_le_bytes())?;
        }
        if pdy != 0 {
            mem.write_bytes(pdy, &self.mouse_dy.to_le_bytes())?;
        }
        if pw != 0 {
            mem.write_bytes(pw, &self.mouse_wheel.to_le_bytes())?;
        }
        Ok(HostCall::Return(0))
    }

    fn pg_poll_event(
        &mut self,
        args: &Args<'_>,
        mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let out_ptr = args.arg(0)? as u64;
        if let Some(ev) = self.events.pop_front() {
            if out_ptr != 0 {
                mem.write_bytes(out_ptr, &ev)?;
            }
            Ok(HostCall::Return(1))
        } else {
            if out_ptr != 0 {
                mem.write_bytes(out_ptr, &[0u8; 32])?;
            }
            Ok(HostCall::Return(0))
        }
    }

    // Controls on the page beside the canvas.
    fn pg_slider_f(
        &mut self,
        args: &Args<'_>,
        mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let id = read_opt_str(args.arg(0)? as u64, 64, mem)?;
        let label = read_opt_str(args.arg(1)? as u64, 128, mem)?;
        let a = finite_f64(f64::from(args.arg_f32(2)?), 0.0);
        let b = finite_f64(f64::from(args.arg_f32(3)?), 1.0);
        let (min_v, max_v) = if a <= b { (a, b) } else { (b, a) };
        let def_v = finite_f64(f64::from(args.arg_f32(4)?), min_v).clamp(min_v, max_v);
        let step = finite_f64(f64::from(args.arg_f32(5)?), 0.01).max(0.0);
        let (val, _) = self.register_or_read_control(ControlSpec {
            id: &id,
            label: &label,
            opts: "",
            kind: CTRL_SLIDER_F,
            min_v,
            max_v,
            def_v,
            step,
        });
        let clamped = finite_f64(val, def_v).clamp(min_v, max_v);
        Ok(HostCall::Return(vm_ret_f32(clamped as f32)))
    }

    fn pg_slider_i(
        &mut self,
        args: &Args<'_>,
        mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let id = read_opt_str(args.arg(0)? as u64, 64, mem)?;
        let label = read_opt_str(args.arg(1)? as u64, 128, mem)?;
        let a = args.arg_i32(2)?;
        let b = args.arg_i32(3)?;
        let (min_v, max_v) = if a <= b { (a, b) } else { (b, a) };
        let def_v = args.arg_i32(4)?.clamp(min_v, max_v);
        let (val, _) = self.register_or_read_control(ControlSpec {
            id: &id,
            label: &label,
            opts: "",
            kind: CTRL_SLIDER_I,
            min_v: f64::from(min_v),
            max_v: f64::from(max_v),
            def_v: f64::from(def_v),
            step: 1.0,
        });
        let iv = (finite_f64(val, f64::from(def_v)).round() as i32).clamp(min_v, max_v);
        Ok(HostCall::Return(i64::from(iv)))
    }

    fn pg_checkbox(
        &mut self,
        args: &Args<'_>,
        mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let id = read_opt_str(args.arg(0)? as u64, 64, mem)?;
        let label = read_opt_str(args.arg(1)? as u64, 128, mem)?;
        let def_v = if args.arg_i32(2)? != 0 { 1.0 } else { 0.0 };
        let (val, _) = self.register_or_read_control(ControlSpec {
            id: &id,
            label: &label,
            opts: "",
            kind: CTRL_CHECKBOX,
            min_v: 0.0,
            max_v: 1.0,
            def_v,
            step: 1.0,
        });
        Ok(HostCall::Return(if val != 0.0 { 1 } else { 0 }))
    }

    fn pg_button(
        &mut self,
        args: &Args<'_>,
        mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let id = read_opt_str(args.arg(0)? as u64, 64, mem)?;
        let label = read_opt_str(args.arg(1)? as u64, 128, mem)?;
        let (_, clicked) = self.register_or_read_control(ControlSpec {
            id: &id,
            label: &label,
            opts: "",
            kind: CTRL_BUTTON,
            min_v: 0.0,
            max_v: 1.0,
            def_v: 0.0,
            step: 1.0,
        });
        Ok(HostCall::Return(i64::from(clicked)))
    }

    fn pg_select(
        &mut self,
        args: &Args<'_>,
        mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let id = read_opt_str(args.arg(0)? as u64, 64, mem)?;
        let label = read_opt_str(args.arg(1)? as u64, 128, mem)?;
        let opts = read_opt_str(args.arg(2)? as u64, 512, mem)?;
        let opt_count = opts.split(',').count().max(1) as i32;
        let def_idx = args.arg_i32(3)?.clamp(0, opt_count - 1);
        let (val, _) = self.register_or_read_control(ControlSpec {
            id: &id,
            label: &label,
            opts: &opts,
            kind: CTRL_SELECT,
            min_v: 0.0,
            max_v: f64::from(opt_count - 1),
            def_v: f64::from(def_idx),
            step: 1.0,
        });
        let iv = (finite_f64(val, f64::from(def_idx)).round() as i32).clamp(0, opt_count - 1);
        Ok(HostCall::Return(i64::from(iv)))
    }

    // Pixel buffers and textures.
    fn pg_blit(
        &mut self,
        args: &Args<'_>,
        mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let ptr = args.arg(0)? as u64;
        let w = args.arg_i32(1)?;
        let h = args.arg_i32(2)?;
        if w <= 0 || h <= 0 || w > MAX_CANVAS_DIM || h > MAX_CANVAS_DIM {
            return Ok(HostCall::Return(0));
        }
        self.ensure_init(w, h);
        let rgba = Self::read_pixels_as_rgba8(ptr, w, h, 0, PIXFMT_RGBA8, mem)?;
        let (dw, dh) = (self.width as f32, self.height as f32);
        self.push_cmd(OP_BLIT, 0, |p| {
            p.extend_from_slice(&w.to_le_bytes());
            p.extend_from_slice(&h.to_le_bytes());
            p.extend_from_slice(&0i32.to_le_bytes());
            p.extend_from_slice(&0.0f32.to_le_bytes());
            p.extend_from_slice(&0.0f32.to_le_bytes());
            p.extend_from_slice(&dw.to_le_bytes());
            p.extend_from_slice(&dh.to_le_bytes());
            p.extend_from_slice(&rgba);
        });
        Ok(HostCall::Return(0))
    }

    fn pg_blit_ex(
        &mut self,
        args: &Args<'_>,
        mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let ptr = args.arg(0)? as u64;
        let w = args.arg_i32(1)?;
        let h = args.arg_i32(2)?;
        let stride = args.arg_i32(3)?;
        let fmt = args.arg_i32(4)?;
        let dx = args.arg_f32(5)?;
        let dy = args.arg_f32(6)?;
        let dw = args.arg_f32(7)?;
        let dh = args.arg_f32(8)?;
        let filter = args.arg_i32(9)?;
        if w <= 0 || h <= 0 || w > MAX_CANVAS_DIM || h > MAX_CANVAS_DIM {
            return Ok(HostCall::Return(0));
        }
        self.ensure_init(w, h);
        let rgba = Self::read_pixels_as_rgba8(ptr, w, h, stride, fmt, mem)?;
        self.push_cmd(OP_BLIT, 0, |p| {
            p.extend_from_slice(&w.to_le_bytes());
            p.extend_from_slice(&h.to_le_bytes());
            p.extend_from_slice(&filter.to_le_bytes());
            p.extend_from_slice(&dx.to_le_bytes());
            p.extend_from_slice(&dy.to_le_bytes());
            p.extend_from_slice(&dw.to_le_bytes());
            p.extend_from_slice(&dh.to_le_bytes());
            p.extend_from_slice(&rgba);
        });
        Ok(HostCall::Return(0))
    }

    fn pg_tex_create(
        &mut self,
        args: &Args<'_>,
        mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let w = args.arg_i32(0)?;
        let h = args.arg_i32(1)?;
        let fmt = args.arg_i32(2)?;
        let filter = args.arg_i32(3)?;
        let ptr = args.arg(4)? as u64;
        if w <= 0 || h <= 0 || w > MAX_CANVAS_DIM || h > MAX_CANVAS_DIM {
            return Ok(HostCall::Return(0));
        }
        let bytes_needed = (w as usize) * (h as usize) * 4;
        if self.textures.len() >= MAX_TEXTURES
            || self.tex_bytes.saturating_add(bytes_needed) > MAX_TEX_BYTES
        {
            return Ok(HostCall::Return(0));
        }
        let pixels = if ptr != 0 {
            Some(Self::read_pixels_as_rgba8(ptr, w, h, 0, fmt, mem)?)
        } else {
            None
        };
        let Some(id) = self.alloc_id() else {
            return Ok(HostCall::Return(0));
        };
        if !self.push_cmd(OP_TEX_CREATE, 0, |p| {
            p.extend_from_slice(&id.to_le_bytes());
            p.extend_from_slice(&w.to_le_bytes());
            p.extend_from_slice(&h.to_le_bytes());
            p.extend_from_slice(&filter.to_le_bytes());
            p.extend_from_slice(&(u32::from(pixels.is_some())).to_le_bytes());
            if let Some(px) = pixels {
                p.extend_from_slice(&px);
            }
        }) {
            return Ok(HostCall::Return(0));
        }
        self.textures.insert(
            id,
            TexEntry {
                w,
                h,
                bytes: bytes_needed,
                owned_by_target: false,
            },
        );
        self.tex_bytes += bytes_needed;
        Ok(HostCall::Return(i64::from(id)))
    }

    fn pg_tex_update(
        &mut self,
        args: &Args<'_>,
        mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let id = args.arg_i32(0)?;
        let x = args.arg_i32(1)?;
        let y = args.arg_i32(2)?;
        let w = args.arg_i32(3)?;
        let h = args.arg_i32(4)?;
        let fmt = args.arg_i32(5)?;
        let ptr = args.arg(6)? as u64;
        let Some(entry) = self.textures.get(&id) else {
            return Ok(HostCall::Return(0));
        };
        if x < 0
            || y < 0
            || w <= 0
            || h <= 0
            || x.saturating_add(w) > entry.w
            || y.saturating_add(h) > entry.h
            || ptr == 0
        {
            return Ok(HostCall::Return(0));
        }
        let rgba = Self::read_pixels_as_rgba8(ptr, w, h, 0, fmt, mem)?;
        self.push_cmd(OP_TEX_UPDATE, 0, |p| {
            p.extend_from_slice(&id.to_le_bytes());
            p.extend_from_slice(&x.to_le_bytes());
            p.extend_from_slice(&y.to_le_bytes());
            p.extend_from_slice(&w.to_le_bytes());
            p.extend_from_slice(&h.to_le_bytes());
            p.extend_from_slice(&rgba);
        });
        Ok(HostCall::Return(0))
    }

    fn pg_tex_destroy(
        &mut self,
        args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let id = args.arg_i32(0)?;
        if self.textures.get(&id).is_some_and(|e| !e.owned_by_target)
            && self.push_cmd(OP_TEX_DESTROY, 0, |p| {
                p.extend_from_slice(&id.to_le_bytes());
            })
            && let Some(entry) = self.textures.remove(&id)
        {
            self.tex_bytes = self.tex_bytes.saturating_sub(entry.bytes);
        }
        Ok(HostCall::Return(0))
    }

    // 2D drawing.
    fn pg_clear(
        &mut self,
        args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let rgba = args.arg_u32(0)?;
        self.push_cmd(OP_CLEAR, 0, |p| p.extend_from_slice(&rgba.to_le_bytes()));
        Ok(HostCall::Return(0))
    }

    fn pg_save(
        &mut self,
        _args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        self.push_cmd(OP_SAVE, 0, |_| {});
        Ok(HostCall::Return(0))
    }

    fn pg_restore(
        &mut self,
        _args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        self.push_cmd(OP_RESTORE, 0, |_| {});
        Ok(HostCall::Return(0))
    }

    fn pg_translate(
        &mut self,
        args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let (x, y) = (args.arg_f32(0)?, args.arg_f32(1)?);
        self.push_cmd(OP_TRANSLATE, 0, |p| {
            p.extend_from_slice(&x.to_le_bytes());
            p.extend_from_slice(&y.to_le_bytes());
        });
        Ok(HostCall::Return(0))
    }

    fn pg_rotate(
        &mut self,
        args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let rad = args.arg_f32(0)?;
        self.push_cmd(OP_ROTATE, 0, |p| p.extend_from_slice(&rad.to_le_bytes()));
        Ok(HostCall::Return(0))
    }

    fn pg_scale(
        &mut self,
        args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let (sx, sy) = (args.arg_f32(0)?, args.arg_f32(1)?);
        self.push_cmd(OP_SCALE, 0, |p| {
            p.extend_from_slice(&sx.to_le_bytes());
            p.extend_from_slice(&sy.to_le_bytes());
        });
        Ok(HostCall::Return(0))
    }

    fn pg_clip(
        &mut self,
        args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let (x, y, w, h) = (
            args.arg_f32(0)?,
            args.arg_f32(1)?,
            args.arg_f32(2)?,
            args.arg_f32(3)?,
        );
        self.push_cmd(OP_CLIP, 0, |p| {
            for f in [x, y, w, h] {
                p.extend_from_slice(&f.to_le_bytes());
            }
        });
        Ok(HostCall::Return(0))
    }

    fn pg_unclip(
        &mut self,
        _args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        self.push_cmd(OP_UNCLIP, 0, |_| {});
        Ok(HostCall::Return(0))
    }

    fn pg_blend(
        &mut self,
        args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let mode = args.arg_i32(0)?;
        self.push_cmd(OP_BLEND, 0, |p| p.extend_from_slice(&mode.to_le_bytes()));
        Ok(HostCall::Return(0))
    }

    fn pg_rect(
        &mut self,
        args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let (x, y, w, h, rgba) = (
            args.arg_f32(0)?,
            args.arg_f32(1)?,
            args.arg_f32(2)?,
            args.arg_f32(3)?,
            args.arg_u32(4)?,
        );
        self.push_cmd(OP_RECT, 0, |p| {
            for f in [x, y, w, h] {
                p.extend_from_slice(&f.to_le_bytes());
            }
            p.extend_from_slice(&rgba.to_le_bytes());
        });
        Ok(HostCall::Return(0))
    }

    fn pg_rect_stroke(
        &mut self,
        args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let (x, y, w, h, lw, rgba) = (
            args.arg_f32(0)?,
            args.arg_f32(1)?,
            args.arg_f32(2)?,
            args.arg_f32(3)?,
            args.arg_f32(4)?,
            args.arg_u32(5)?,
        );
        self.push_cmd(OP_RECT_STROKE, 0, |p| {
            for f in [x, y, w, h, lw] {
                p.extend_from_slice(&f.to_le_bytes());
            }
            p.extend_from_slice(&rgba.to_le_bytes());
        });
        Ok(HostCall::Return(0))
    }

    fn pg_circle(
        &mut self,
        args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let (cx, cy, r, rgba) = (
            args.arg_f32(0)?,
            args.arg_f32(1)?,
            args.arg_f32(2)?,
            args.arg_u32(3)?,
        );
        self.push_cmd(OP_CIRCLE, 0, |p| {
            for f in [cx, cy, r] {
                p.extend_from_slice(&f.to_le_bytes());
            }
            p.extend_from_slice(&rgba.to_le_bytes());
        });
        Ok(HostCall::Return(0))
    }

    fn pg_circle_stroke(
        &mut self,
        args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let (cx, cy, r, lw, rgba) = (
            args.arg_f32(0)?,
            args.arg_f32(1)?,
            args.arg_f32(2)?,
            args.arg_f32(3)?,
            args.arg_u32(4)?,
        );
        self.push_cmd(OP_CIRCLE_STROKE, 0, |p| {
            for f in [cx, cy, r, lw] {
                p.extend_from_slice(&f.to_le_bytes());
            }
            p.extend_from_slice(&rgba.to_le_bytes());
        });
        Ok(HostCall::Return(0))
    }

    fn pg_line(
        &mut self,
        args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let (x0, y0, x1, y1, lw, rgba) = (
            args.arg_f32(0)?,
            args.arg_f32(1)?,
            args.arg_f32(2)?,
            args.arg_f32(3)?,
            args.arg_f32(4)?,
            args.arg_u32(5)?,
        );
        self.push_cmd(OP_LINE, 0, |p| {
            for f in [x0, y0, x1, y1, lw] {
                p.extend_from_slice(&f.to_le_bytes());
            }
            p.extend_from_slice(&rgba.to_le_bytes());
        });
        Ok(HostCall::Return(0))
    }

    fn pg_tri(
        &mut self,
        args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let (x0, y0, x1, y1, x2, y2, rgba) = (
            args.arg_f32(0)?,
            args.arg_f32(1)?,
            args.arg_f32(2)?,
            args.arg_f32(3)?,
            args.arg_f32(4)?,
            args.arg_f32(5)?,
            args.arg_u32(6)?,
        );
        self.push_cmd(OP_TRI, 0, |p| {
            for f in [x0, y0, x1, y1, x2, y2] {
                p.extend_from_slice(&f.to_le_bytes());
            }
            p.extend_from_slice(&rgba.to_le_bytes());
        });
        Ok(HostCall::Return(0))
    }

    fn pg_poly(
        &mut self,
        args: &Args<'_>,
        mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let ptr = args.arg(0)? as u64;
        let count = args.arg_i32(1)?;
        let rgba = args.arg_u32(2)?;
        let stroke_w = args.arg_f32(3)?;
        if count <= 1 || count as usize > MAX_POLY_VERTS || ptr == 0 {
            return Ok(HostCall::Return(0));
        }
        // The page fills a polygon whose stroke width is not positive.
        let fills = stroke_w.is_nan() || stroke_w <= 0.0;
        if fills && !self.charge_fill(count as u64) {
            return Ok(HostCall::Return(0));
        }
        let bytes = mem.read_bytes(ptr, (count as usize) * 8)?.into_owned();
        self.push_cmd(OP_POLY, 0, |p| {
            p.extend_from_slice(&(count as u32).to_le_bytes());
            p.extend_from_slice(&rgba.to_le_bytes());
            p.extend_from_slice(&stroke_w.to_le_bytes());
            p.extend_from_slice(&bytes);
        });
        Ok(HostCall::Return(0))
    }

    fn pg_quads_2d(
        &mut self,
        args: &Args<'_>,
        mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let ptr = args.arg(0)? as u64;
        let count = args.arg_i32(1)?;
        let tex = args.arg_i32(2)?;
        if count <= 0 || count as usize > MAX_QUADS_VERTS || ptr == 0 {
            return Ok(HostCall::Return(0));
        }
        let bytes = mem.read_bytes(ptr, (count as usize) * 20)?.into_owned();
        self.push_cmd(OP_QUADS_2D, 0, |p| {
            p.extend_from_slice(&(count as u32).to_le_bytes());
            p.extend_from_slice(&tex.to_le_bytes());
            p.extend_from_slice(&bytes);
        });
        Ok(HostCall::Return(0))
    }

    fn pg_sprite(
        &mut self,
        args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let tex = args.arg_i32(0)?;
        let vals = [
            args.arg_f32(1)?,
            args.arg_f32(2)?,
            args.arg_f32(3)?,
            args.arg_f32(4)?,
            args.arg_f32(5)?,
            args.arg_f32(6)?,
            args.arg_f32(7)?,
            args.arg_f32(8)?,
        ];
        let tint = args.arg_u32(9)?;
        self.push_cmd(OP_SPRITE, 0, |p| {
            p.extend_from_slice(&tex.to_le_bytes());
            for f in vals {
                p.extend_from_slice(&f.to_le_bytes());
            }
            p.extend_from_slice(&tint.to_le_bytes());
        });
        Ok(HostCall::Return(0))
    }

    fn pg_text(
        &mut self,
        args: &Args<'_>,
        mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let (x, y, size, rgba) = (
            args.arg_f32(0)?,
            args.arg_f32(1)?,
            args.arg_f32(2)?,
            args.arg_u32(3)?,
        );
        let text = read_opt_str(args.arg(4)? as u64, MAX_TEXT_BYTES, mem)?;
        if text.is_empty() || !self.charge_text(text.len()) {
            return Ok(HostCall::Return(0));
        }
        self.push_cmd(OP_TEXT, 0, |p| {
            for f in [x, y, size] {
                p.extend_from_slice(&f.to_le_bytes());
            }
            p.extend_from_slice(&rgba.to_le_bytes());
            p.extend_from_slice(&(text.len() as u32).to_le_bytes());
            p.extend_from_slice(text.as_bytes());
        });
        Ok(HostCall::Return(0))
    }

    // The built-in 3D pipeline.
    fn pg_3d_begin(
        &mut self,
        args: &Args<'_>,
        mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let view = Self::read_mat4_or_identity(args.arg(0)? as u64, mem)?;
        let proj = Self::read_mat4_or_identity(args.arg(1)? as u64, mem)?;
        self.push_cmd(OP_BEGIN_3D, 0, |p| {
            p.extend_from_slice(&view);
            p.extend_from_slice(&proj);
        });
        Ok(HostCall::Return(0))
    }

    fn pg_3d_end(
        &mut self,
        _args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        self.push_cmd(OP_END_3D, 0, |_| {});
        Ok(HostCall::Return(0))
    }

    fn pg_3d_clear_depth(
        &mut self,
        _args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        self.push_cmd(OP_CLEAR_DEPTH, 0, |_| {});
        Ok(HostCall::Return(0))
    }

    fn pg_3d_state(
        &mut self,
        args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let flags = args.arg_u32(0)?;
        self.push_cmd(OP_STATE_3D, 0, |p| {
            p.extend_from_slice(&flags.to_le_bytes())
        });
        Ok(HostCall::Return(0))
    }

    fn pg_3d_ambient(
        &mut self,
        args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let (r, g, b) = (args.arg_f32(0)?, args.arg_f32(1)?, args.arg_f32(2)?);
        self.push_cmd(OP_AMBIENT_3D, 0, |p| {
            for f in [r, g, b] {
                p.extend_from_slice(&f.to_le_bytes());
            }
        });
        Ok(HostCall::Return(0))
    }

    fn pg_3d_light(
        &mut self,
        args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let slot = args.arg_i32(0)?;
        let ltype = args.arg_i32(1)?;
        let vals = [
            args.arg_f32(2)?,
            args.arg_f32(3)?,
            args.arg_f32(4)?,
            args.arg_f32(5)?,
            args.arg_f32(6)?,
            args.arg_f32(7)?,
            args.arg_f32(8)?,
        ];
        if !(0..4).contains(&slot) {
            return Ok(HostCall::Return(0));
        }
        self.push_cmd(OP_LIGHT_3D, 0, |p| {
            p.extend_from_slice(&slot.to_le_bytes());
            p.extend_from_slice(&ltype.to_le_bytes());
            for f in vals {
                p.extend_from_slice(&f.to_le_bytes());
            }
        });
        Ok(HostCall::Return(0))
    }

    fn pg_3d_material(
        &mut self,
        args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let rgba = args.arg_u32(0)?;
        let spec = args.arg_f32(1)?;
        let shininess = args.arg_f32(2)?;
        let tex = args.arg_i32(3)?;
        self.push_cmd(OP_MATERIAL_3D, 0, |p| {
            p.extend_from_slice(&rgba.to_le_bytes());
            p.extend_from_slice(&spec.to_le_bytes());
            p.extend_from_slice(&shininess.to_le_bytes());
            p.extend_from_slice(&tex.to_le_bytes());
        });
        Ok(HostCall::Return(0))
    }

    fn pg_mesh_create(
        &mut self,
        args: &Args<'_>,
        mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let vptr = args.arg(0)? as u64;
        let vcount = args.arg_i32(1)?;
        let iptr = args.arg(2)? as u64;
        let icount = args.arg_i32(3)?;
        let usage = args.arg_i32(4)?;
        if vcount <= 0
            || vcount as usize > MAX_MESH_VERTS
            || icount < 0
            || icount as usize > MAX_MESH_VERTS * 6
            || vptr == 0
        {
            return Ok(HostCall::Return(0));
        }
        let vbytes_len = (vcount as usize) * 36;
        let ibytes_len = if iptr != 0 && icount > 0 {
            (icount as usize) * 4
        } else {
            0
        };
        let total_bytes = vbytes_len.saturating_add(ibytes_len);
        if self.meshes.len() >= MAX_MESHES
            || total_bytes > MAX_CMDBUF_BYTES
            || self.mesh_bytes.saturating_add(total_bytes) > MAX_MESH_BYTES
        {
            return Ok(HostCall::Return(0));
        }
        let vbytes = mem.read_bytes(vptr, vbytes_len)?.into_owned();
        let ibytes = if ibytes_len > 0 {
            mem.read_bytes(iptr, ibytes_len)?.into_owned()
        } else {
            Vec::new()
        };
        let Some(id) = self.alloc_id() else {
            return Ok(HostCall::Return(0));
        };
        let eff_icount = (ibytes.len() / 4) as u32;
        if !self.push_cmd(OP_MESH_CREATE, 0, |p| {
            p.extend_from_slice(&id.to_le_bytes());
            p.extend_from_slice(&usage.to_le_bytes());
            p.extend_from_slice(&(vcount as u32).to_le_bytes());
            p.extend_from_slice(&eff_icount.to_le_bytes());
            p.extend_from_slice(&vbytes);
            p.extend_from_slice(&ibytes);
        }) {
            return Ok(HostCall::Return(0));
        }
        self.meshes.insert(id, total_bytes);
        self.mesh_bytes += total_bytes;
        Ok(HostCall::Return(i64::from(id)))
    }

    fn pg_mesh_update(
        &mut self,
        args: &Args<'_>,
        mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let id = args.arg_i32(0)?;
        let vptr = args.arg(1)? as u64;
        let vcount = args.arg_i32(2)?;
        let iptr = args.arg(3)? as u64;
        let icount = args.arg_i32(4)?;
        let Some(&old_bytes) = self.meshes.get(&id) else {
            return Ok(HostCall::Return(0));
        };
        if vcount <= 0
            || vcount as usize > MAX_MESH_VERTS
            || icount < 0
            || icount as usize > MAX_MESH_VERTS * 6
            || vptr == 0
        {
            return Ok(HostCall::Return(0));
        }
        let vbytes_len = (vcount as usize) * 36;
        let ibytes_len = if iptr != 0 && icount > 0 {
            (icount as usize) * 4
        } else {
            0
        };
        let new_bytes = vbytes_len.saturating_add(ibytes_len);
        if self
            .mesh_bytes
            .saturating_sub(old_bytes)
            .saturating_add(new_bytes)
            > MAX_MESH_BYTES
        {
            return Ok(HostCall::Return(0));
        }
        let vbytes = mem.read_bytes(vptr, vbytes_len)?.into_owned();
        let ibytes = if ibytes_len > 0 {
            mem.read_bytes(iptr, ibytes_len)?.into_owned()
        } else {
            Vec::new()
        };
        let eff_icount = (ibytes.len() / 4) as u32;
        if self.push_cmd(OP_MESH_UPDATE, 0, |p| {
            p.extend_from_slice(&id.to_le_bytes());
            p.extend_from_slice(&(vcount as u32).to_le_bytes());
            p.extend_from_slice(&eff_icount.to_le_bytes());
            p.extend_from_slice(&vbytes);
            p.extend_from_slice(&ibytes);
        }) {
            self.mesh_bytes = self.mesh_bytes.saturating_sub(old_bytes) + new_bytes;
            self.meshes.insert(id, new_bytes);
        }
        Ok(HostCall::Return(0))
    }

    fn pg_mesh_destroy(
        &mut self,
        args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let id = args.arg_i32(0)?;
        if self.meshes.contains_key(&id)
            && self.push_cmd(OP_MESH_DESTROY, 0, |p| {
                p.extend_from_slice(&id.to_le_bytes());
            })
            && let Some(sz) = self.meshes.remove(&id)
        {
            self.mesh_bytes = self.mesh_bytes.saturating_sub(sz);
        }
        Ok(HostCall::Return(0))
    }

    fn pg_draw_mesh(
        &mut self,
        args: &Args<'_>,
        mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let id = args.arg_i32(0)?;
        if !self.meshes.contains_key(&id) {
            return Ok(HostCall::Return(0));
        }
        let model = Self::read_mat4_or_identity(args.arg(1)? as u64, mem)?;
        let prim = args.arg_i32(2)?;
        self.push_cmd(OP_DRAW_MESH, 0, |p| {
            p.extend_from_slice(&id.to_le_bytes());
            p.extend_from_slice(&prim.to_le_bytes());
            p.extend_from_slice(&model);
        });
        Ok(HostCall::Return(0))
    }

    fn pg_draw_verts_3d(
        &mut self,
        args: &Args<'_>,
        mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let vptr = args.arg(0)? as u64;
        let vcount = args.arg_i32(1)?;
        let model = Self::read_mat4_or_identity(args.arg(2)? as u64, mem)?;
        let prim = args.arg_i32(3)?;
        if vcount <= 0 || vcount as usize > MAX_IMM_VERTS_3D || vptr == 0 {
            return Ok(HostCall::Return(0));
        }
        let vbytes = mem.read_bytes(vptr, (vcount as usize) * 36)?.into_owned();
        self.push_cmd(OP_DRAW_VERTS_3D, 0, |p| {
            p.extend_from_slice(&prim.to_le_bytes());
            p.extend_from_slice(&(vcount as u32).to_le_bytes());
            p.extend_from_slice(&model);
            p.extend_from_slice(&vbytes);
        });
        Ok(HostCall::Return(0))
    }

    // Shaders and render targets.
    fn pg_shader_create(
        &mut self,
        args: &Args<'_>,
        mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        if self.shaders.len() >= MAX_SHADERS {
            return Ok(HostCall::Return(0));
        }
        let vptr = args.arg(0)? as u64;
        let fptr = args.arg(1)? as u64;
        if fptr == 0 {
            return Ok(HostCall::Return(0));
        }
        let vert = if vptr != 0 {
            Some(read_opt_str(vptr, MAX_SHADER_SRC_BYTES, mem)?)
        } else {
            None
        };
        let frag = read_opt_str(fptr, MAX_SHADER_SRC_BYTES, mem)?;
        let Some(id) = self.alloc_id() else {
            return Ok(HostCall::Return(0));
        };
        if !self.push_cmd(OP_SHADER_CREATE, 0, |p| {
            p.extend_from_slice(&id.to_le_bytes());
            p.extend_from_slice(&(u32::from(vert.is_some())).to_le_bytes());
            let vlen = vert.as_ref().map_or(0, String::len) as u32;
            p.extend_from_slice(&vlen.to_le_bytes());
            p.extend_from_slice(&(frag.len() as u32).to_le_bytes());
            if let Some(vs) = &vert {
                p.extend_from_slice(vs.as_bytes());
            }
            p.extend_from_slice(frag.as_bytes());
        }) {
            return Ok(HostCall::Return(0));
        }
        self.shaders.insert(id);
        Ok(HostCall::Return(i64::from(id)))
    }

    fn pg_shader_use(
        &mut self,
        args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let id = args.arg_i32(0)?;
        if id == 0 || self.shaders.contains(&id) {
            self.push_cmd(OP_SHADER_USE, 0, |p| p.extend_from_slice(&id.to_le_bytes()));
        }
        Ok(HostCall::Return(0))
    }

    fn pg_shader_destroy(
        &mut self,
        args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let id = args.arg_i32(0)?;
        if self.shaders.contains(&id)
            && self.push_cmd(OP_SHADER_DESTROY, 0, |p| {
                p.extend_from_slice(&id.to_le_bytes());
            })
        {
            self.shaders.remove(&id);
        }
        Ok(HostCall::Return(0))
    }

    fn pg_draw_fullscreen(
        &mut self,
        _args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        self.push_cmd(OP_DRAW_FULLSCREEN, 0, |_| {});
        Ok(HostCall::Return(0))
    }

    fn pg_uniform_f(
        &mut self,
        args: &Args<'_>,
        mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let shader = args.arg_i32(0)?;
        let uname = read_opt_str(args.arg(1)? as u64, 128, mem)?;
        let vptr = args.arg(2)? as u64;
        let count = args.arg_i32(3)?;
        if !self.shaders.contains(&shader)
            || uname.is_empty()
            || vptr == 0
            || !matches!(count, 1..=4 | 16)
        {
            return Ok(HostCall::Return(0));
        }
        let vbytes = mem.read_bytes(vptr, (count as usize) * 4)?.into_owned();
        self.push_cmd(OP_UNIFORM_F, 0, |p| {
            p.extend_from_slice(&shader.to_le_bytes());
            p.extend_from_slice(&(count as u32).to_le_bytes());
            p.extend_from_slice(&vbytes);
            p.extend_from_slice(&(uname.len() as u32).to_le_bytes());
            p.extend_from_slice(uname.as_bytes());
        });
        Ok(HostCall::Return(0))
    }

    fn pg_uniform_i(
        &mut self,
        args: &Args<'_>,
        mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let shader = args.arg_i32(0)?;
        let uname = read_opt_str(args.arg(1)? as u64, 128, mem)?;
        let val = args.arg_i32(2)?;
        if !self.shaders.contains(&shader) || uname.is_empty() {
            return Ok(HostCall::Return(0));
        }
        self.push_cmd(OP_UNIFORM_I, 0, |p| {
            p.extend_from_slice(&shader.to_le_bytes());
            p.extend_from_slice(&val.to_le_bytes());
            p.extend_from_slice(&(uname.len() as u32).to_le_bytes());
            p.extend_from_slice(uname.as_bytes());
        });
        Ok(HostCall::Return(0))
    }

    fn pg_uniform_tex(
        &mut self,
        args: &Args<'_>,
        mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let shader = args.arg_i32(0)?;
        let uname = read_opt_str(args.arg(1)? as u64, 128, mem)?;
        let slot = args.arg_i32(2)?;
        let tex = args.arg_i32(3)?;
        if !self.shaders.contains(&shader) || uname.is_empty() || !(0..8).contains(&slot) {
            return Ok(HostCall::Return(0));
        }
        self.push_cmd(OP_UNIFORM_TEX, 0, |p| {
            p.extend_from_slice(&shader.to_le_bytes());
            p.extend_from_slice(&slot.to_le_bytes());
            p.extend_from_slice(&tex.to_le_bytes());
            p.extend_from_slice(&(uname.len() as u32).to_le_bytes());
            p.extend_from_slice(uname.as_bytes());
        });
        Ok(HostCall::Return(0))
    }

    fn pg_target_create(
        &mut self,
        args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let w = args.arg_i32(0)?;
        let h = args.arg_i32(1)?;
        let has_depth = if args.arg_i32(2)? != 0 { 1i32 } else { 0i32 };
        if w <= 0 || h <= 0 || w > MAX_CANVAS_DIM || h > MAX_CANVAS_DIM {
            return Ok(HostCall::Return(0));
        }
        let bytes = (w as usize) * (h as usize) * 4;
        if self.targets.len() >= MAX_TARGETS
            || self.textures.len() >= MAX_TEXTURES
            || self.tex_bytes.saturating_add(bytes) > MAX_TEX_BYTES
        {
            return Ok(HostCall::Return(0));
        }
        let (Some(id), Some(tex_id)) = (self.alloc_id(), self.alloc_id()) else {
            return Ok(HostCall::Return(0));
        };
        if !self.push_cmd(OP_TARGET_CREATE, 0, |p| {
            p.extend_from_slice(&id.to_le_bytes());
            p.extend_from_slice(&tex_id.to_le_bytes());
            p.extend_from_slice(&w.to_le_bytes());
            p.extend_from_slice(&h.to_le_bytes());
            p.extend_from_slice(&has_depth.to_le_bytes());
        }) {
            return Ok(HostCall::Return(0));
        }
        self.textures.insert(
            tex_id,
            TexEntry {
                w,
                h,
                bytes,
                owned_by_target: true,
            },
        );
        self.tex_bytes += bytes;
        self.targets.insert(id, (tex_id, bytes));
        Ok(HostCall::Return(i64::from(id)))
    }

    fn pg_target_bind(
        &mut self,
        args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let id = args.arg_i32(0)?;
        if id == 0 || self.targets.contains_key(&id) {
            self.push_cmd(OP_TARGET_BIND, 0, |p| {
                p.extend_from_slice(&id.to_le_bytes())
            });
        }
        Ok(HostCall::Return(0))
    }

    fn pg_target_tex(
        &mut self,
        args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let id = args.arg_i32(0)?;
        let tex = self.targets.get(&id).map_or(0, |&(t, _)| t);
        Ok(HostCall::Return(i64::from(tex)))
    }

    fn pg_target_destroy(
        &mut self,
        args: &Args<'_>,
        _mem: &mut dyn ProgramMemory,
    ) -> Result<HostCall, C5Error> {
        let id = args.arg_i32(0)?;
        if self.targets.contains_key(&id)
            && self.push_cmd(OP_TARGET_DESTROY, 0, |p| {
                p.extend_from_slice(&id.to_le_bytes());
            })
            && let Some((tex_id, _)) = self.targets.remove(&id)
            && let Some(entry) = self.textures.remove(&tex_id)
        {
            self.tex_bytes = self.tex_bytes.saturating_sub(entry.bytes);
        }
        Ok(HostCall::Return(0))
    }
}

fn finite_f64(v: f64, fallback: f64) -> f64 {
    if v.is_finite() { v } else { fallback }
}

fn read_i32_le(input: &[u8], pos: &mut usize) -> Option<i32> {
    read_u32_le(input, pos).map(|u| u as i32)
}

fn read_f32_le(input: &[u8], pos: &mut usize) -> Option<f32> {
    read_u32_le(input, pos).map(f32::from_bits)
}

fn read_f64_le(input: &[u8], pos: &mut usize) -> Option<f64> {
    let end = pos.checked_add(8)?;
    if end > input.len() {
        return None;
    }
    let v = f64::from_le_bytes(input[*pos..end].try_into().ok()?);
    *pos = end;
    Some(v)
}
