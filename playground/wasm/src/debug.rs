use std::cell::RefCell;

use badc::diag::Diagnostic;
use badc::{
    DebugStop, DebugVar, ExpandRef, FrameVariables, ResolvedBreakpoint, SourceLoc, StackFrameInfo,
    StepMode, StopReason, Target, VmDebugger, fit_expr_depth_to_stack,
};

use crate::flags::parse_cli_flags;
use crate::json::JsonObj;
use crate::link::{self, ProjectFile};
use crate::{
    BrowserHost, MACRO_EXPANSION_LIMIT, STATIC_STORAGE_LIMIT, VM_MEMORY_LIMIT, WASM_STACK_BYTES,
    attach_playground_headers, compile_interp_project, epoch_secs, pack_bytes,
    prepare_project_files, read_lp_str, read_raw_files, read_u32_le, render_diagnostics_json,
    render_error_diag_json, sanitize_project_path,
};

/// SSA instructions executed per slice before yielding back to the worker loop.
const SLICE_STEPS: usize = 250_000;

/// A compiled program under the debugger; it runs from the `begin` command on.
struct Session {
    dbg: VmDebugger<BrowserHost>,
    begun: bool,
}

thread_local! {
    static ACTIVE_SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
}

fn pack_json(json: String) -> u64 {
    pack_bytes(json.into_bytes())
}

fn debug_error_json(message: &str, diags: Option<&[Diagnostic]>) -> u64 {
    let mut obj = JsonObj::new();
    obj.bool("ok", false);
    obj.str("status", "error");
    obj.str("error", message);
    let diags_json = match diags {
        Some(ds) if !ds.is_empty() => render_diagnostics_json(ds),
        _ => render_error_diag_json(message),
    };
    obj.raw("diagnostics", &diags_json);
    pack_json(obj.finish())
}

fn render_loc_json(loc: Option<&SourceLoc>) -> String {
    let Some(loc) = loc else {
        return "null".to_string();
    };
    let mut obj = JsonObj::new();
    obj.str("file", &loc.file);
    obj.u32("line", loc.line);
    obj.finish()
}

fn render_frames_json(frames: &[StackFrameInfo]) -> String {
    let mut out = String::from("[");
    for (i, f) in frames.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let mut obj = JsonObj::new();
        obj.u64("id", f.id);
        obj.usize("index", f.index);
        obj.str("function", &f.function);
        obj.str("file", &f.file);
        obj.u32("line", f.line);
        obj.bool("is_user", f.is_user);
        out.push_str(&obj.finish());
    }
    out.push(']');
    out
}

fn render_expand_json(expand: Option<&ExpandRef>) -> String {
    use core::fmt::Write;
    let Some(e) = expand else {
        return "null".to_string();
    };
    let mut dims = String::from("[");
    for (i, &d) in e.array_dims.iter().enumerate() {
        if i > 0 {
            dims.push(',');
        }
        let _ = write!(dims, "{d}");
    }
    dims.push(']');
    let mut obj = JsonObj::new();
    obj.usize("unit_idx", e.unit_idx);
    // Preserve all 64 bits of `type_tag` across JS JSON parsing.
    obj.str("type_tag", &e.type_tag.to_string());
    obj.usize("addr", e.addr);
    obj.raw("array_dims", &dims);
    obj.opt_i64("fn_ptr_indirection", Some(e.fn_ptr_indirection));
    obj.finish()
}

fn render_var_json(v: &DebugVar) -> String {
    let mut obj = JsonObj::new();
    obj.str("name", &v.name);
    obj.str("type_name", &v.type_name);
    obj.str("value", &v.value);
    obj.opt_usize("addr", v.addr);
    obj.raw("children", &render_vars_array_json(&v.children));
    obj.raw("expand", &render_expand_json(v.expand.as_ref()));
    obj.finish()
}

fn render_vars_array_json(vars: &[DebugVar]) -> String {
    let mut out = String::from("[");
    for (i, v) in vars.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&render_var_json(v));
    }
    out.push(']');
    out
}

fn render_frame_vars_json(fv: &FrameVariables) -> String {
    let mut obj = JsonObj::new();
    obj.raw("params", &render_vars_array_json(&fv.params));
    obj.raw("locals", &render_vars_array_json(&fv.locals));
    obj.raw("globals", &render_vars_array_json(&fv.globals));
    obj.finish()
}

fn render_breakpoints_json(bps: &[ResolvedBreakpoint]) -> String {
    let mut out = String::from("[");
    for (i, bp) in bps.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let mut obj = JsonObj::new();
        obj.str("file", &bp.file);
        obj.u32("requested_line", bp.requested_line);
        obj.opt_u32("resolved_line", bp.resolved_line);
        obj.bool("verified", bp.verified);
        out.push_str(&obj.finish());
    }
    out.push(']');
    out
}

fn reason_str(reason: StopReason) -> &'static str {
    match reason {
        StopReason::Entry => "entry",
        StopReason::Breakpoint => "breakpoint",
        StopReason::Step => "step",
        StopReason::Pause => "pause",
    }
}

fn render_stop_response(
    dbg: &VmDebugger<BrowserHost>,
    stop: &DebugStop,
    breakpoints: Option<&[ResolvedBreakpoint]>,
) -> String {
    let mut obj = JsonObj::new();
    obj.bool("ok", true);
    match stop {
        DebugStop::Paused {
            reason,
            location,
            steps,
        } => {
            obj.str("status", "paused");
            obj.str("reason", reason_str(*reason));
            obj.raw("location", &render_loc_json(location.as_ref()));
            obj.opt_i64("exit_code", None);
            obj.str("error", "");
            obj.u64("steps", *steps);
            obj.raw("frames", &render_frames_json(&dbg.stack_frames()));
            obj.raw(
                "variables",
                &render_frame_vars_json(&dbg.frame_variables(0)),
            );
        }
        DebugStop::Yielded { steps } => {
            obj.str("status", "yielded");
            obj.str("reason", "");
            obj.raw("location", "null");
            obj.opt_i64("exit_code", None);
            obj.str("error", "");
            obj.u64("steps", *steps);
            obj.raw("frames", "[]");
            obj.raw("variables", "null");
        }
        DebugStop::HostSuspended { tag, steps } => {
            obj.str("status", "host_suspended");
            obj.str("reason", "");
            obj.u64("tag", *tag);
            obj.raw("location", "null");
            obj.opt_i64("exit_code", None);
            obj.str("error", "");
            obj.u64("steps", *steps);
            obj.raw("frames", "[]");
            obj.raw("variables", "null");
        }
        DebugStop::Exited { code, steps } => {
            obj.str("status", "exited");
            obj.str("reason", "");
            obj.raw("location", "null");
            obj.opt_i64("exit_code", Some(*code));
            obj.str("error", "");
            obj.u64("steps", *steps);
            obj.raw("frames", "[]");
            obj.raw("variables", "null");
        }
        DebugStop::Faulted {
            error,
            location,
            steps,
        } => {
            obj.str("status", "faulted");
            obj.str("reason", "fault");
            obj.raw("location", &render_loc_json(location.as_ref()));
            obj.opt_i64("exit_code", None);
            obj.str("error", error);
            obj.u64("steps", *steps);
            obj.raw("frames", &render_frames_json(&dbg.stack_frames()));
            obj.raw(
                "variables",
                &render_frame_vars_json(&dbg.frame_variables(0)),
            );
        }
    }
    if let Some(bps) = breakpoints {
        obj.raw("breakpoints", &render_breakpoints_json(bps));
    }
    obj.finish()
}

fn read_breakpoints(req: &[u8], pos: &mut usize) -> Option<Vec<(String, u32)>> {
    let count = read_u32_le(req, pos)? as usize;
    if count > 512 {
        return None;
    }
    let mut bps = Vec::with_capacity(count);
    for _ in 0..count {
        let file = read_lp_str(req, pos)?;
        let line = read_u32_le(req, pos)?;
        let clean = sanitize_project_path(file).unwrap_or_else(|_| file.to_string());
        bps.push((clean, line));
    }
    Some(bps)
}

/// Compiles a program for the debugger: target and flags as strings, the
/// files, then the name of the active one if the host gives it. None of the
/// program runs until `begin`, which carries the breakpoints, so the page sets
/// them as they are when the program starts.
pub fn handle_debug_start(req: &[u8]) -> u64 {
    fit_expr_depth_to_stack(WASM_STACK_BYTES);
    ACTIVE_SESSION.with(|slot| *slot.borrow_mut() = None);

    let mut pos = 0;
    let (Some(target_s), Some(flags_s)) = (read_lp_str(req, &mut pos), read_lp_str(req, &mut pos))
    else {
        return debug_error_json("malformed debug start request", None);
    };
    let raw_files = match read_raw_files(req, &mut pos) {
        Ok(files) => files,
        Err(msg) => return debug_error_json(&msg, None),
    };
    let active = read_lp_str(req, &mut pos).and_then(|name| sanitize_project_path(name).ok());

    let default_target = Target::parse(Some(target_s)).unwrap_or(Target::LinuxX64);
    let now_epoch = epoch_secs();
    let parsed = match parse_cli_flags(flags_s, default_target, now_epoch) {
        Ok(p) => p,
        Err(msg) => return debug_error_json(&format!("badc: error: {msg}"), None),
    };
    if let Some(sel) = &parsed.explain {
        return debug_error_json(
            &format!("badc: error: `--explain {sel}` is only supported in Run mode"),
            None,
        );
    }
    let target = parsed.target;
    let copts = (parsed.copts)
        .with_static_storage_limit(STATIC_STORAGE_LIMIT)
        .with_macro_expansion_limit(MACRO_EXPANSION_LIMIT);

    let single_asm_override =
        (raw_files.len() <= 1 && copts.asm_source).then_some(parsed.asm_preprocess);
    let prepared = match prepare_project_files(raw_files, single_asm_override) {
        Ok(res) => res,
        Err(msg) => return debug_error_json(&msg, None),
    };
    let project_files = prepared.files;
    let user_file_names: Vec<String> = project_files.iter().map(|f| f.name.clone()).collect();
    let copts = attach_playground_headers(copts, prepared.virtual_files);

    let units = link::project_units(
        project_files,
        active.as_deref(),
        parsed.frontend,
        &parsed.language_options,
    );
    let units: Vec<&ProjectFile> = units.iter().collect();

    let compiled = match compile_interp_project(
        &units,
        target,
        copts,
        parsed.prog_args,
        "badc: error: assembly source (.s/.S) cannot run in the SSA debugger",
    ) {
        Ok(c) => c,
        Err((msg, diags)) => return debug_error_json(&msg, Some(&diags)),
    };

    let sources = badc::OnDemandSources::new(target, compiled.run_copts)
        .with_programs(compiled.extra, compiled.ahead);
    let mut dbg = VmDebugger::with_sources(compiled.primary, BrowserHost::new(true), &sources)
        .with_args(compiled.argv)
        .with_memory_limit(VM_MEMORY_LIMIT)
        .with_user_files(user_file_names);
    if parsed.track_pointers {
        dbg = dbg.with_pointer_tracking();
    }
    if parsed.trace {
        dbg = dbg.with_trace();
    }

    ACTIVE_SESSION.with(|slot| *slot.borrow_mut() = Some(Session { dbg, begun: false }));
    let mut obj = JsonObj::new();
    obj.bool("ok", true);
    obj.str("status", "ready");
    obj.f64("compile_ms", compiled.compile_ms);
    obj.raw(
        "diagnostics",
        &render_diagnostics_json(&compiled.diagnostics),
    );
    pack_json(obj.finish())
}

/// Runs a command against the compiled program: its name as a string, then
/// its operands. `begin` (start action, breakpoints) starts the program once;
/// the run commands are valid after it.
pub fn handle_debug_cmd(req: &[u8]) -> u64 {
    fit_expr_depth_to_stack(WASM_STACK_BYTES);
    let mut pos = 0;
    let Some(op) = read_lp_str(req, &mut pos) else {
        return debug_error_json("malformed debug command", None);
    };
    if op == "stop" {
        ACTIVE_SESSION.with(|slot| *slot.borrow_mut() = None);
        let mut obj = JsonObj::new();
        obj.bool("ok", true);
        obj.str("status", "stopped");
        return pack_json(obj.finish());
    }

    ACTIVE_SESSION.with(|slot| {
        let mut guard = slot.borrow_mut();
        let Some(session) = guard.as_mut() else {
            return debug_error_json("no active debug session", None);
        };
        let dbg = &mut session.dbg;
        match op {
            "begin" | "continue" | "step_over" | "step_into" | "step_out" | "resume_slice"
            | "resume_frame" | "pause" => {
                if session.begun == (op == "begin") {
                    let msg = if session.begun {
                        "the debug session has already begun"
                    } else {
                        "the debug session has not begun"
                    };
                    return debug_error_json(msg, None);
                }
                let mut resolved = None;
                let res = match op {
                    "begin" => {
                        let Some(start_action) = read_lp_str(req, &mut pos) else {
                            return debug_error_json("malformed begin payload", None);
                        };
                        let Some(bps) = read_breakpoints(req, &mut pos) else {
                            return debug_error_json("malformed breakpoints payload", None);
                        };
                        session.begun = true;
                        resolved = Some(dbg.set_breakpoints(&bps));
                        let mode = if start_action == "continue" {
                            StepMode::Continue
                        } else {
                            StepMode::StartPaused
                        };
                        dbg.resume(mode, SLICE_STEPS)
                    }
                    "continue" => dbg.resume(StepMode::Continue, SLICE_STEPS),
                    "step_over" => dbg.resume(StepMode::StepOver, SLICE_STEPS),
                    "step_into" => dbg.resume(StepMode::StepInto, SLICE_STEPS),
                    "step_out" => dbg.resume(StepMode::StepOut, SLICE_STEPS),
                    "resume_slice" => dbg.resume_slice(SLICE_STEPS),
                    "resume_frame" => {
                        let pause_after = read_u32_le(req, &mut pos).unwrap_or(0);
                        let input_len = read_u32_le(req, &mut pos).unwrap_or(0) as usize;
                        let input = if input_len > 0 && pos.saturating_add(input_len) <= req.len() {
                            &req[pos..pos + input_len]
                        } else {
                            &[][..]
                        };
                        dbg.host_mut().gfx.apply_input(input);
                        let ret = if dbg.host().gfx.stop_requested() {
                            0
                        } else {
                            1
                        };
                        let mode = if pause_after != 0 {
                            Some(StepMode::StartPaused)
                        } else {
                            None
                        };
                        dbg.resume_after_host(ret, mode, SLICE_STEPS)
                    }
                    "pause" => dbg.pause_now(),
                    _ => unreachable!(),
                };
                match res {
                    Ok(stop) => {
                        if matches!(stop, DebugStop::Exited { .. } | DebugStop::Faulted { .. }) {
                            dbg.host_mut().gfx.flush_on_exit();
                        }
                        let json = render_stop_response(dbg, &stop, resolved.as_deref());
                        if matches!(stop, DebugStop::Exited { .. }) {
                            *guard = None;
                        }
                        pack_json(json)
                    }
                    Err(e) => {
                        dbg.host_mut().gfx.flush_on_exit();
                        *guard = None;
                        debug_error_json(&e.to_string(), None)
                    }
                }
            }
            "set_breakpoints" => {
                let Some(bps) = read_breakpoints(req, &mut pos) else {
                    return debug_error_json("malformed set_breakpoints payload", None);
                };
                let resolved = dbg.set_breakpoints(&bps);
                let mut obj = JsonObj::new();
                obj.bool("ok", true);
                obj.raw("breakpoints", &render_breakpoints_json(&resolved));
                pack_json(obj.finish())
            }
            "frame_vars" => {
                let Some(frame_idx) = read_u32_le(req, &mut pos) else {
                    return debug_error_json("missing frame_index", None);
                };
                let vars = dbg.frame_variables(frame_idx as usize);
                let mut obj = JsonObj::new();
                obj.bool("ok", true);
                obj.u32("frame_index", frame_idx);
                obj.raw("variables", &render_frame_vars_json(&vars));
                pack_json(obj.finish())
            }
            "expand" => {
                let (
                    Some(unit_idx),
                    Some(type_tag_s),
                    Some(addr_lo),
                    Some(addr_hi),
                    Some(fn_ind),
                    Some(dims_count),
                ) = (
                    read_u32_le(req, &mut pos),
                    read_lp_str(req, &mut pos),
                    read_u32_le(req, &mut pos),
                    read_u32_le(req, &mut pos),
                    read_u32_le(req, &mut pos),
                    read_u32_le(req, &mut pos),
                )
                else {
                    return debug_error_json("malformed expand payload", None);
                };
                if dims_count > 16 {
                    return debug_error_json("too many array dimensions in expand payload", None);
                }
                let mut array_dims = Vec::with_capacity(dims_count as usize);
                for _ in 0..dims_count {
                    let Some(d) = read_u32_le(req, &mut pos) else {
                        return debug_error_json("truncated expand dimensions", None);
                    };
                    array_dims.push(i64::from(d));
                }
                let Ok(type_tag) = type_tag_s.parse::<i64>() else {
                    return debug_error_json("invalid type_tag", None);
                };
                let addr_u64 = u64::from(addr_lo) | (u64::from(addr_hi) << 32);
                let Ok(addr) = usize::try_from(addr_u64) else {
                    return debug_error_json("address out of range", None);
                };
                let expand = ExpandRef {
                    unit_idx: unit_idx as usize,
                    type_tag,
                    addr,
                    array_dims,
                    fn_ptr_indirection: i64::from(fn_ind),
                };
                let children = dbg.expand_value(&expand);
                let mut obj = JsonObj::new();
                obj.bool("ok", true);
                obj.raw("children", &render_vars_array_json(&children));
                pack_json(obj.finish())
            }
            "breakable_lines" => {
                let mut lines = JsonObj::new();
                for (file, ls) in dbg.breakable_lines() {
                    let list: Vec<String> = ls.iter().map(u32::to_string).collect();
                    lines.raw(&file, &format!("[{}]", list.join(",")));
                }
                let mut obj = JsonObj::new();
                obj.bool("ok", true);
                obj.raw("lines", &lines.finish());
                pack_json(obj.finish())
            }
            _ => debug_error_json(&format!("unknown debug command `{op}`"), None),
        }
    })
}
