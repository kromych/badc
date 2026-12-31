#!/usr/bin/env python3
"""Generate the badc x86-64 encoder catalog from an instruction-set database.

Reads a machine-readable ISA database (the asmjit `db/isa_x86.json` schema)
and emits `src/badc_codegen/x86_64/isa_x86_table.rs`: a compact `const` array of
`Form`s that `x86_64::table::encode` interprets. Opcode facts are not
copyrightable expression; the database it is derived from is under the zlib
license. The database is read by path and is not vendored into badc; the
generated file is the checked-in artifact and the build has no dependency on
this tool.

Usage:
    tools/gen_isa.py --db /path/to/db/isa_x86.json \
        --out src/badc_codegen/x86_64/isa_x86_table.rs \
        --simd-out src/badc_codegen/x86_64/isa_x86_simd_table.rs

Scope: every row of the database's GP / system categories the form model can
express. VEX/EVEX/XOP/APX encodings, address-size-prefixed rows, and operand
classes outside the model (moff, sreg, far pointers, implicit string-op
memory) are excluded structurally. A width-group form (`v` = 16/32/64, `y` =
32/64) takes the operand-size prefix from the encoder when instantiated
16-bit; a mandatory prefix in the op string (`66` on a 16-bit-only or
prefix-selected encoding, `F2`/`F3`) rides `Form::pp` in database order.
"""
import argparse, json, re, sys

CATS = ('GP', 'GP GP_EXT', 'GP GP_IN_OUT', 'VIRTUALIZATION')
# Rows excluded by hand: mnemonic -> reason. Everything else in CATS that the
# form model can express is cataloged.
DENY = {
    'ljmp': 'the indirect far branch takes its width from the suffix, which its '
            'width-free operand cannot carry; the bespoke far-branch encoder places it',
    'lcall': 'as ljmp',
    'xlatb': 'its table is an implicit memory operand at rBX, which the string '
             'primitives\' encoder reads with its address size and segment',
}
# Database spelling fixes: (mnemonic, prefix+opcode byte string) -> AT&T
# mnemonic. The database folds jrcxz (E3 in 64-bit mode) under `jecxz` (the
# real jecxz, 67 E3, is excluded with the other address-size-prefixed rows)
# and names the 66-prefixed 16-bit stack / flag / interrupt-return forms
# after their plain spellings; AT&T syntax reserves those for the 64-bit
# default forms and spells the 16-bit ones with a `w` suffix.
RENAME = {
    ('jecxz', 'E3'): 'jrcxz',
    ('push', '66 68'): 'pushw',
    ('pushf', '66 9C'): 'pushfw',
    ('popf', '66 9D'): 'popfw',
    ('iret', '66 CF'): 'iretw',
}
# Operand spelling fixes: (mnemonic, prefix+opcode byte string) -> {database
# spelling: corrected spelling}. `6A ib` sign-extends its byte to the operand
# size, so its field is the `imms8` the `83 /n` and `6B` groups carry, not the
# `imm8` whose value the operation reads at the field's own width.
# `bound`'s memory operand is a pair of bounds at the register's width, so
# the register selects the form and the memory is no width of its own.
OPERAND_FIX = {
    ('push', '6A'): {'imm8': 'imms8'},
    ('bound', '66 62'): {'m32': 'mem'},
    ('bound', '62'): {'m64': 'mem'},
}

# Rows absent from the database, written in its schema so they take the same
# parse. The SGX leaf-dispatch instructions are not cataloged by it at all;
# they are operandless members of the 0F 01 group, like the SVM ones beside
# them, and so is `wrpkru`, whose read form `rdpkru` the database carries.
# The database gives `rsm` to 16- and 32-bit mode only; the SDM lists it valid
# in 64-bit mode. It names no mode for the instructions of Key Locker that take
# their vectors in fixed registers.
EXTRA = (
    ('encls', '0F 01 CF'),
    ('enclu', '0F 01 D7'),
    ('enclv', '0F 01 C0'),
    ('wrpkru', '0F 01 EF'),
    ('rsm', '0F AA'),
    ('encodekey128 r32, r32', '[RM] F3 0F 38 FA /r'),
    ('encodekey256 r32, r32', '[RM] F3 0F 38 FB /r'),
    ('aesencwide128kl mem', 'F3 0F 38 D8 /0'),
    ('aesdecwide128kl mem', 'F3 0F 38 D8 /1'),
    ('aesencwide256kl mem', 'F3 0F 38 D8 /2'),
    ('aesdecwide256kl mem', 'F3 0F 38 D8 /3'),
)
# Rows of 16- and 32-bit mode absent from the database: `aad` / `aam` without
# an operand take base 10, and `salc` is the undocumented D6.
EXTRA_LEGACY = (
    ('aad', 'D5 0A'),
    ('aam', 'D4 0A'),
    ('salc', 'D6'),
)
# Rows valid only outside long mode are cataloged when no row valid in it
# carries their mnemonic, which keeps the forms long mode shares with the
# other modes as they are. The sized stack and flag forms stay out: AT&T
# spells their operand size as a suffix on the mode's default, which the
# database's names (`pusha` is its 16-bit form) do not follow.
LEGACY_DENY = {'pusha', 'popa', 'pushad', 'popad', 'pushfd', 'popfd'}

ACCESS = re.compile(r'^[a-zA-Z]:')
# Rows whose operand size is 64-bit by opcode in long mode, so REX.W is not
# part of the encoding: the stack / near-branch group, whose operand size
# outside long mode is the mode's own.
DEFAULT64 = {'push', 'pop', 'call', 'jmp', 'leave', 'ret', 'enter',
             'pushf', 'popf', 'pushfq', 'popfq', 'int3'}
# Rows whose register is 64-bit in long mode and 32-bit outside it whatever
# the operand-size attribute (SDM), so neither REX.W nor `66` selects it.
MODE_WIDTH = {'invept', 'invpcid', 'invvpid', 'rdpid', 'senduipi', 'urdmsr',
              'uwrmsr', 'vmread', 'vmwrite'}


def parse_opnd(tok):
    tok = ACCESS.sub('', tok.strip()).replace('~', '')
    implicit = tok.startswith('<') and tok.endswith('>')
    if implicit:
        tok = tok[1:-1]
    tok = re.sub(r'\[[^\]]*\]', '', tok)
    # The current schema spells untyped memory `m` and a register read at a
    # narrower width `r32@8`; the width it names is the register's.
    tok = re.sub(r'@\d+', '', 'mem' + tok[1:] if re.match(r'^m(\(|$)', tok) else tok)
    return {'raw': tok, 'implicit': implicit}


def sig_ops(sig):
    sig = re.sub(r'^\[[^\]]*\]\s*', '', sig.strip())
    m = re.match(r'^(\S+)\s*(.*)$', sig)
    rest = m.group(2).strip()
    ops = [parse_opnd(t) for t in rest.split(',')] if rest else []
    return m.group(1), ops


def parse_op(op):
    """Legacy encoding -> dict, or None for VEX/EVEX/prefixed/unmodelled."""
    tag = None
    m = re.match(r'^\[([A-Z ]+)\]\s*(.*)$', op)
    if m:
        tag = m.group(1).strip()
        op = m.group(2)
    parts = op.split()
    if any(p.startswith(('VEX', 'EVEX', 'XOP', 'REX2')) for p in parts):
        return None
    enc = {'tag': tag, 'map': 'Legacy', 'rexw': False, 'opbytes': [],
           'plus_r': False, 'ext': None, 'modrm_r': False, 'imm': None,
           'rel': None, 'pp': [], 'imms': []}
    seen = False
    i = 0
    while i < len(parts):
        p = parts[i]; i += 1
        if p in ('NFx', 'NOREP', 'NO67', 'NP', 'P0'):
            continue
        if p == 'REX.W':
            enc['rexw'] = True; continue
        if p in ('66', 'F2', 'F3') and not seen:
            # A mandatory prefix (a 16-bit-only or prefix-selected encoding)
            # rides `Form::pp`. The width-group rows carry no `66`; the
            # encoder derives theirs from the operation width and emits it
            # before `pp`, matching the assembler's prefix order.
            enc['pp'].append(int(p, 16))
            continue
        if p == '67' and not seen:
            return None                            # address-size-prefixed form
        if p == '0F' and enc['map'] == 'Legacy' and not seen:
            enc['map'] = 'Op0F'; continue
        if enc['map'] == 'Op0F' and p == '38' and not seen:
            enc['map'] = 'Op0F38'; continue
        if enc['map'] == 'Op0F' and p == '3A' and not seen:
            enc['map'] = 'Op0F3A'; continue
        mo = re.match(r'^([0-9A-F]{2})(\+[ri])?$', p)
        if mo:
            enc['opbytes'].append(int(mo.group(1), 16))
            if mo.group(2):
                enc['plus_r'] = True
            seen = True
            continue
        mo = re.match(r'^/([r0-7])$', p)
        if mo:
            if mo.group(1) == 'r':
                enc['modrm_r'] = True
            else:
                enc['ext'] = int(mo.group(1))
            continue
        # A spelled-out ModRM byte: `[!](11):<reg>:bbb` states the mod
        # constraint, the reg field (`rrr` from an operand, otherwise the
        # three bits of an opcode extension) and the r/m field. The mod
        # constraint restates what the row's operand patterns already carry.
        mo = re.match(r'^(?:!\(11\)|11):(rrr|[01]{3}):bbb$', p)
        if mo:
            if mo.group(1) == 'rrr':
                enc['modrm_r'] = True
            else:
                enc['ext'] = int(mo.group(1), 2)
            continue
        if p in ('ib', 'iw', 'id', 'iq', 'iv', 'if'):
            enc['imm'] = p
            enc['imms'].append(p)
            continue
        if p in ('cb', 'cw', 'cd'):
            enc['rel'] = p; continue
        return None
    if not enc['opbytes']:
        return None
    return enc




IMM_MAP = {'imm8': 'Ib', 'imms8': 'Imms8', 'imm16': 'Iw', 'imm32': 'Id',
           'immu32': 'Id', 'imms32': 'Id', 'imm64': 'Iq', 'immv': 'Iv',
           'iv': 'Iv', '1': 'One'}
FIXED = {'al': (0, 'B'), 'ax': (0, 'Wd'), 'eax': (0, 'L'), 'rax': (0, 'Q'),
         'cl': (1, 'B'), 'dx': (2, 'Wd')}


def op_pattern(raw):
    """(OpPat-Rust, role) where role in reg/rm/imm/other. None => unmodelled."""
    if raw in FIXED:
        n, w = FIXED[raw]
        return f'Fixed({n}, W::{w})', 'fixed'
    if raw in ('axv',):
        return 'Fixed(0, W::V)', 'fixed'
    if raw in IMM_MAP:
        return f'Imm(ImmC::{IMM_MAP[raw]})', 'imm'
    if raw.startswith('rel'):
        sz = {'rel8': 1, 'rel16': 2, 'rel32': 4}.get(raw)
        return (f'Rel({sz})', 'imm') if sz else (None, None)
    # A 16-byte descriptor or compare-exchange operand: its width selects no
    # prefix and no suffix names it. Nor does a far pointer's, which the
    # register it loads beside it sizes.
    if raw in ('mem', 'm128', 'm16_16', 'm16_32', 'm16_64'):
        return 'MemAny', 'rm'
    # reg / mem / reg-or-mem width classes
    def cls(s):
        return {'8': 'B', '16': 'Wd', '32': 'L', '64': 'Q', 'v': 'V', 'y': 'Y'}.get(s)
    if '/' in raw:
        a, b = raw.split('/')
        ma = re.match(r'^r(8|16|32|64|v|y)$', a)
        mb = re.match(r'^m(8|16|32|64|v|y)$', b)
        if not (ma and mb):
            return None, None
        if ma.group(1) == mb.group(1):
            return f'Rm(W::{cls(ma.group(1))})', 'rm'
        # Halves of unequal width (`str r64/m16`): the model's `Rm` pairs one
        # width, so the register half alone is cataloged. Every such row in
        # scope names an `m16` its mnemonic's `r16/m16` row already carries.
        return f'Reg(W::{cls(ma.group(1))})', 'reg'
    m = re.match(r'^r(8|16|32|64|v|y)$', raw)
    if m:
        return f'Reg(W::{cls(m.group(1))})', 'reg'
    m = re.match(r'^m(8|16|32|64|v|y)$', raw)
    if m:
        return f'Mem(W::{cls(m.group(1))})', 'rm'
    return None, None


# The general registers an operandless row names implicitly, by width.
IMPLICIT_GPR = {'al': 1, 'ax': 2, 'dx': 2, 'eax': 4, 'edx': 4, 'rax': 8, 'rdx': 8}


def implicit_width(sig_operands):
    """The width of the first general register an operandless row names."""
    return next((IMPLICIT_GPR[o['raw']] for o in sig_operands
                 if o['implicit'] and o['raw'] in IMPLICIT_GPR), 0)


def build_form(mnem, sig_operands, enc):
    explicit = [o for o in sig_operands if not o['implicit']]
    pats, roles = [], []
    for o in explicit:
        p, role = op_pattern(o['raw'])
        if p is None:
            return None
        pats.append(p); roles.append(role)
    # A second immediate is the operand after the first and is emitted after
    # it; a row whose fields run in another order than its operands (the
    # direct far branches, `id iw` for `imm16, imm32`) is out.
    imms = [i for i, r in enumerate(roles) if r == 'imm']
    imm2_idx = None
    if len(imms) == 2:
        fields = {'ib': 'Imm(ImmC::Ib)', 'iw': 'Imm(ImmC::Iw)', 'id': 'Imm(ImmC::Id)'}
        if (imms[1] != imms[0] + 1
                or [fields.get(t) for t in enc['imms']] != [pats[i] for i in imms]):
            return None
        imm2_idx = imms[1]
    elif len(imms) > 2:
        return None
    reg_idx = rm_idx = None
    imm_idx = imms[0] if imms else None
    tag = enc['tag']
    # reg / rm assignment from the tag
    regmem = [i for i, r in enumerate(roles) if r in ('reg', 'rm', 'fixed')]
    if enc['plus_r']:
        # The +r register is the non-fixed operand (`xchg ax, r16` embeds
        # the r16, not the accumulator).
        nonfixed = [i for i in regmem if roles[i] != 'fixed']
        rm_idx = (nonfixed or regmem)[0] if regmem else None
        regfield = 'NoReg'
    elif enc['ext'] is not None:
        if regmem:
            rm_idx = regmem[0]
            regfield = f'Ext({enc["ext"]})'
        else:
            # A /digit row with no register or memory operand has a fixed
            # ModRM byte, register-direct with r/m 0 (SDM: XABORT C6 F8 ib,
            # XBEGIN C7 F8 cd), which the opcode bytes carry.
            enc = dict(enc, opbytes=enc['opbytes'] + [0xC0 | enc['ext'] << 3])
            regfield = 'NoReg'
    elif enc['modrm_r']:
        if tag == 'RM':
            reg_idx, rm_idx = regmem[0], regmem[1]
        elif tag == 'MR':
            rm_idx, reg_idx = regmem[0], regmem[1]
        else:
            # default: reg is a bare register operand, rm the reg-or-mem one
            regs = [i for i in regmem if roles[i] == 'reg']
            rms = [i for i in regmem if roles[i] in ('rm', 'fixed')]
            if len(regs) == 1 and len(rms) == 1:
                reg_idx, rm_idx = regs[0], rms[0]
            elif not regs and len(rms) == 1:
                # One-operand ModRM form (setcc): the reg field is an ignored
                # opcode extension, emitted as zero.
                rm_idx = rms[0]
            elif len(regmem) == 2:
                rm_idx, reg_idx = regmem[0], regmem[1]
            else:
                return None
        regfield = 'Ext(0)' if reg_idx is None else f'FromOp({reg_idx})'
    else:
        # no ModRM (nullary / OP forms)
        regfield = 'NoReg'
    # REX.W is width-derived for the width groups and for register-capable
    # 64-bit operands outside DEFAULT64 (`and rax, imm32` is a 64-bit
    # operation the database spells without `REX.W`). A memory-only 64-bit
    # operand describes the access footprint, not the operation size
    # (cmpxchg8b, vmptrld): REX.W there would select a different
    # instruction or is meaningless.
    regq = any(p in ('Reg(W::Q)', 'Rm(W::Q)', 'Fixed(0, W::Q)') for p in pats)
    rexw = ('W1' if enc['rexw']
            else 'Default64' if mnem in DEFAULT64
            else 'ModeWidth' if mnem in MODE_WIDTH
            else 'ByWidth' if regq or any('W::V' in p or 'W::Y' in p for p in pats)
            else 'W0')
    # An explicit `66` and the `v` width group cannot coexist: the encoder
    # would also derive an operand-size prefix at the 16-bit instantiation.
    if 0x66 in enc['pp'] and any('W::V' in p for p in pats):
        return None
    imm_enc = 'None'
    if imm_idx is not None:
        if pats[imm_idx].startswith('Rel('):
            # A relative-offset operand emits like a plain immediate of its
            # byte size; the fit check lives in the Rel operand match.
            rel_imm = {1: 'ImmC::Ib', 2: 'ImmC::Iw', 4: 'ImmC::Id'}
            imm_enc = f'Some({rel_imm[int(pats[imm_idx][4:-1])]})'
        else:
            imm_enc = f'Some({pats[imm_idx].split("(")[1][:-1]})'  # ImmC::X
    ob = ', '.join(f'0x{b:02X}' for b in enc['opbytes'])
    ops_s = ', '.join(pats)
    return {
        'mnem': mnem, 'ops': ops_s, 'map': enc['map'], 'opcode': ob,
        'pp': ', '.join(f'0x{b:02X}' for b in enc['pp']),
        'plus_r': str(enc['plus_r']).lower(), 'rexw': rexw, 'reg': regfield,
        'rm': 255 if rm_idx is None else rm_idx,
        'imm': imm_enc, 'imm_op': 255 if imm_idx is None else imm_idx,
        'imm2': 'None' if imm2_idx is None else f'Some({pats[imm2_idx].split("(")[1][:-1]})',
        'legacy': 'false',
        'implicit_w': implicit_width(sig_operands) if not explicit else 0,
        'src': sig_from(mnem, sig_operands, enc),
    }


def sig_from(mnem, ops, enc):
    return f'{mnem} {" ".join(o["raw"] for o in ops)}'.strip()


# The SIMD catalog: the SSE, AVX and opmask rows, legacy- or VEX-encoded,
# and the VEX rows of the GP categories (BMI1 / BMI2, CMPccXADD). XOP, EVEX,
# the VSIB gathers and the two-immediate SSE4a forms are outside its model.
SIMD_CATS = ('MMX SIMD', 'MMX STATE', 'SSE SIMD', 'SSE SIMD CRYPTO_HASH',
             'SSE STATE', 'AVX SIMD', 'AVX SIMD CRYPTO_HASH', 'AVX STATE',
             'AVX512 MASK')
SIMD_PP = {'NP': 0, '66': 1, 'F3': 2, 'F2': 3}
SIMD_MAP = {'0F': 1, '0F38': 2, '0F3A': 3}
# Operand roles by the row's tag: the operand indices of ModRM.reg, ModRM.rm,
# VEX.vvvv and imm8[7:4].
SIMD_TAGS = {'rm': ('0', '1', None, None), 'rm_': ('0', '1', None, None),
             'mr': ('1', '0', None, None), 'rvm': ('0', '2', '1', None),
             'rmv': ('0', '1', '2', None), 'mvr': ('2', '0', '1', None),
             'vm': (None, '1', '0', None), 'm': (None, '0', None, None),
             'mrv': ('1', '0', '2', None),
             'op': (None, None, None, None), 'rvms': ('0', '2', '1', '3'),
             'rvsm': ('0', '3', '1', '2')}


# Database corrections, by mnemonic: the encoding's VEX field or the tag the
# row should carry. `vmovupd` / `vmovups` have each other's SIMD prefix, and
# `vaesimc`, `vaeskeygenassist` and `vpmovmskb` name no VEX.vvvv operand.
SIMD_FIXES = {
    'vmovupd': ('VEX.Lxy.NP.', 'VEX.Lxy.66.'),
    'vmovups': ('VEX.Lxy.66.', 'VEX.Lxy.NP.'),
    'vaesimc': ('rvm', 'rm'),
    'vaeskeygenassist': ('rvm', 'rm'),
    'vpmovmskb': ('rvm', 'rm'),
}


# VEX forms of AVX-512 instructions, from extensions that came after them:
# the bare name encodes as EVEX, and these only under `{vex}`.
SIMD_EVEX_FIRST = ('vcvtneps2bf16', 'vpdpbusd', 'vpdpbusds', 'vpdpwssd',
                   'vpdpwssds', 'vpmadd52huq', 'vpmadd52luq')


def simd_length_aliases(forms):
    """The AT&T `x` / `y` spellings of a mnemonic whose 128- and 256-bit
    forms differ only in a register-or-memory slot: the memory operand alone
    cannot say which, so the suffix does."""
    out = []
    by = {}
    for f in forms:
        by.setdefault(f['mnem'], []).append(f)
    for mnem, fs in by.items():
        for f16 in fs:
            for f32 in fs:
                a, b = (re.findall(r'\w+(?:\([^)]*\))?', f['ops']) for f in (f16, f32))
                diff = [i for i in range(len(a)) if len(a) == len(b) and a[i] != b[i]]
                if len(diff) == 1 and (a[diff[0]], b[diff[0]]) == ('VM(16, 16)', 'VM(32, 32)'):
                    out.append(dict(f16, mnem=mnem + 'x'))
                    out.append(dict(f32, mnem=mnem + 'y'))
    return out


def simd_pattern(raw, lx, wy):
    """The VPat of an operand spelling at vector length `lx` (16 / 32) and
    `ry` width `wy` (4 / 8), or None outside the model."""
    raw = re.sub(r'\[[^\]]*\]', '', raw)
    vec = {'mm': 8, 'xmm': 16, 'ymm': 32, 'zmm': 64, 'xy': lx}
    mem = {'m8': 1, 'm16': 2, 'm32': 4, 'm64': 8, 'm128': 16, 'm256': 32,
           'm384': 48, 'm512': 64, 'mxy': lx, 'my': wy}
    gp = {'r32': 4, 'r64': 8, 'ry': wy}
    a, _, b = raw.partition('/')
    a, _, at = a.partition('@')
    if b and b not in mem:
        return None
    if a in vec:
        reg = vec[a]
        return f'VM({reg}, {mem[b]})' if b else f'V({reg})'
    if a in gp:
        return f'RM({gp[a]}, {mem[b]})' if b else f'R({gp[a]})'
    if a == 'k':
        return f'KM({mem[b]})' if b else 'K'
    if a in mem and not b:
        return f'M({mem[a]})'
    if a == 'imm8':
        return 'Imm8'
    # A VSIB address: an index vector of x / y / z width, elements 32 or 64
    # bits wide.
    mv = re.fullmatch(r'vm(?:32|64)([xyz])', a)
    if mv and not b:
        return f'Vsib({ {"x": 16, "y": 32, "z": 64}[mv.group(1)] })'
    return None


ROW_ERRORS = []


def check_rows():
    if ROW_ERRORS:
        sys.exit('database rows the generator cannot place:\n  ' + '\n  '.join(ROW_ERRORS))


def simd_forms(d):
    forms = []
    for g in d['instructions']:
        for it in g['instructions']:
            enc = it.get('any') or it.get('x64')
            if enc and (g['category'] in SIMD_CATS
                        or g['category'] in CATS and enc.partition(':')[2].split()[0].startswith('VEX.')):
                forms += simd_row(it['inst'], enc)
    check_rows()
    forms += simd_length_aliases(forms)
    # `movd` / `vmovd` with a 64-bit general register is `movq` / `vmovq`.
    forms += [dict(f, mnem=f['mnem'][:-1] + 'd') for f in forms
              if f['mnem'] in ('movq', 'vmovq') and re.search(r'\bR(?:M)?\(8', f['ops'])]
    forms.sort(key=lambda f: f['mnem'])
    return forms


def simd_row(sig, enc):
    mnem, ops = sig_ops(sig)
    if mnem in SIMD_FIXES:
        enc = enc.replace(*SIMD_FIXES[mnem])
    tag, _, enc = enc.partition(':')
    roles = SIMD_TAGS.get(tag.strip())
    explicit = [o['raw'] for o in ops if not o['implicit']]
    if roles is None or sum(1 for o in explicit if o == 'imm8') > 1:
        return []
    toks = enc.split()
    vex = toks[0].startswith('VEX.')
    if not vex and any(t.startswith(('XOP', 'EVEX')) for t in toks):
        return []
    lens, ws, pp, mp, rexw = [None], [None], 0, None, False
    if vex:
        fields = toks.pop(0).split('.')[1:]
        lfield = fields.pop(0)
        lens = {'Lxy': [16, 32], '128': [0], '256': [1], 'LIG': [0], 'LZ': [0],
                'L0': [0], 'L1': [1]}.get(lfield)
        if lens is None:
            return []
        if fields[0] in SIMD_PP:
            pp = SIMD_PP[fields.pop(0)]
        mp = SIMD_MAP.get(fields.pop(0))
        wf = fields.pop(0)
        ws = {'W0': [False], 'WIG': [False], 'W1': [True], 'Wy': [4, 8]}[wf]
    else:
        while toks and toks[0] in ('NP', '66', 'F2', 'F3', 'REX.W'):
            t = toks.pop(0)
            rexw |= t == 'REX.W'
            pp = SIMD_PP.get(t, pp)
        if toks[:1] != ['0F']:
            return []
        toks.pop(0)
        mp = 1
        if toks[:1] in (['38'], ['3A']):
            mp = SIMD_MAP['0F' + toks.pop(0)]
        # A legacy `ry` row is both widths, REX.W selecting the wider.
        if any(re.match(r'^r?y\b|^ry/', o) for o in explicit):
            ws = [4, 8]
    opcode, ext, is4 = int(toks.pop(0), 16), None, False
    for t in toks:
        mo = re.match(r'^/([0-7])$', t) or re.match(r'^(?:!\(11\)|11):([01]{3}):bbb$', t)
        if mo:
            ext = int(mo.group(1), 2) if len(mo.group(1)) == 3 else int(mo.group(1))
        elif t == '/is4':
            is4 = True
        elif t not in ('/r', 'ib') and not re.match(r'^(?:!\(11\)|11):rrr:bbb$', t):
            return []
    if mp is None or is4 != (roles[3] is not None):
        return []
    out = []
    for l in lens:
        for w in ws:
            lx = l if l in (16, 32) else 16
            wy = w if w in (4, 8) else 4
            pats = [simd_pattern(o, lx, wy) for o in explicit]
            if None in pats:
                break
            # The tag counts the implicit operands; the form lists the
            # written ones.
            written = [i for i, o in enumerate(ops) if not o['implicit']]
            if any(r is not None and int(r) >= len(ops) for r in roles):
                ROW_ERRORS.append(f'{sig}: tag {tag.strip()} names an operand it lacks')
                break
            idx = [r if r is None else str(written.index(int(r))) if int(r) in written
                   else 'implicit' for r in roles]
            if 'implicit' in idx:
                break
            if any(r is not None and pats[int(r)] == 'Imm8' for r in idx):
                ROW_ERRORS.append(f'{sig}: tag {tag.strip()} puts an immediate in a register field')
                break
            reg, rm, vvvv, is4i = idx
            # A memory slot is the ModRM.rm one whatever the tag says
            # (`movntsd m64, xmm` is tagged `rm`).
            if reg and rm and pats[int(reg)].startswith('M(') and not pats[int(rm)].startswith(('M(', 'VM', 'RM', 'KM')):
                reg, rm = rm, reg
            if ext is not None:
                reg = f'EXT | {ext}' if ext else 'EXT'
            out.append({
                'mnem': mnem, 'ops': ', '.join(pats), 'vex': str(vex).lower(),
                'pp': pp, 'map': mp, 'opcode': f'0x{opcode:02X}',
                'l': {16: 0, 32: 1}.get(l, l or 0),
                'w': str(w in (True, 8) or rexw).lower(),
                'reg': reg or 'NONE', 'rm': rm or 'NONE', 'vvvv': vvvv or 'NONE',
                'is4': is4i or 'NONE', 'src': f'{sig.strip()}  {enc.strip()}',
                # A trailing `<xmm0>` the form reads, which AT&T may write out.
                'xmm0': str(bool(re.search(r'(?:^|,\s*)<xmm0>\s*$', sig))).lower()})
    return out


def emit_simd(forms, out):
    lines = [
        '// @generated by tools/gen_isa.py from an external instruction-set',
        '// database. Do not edit by hand; re-run the generator to update.',
        '//',
        '// The x86 SSE, AVX and opmask catalog interpreted by `super::simd`.',
        '',
        'use super::simd::{EXT, NONE, VForm, VPat::*};',
        '',
        '#[rustfmt::skip]',
        'pub(crate) static FORMS: &[VForm] = &[',
    ]
    for f in forms:
        lines.append(
            f'    VForm {{ mnemonic: "{f["mnem"]}", ops: &[{f["ops"]}], '
            f'vex: {f["vex"]}, pp: {f["pp"]}, map: {f["map"]}, opcode: {f["opcode"]}, '
            f'l: {f["l"]}, w: {f["w"]}, reg: {f["reg"]}, rm: {f["rm"]}, '
            f'vvvv: {f["vvvv"]}, is4: {f["is4"]}, xmm0: {f["xmm0"]} }},  // {f["src"]}')
    lines += ['];', '']
    names = []
    for f in forms:
        if not names or names[-1] != f['mnem']:
            names.append(f['mnem'])
    start, at = [], 0
    for n in names:
        start.append(at)
        at += sum(1 for f in forms if f['mnem'] == n)
    start.append(at)
    lines.append('/// Every mnemonic of [`FORMS`], in its order.')
    lines.append('#[derive(Debug, Clone, Copy, PartialEq, Eq)]')
    lines.append('pub enum SMnem {')
    lines += [f'    {n[0].upper() + n[1:]},' for n in names]
    lines += ['}', '']
    lines.append('/// [`SMnem`]\'s variants, in order.')
    lines.append('#[rustfmt::skip]')
    lines.append('pub(crate) static SMNEMS: &[SMnem] = &[')
    lines += [f'    SMnem::{n[0].upper() + n[1:]},' for n in names]
    lines += ['];', '']
    lines.append('/// Where each [`SMnem`]\'s forms start in [`FORMS`]; the next entry ends them.')
    lines.append('#[rustfmt::skip]')
    lines.append('pub(crate) static START: &[u16] = &[')
    for i in range(0, len(start), 16):
        lines.append('    ' + ', '.join(str(x) for x in start[i:i + 16]) + ',')
    lines += ['];', '']
    lines.append('/// VEX forms the bare name does not select; `{vex}` does.')
    lines.append('pub(crate) static EVEX_FIRST: &[&str] = &[')
    names = {f['mnem'] for f in forms}
    lines += [f'    "{m}",' for m in sorted(names)
              if m in SIMD_EVEX_FIRST or m[:-1] in SIMD_EVEX_FIRST and m[-1] in 'xy']
    lines += ['];', '']
    open(out, 'w').write('\n'.join(lines))
    print(f'wrote {len(forms)} forms to {out}', file=sys.stderr)


# The EVEX catalog: the AVX-512 rows. Under a broadcast the disp8 scale is the
# element; otherwise it is the memory operand's width, but for the compress /
# expand forms (`t1s` over a full vector), whose scale is one element.
EVEX_CATS = ('AVX512 SIMD', 'AVX512 SIMD CRYPTO_HASH', 'AVX512 MASK')
EVEX_MAP = {'0F': 1, '0F38': 2, '0F3A': 3, 'MAP5': 5, 'MAP6': 6}
# `vandnps` is `NP 0F 55` and `vmovntps` `NP 0F 2B`; the database gives both
# the `66` prefix, and the first no map. It tags four rows of two operands
# `rvm`. A row with no W field (`vpabsb`, `vpminub`) ignores W. A row tagged
# `rm` with three register operands (`vgetmantss`, `vpshufbitqmb`) reads its
# middle one from EVEX.vvvv.
EVEX_FIXES = {'vandnps': ('EVEX.xyz.66.W0', 'EVEX.xyz.0F.W0'),
              'vmovntps': ('EVEX.xyz.66.0F.W0', 'EVEX.xyz.0F.W0'),
              'vmovshdup': ('rvm:', 'rm :'), 'vmovsldup': ('rvm:', 'rm :'),
              'vpcompressb': ('rvm:', 'mr :'), 'vpcompressw': ('rvm:', 'mr :')}
# What the SDM lets a row take beside its operands, where the database has
# another thing or nothing: the opmask of a scalar store, and `{sae}`. An
# exact conversion has no rounding mode.
EVEX_DECORATIONS = {'vcvtps2pd': ('{er}', '{sae}'), 'vcvtudq2pd': ('{er}', ''),
                    'vmovsd': ('W:m64,', 'W:m64 {k},'), 'vmovss': ('W:m32,', 'W:m32 {k},'),
                    'vmovsh': ('W:m16,', 'W:m16 {k},'),
                    **{f'vreduce{t}': ('imm8', 'imm8 {sae}') for t in ('pd', 'ps', 'sd', 'ss')}}
# Rows the database lets take an opmask they have none of; the qword
# `vpconflictq`, whose broadcast element it gives as a dword; the GF2^8
# affine transforms, whose `m64bcst` it leaves out. A 32-bit integer is a
# `double` exactly, so these have a rounding mode for 64-bit ones alone.
EVEX_EXACT_32 = ('vcvtsi2sd', 'vcvtusi2sd')
EVEX_UNMASKED = ('vmovw', 'vpinsrb', 'vpinsrd', 'vpinsrq', 'vpinsrw')
EVEX_BCAST = {'vpconflictq': 8, 'vgf2p8affineqb': 8, 'vgf2p8affineinvqb': 8}


def evex_forms(d):
    forms = []
    for g in d['instructions']:
        if g['category'] not in EVEX_CATS:
            continue
        for it in g['instructions']:
            enc = it.get('any') or it.get('x64')
            if enc and enc.partition(':')[2].split()[0].startswith('EVEX.'):
                forms += evex_row(it['inst'], enc, it.get('tt', ''))
    check_rows()
    forms.sort(key=lambda f: f['mnem'])
    return forms


def evex_row(sig, enc, tt):
    mnem, ops = sig_ops(sig)
    if mnem in EVEX_FIXES:
        enc = enc.replace(*EVEX_FIXES[mnem])
    if mnem in EVEX_DECORATIONS:
        sig = sig.replace(*EVEX_DECORATIONS[mnem])
        ops = sig_ops(sig)[1]
    tag, _, enc = enc.partition(':')
    roles = SIMD_TAGS.get(tag.strip())
    if roles is None or roles[3] is not None:
        return []
    toks = enc.split()
    fields = toks.pop(0).split('.')[1:]
    lens = {'xyz': [16, 32, 64], '128': [16], '256': [32], '512': [64], 'LIG': [0]}.get(fields.pop(0))
    if lens is None:
        return []
    pp = SIMD_PP[fields.pop(0)] if fields[0] in SIMD_PP else 0
    mp = EVEX_MAP.get(fields.pop(0))
    ws = {'W0': [False], 'WIG': [False], 'W1': [True], 'Wy': [4, 8]}.get(fields.pop(0) if fields else 'WIG')
    if mp is None or ws is None:
        return []
    opcode, ext = int(toks.pop(0), 16), None
    for t in toks:
        mo = re.match(r'^/([0-7])$', t) or re.match(r'^(?:!\(11\)|11):([01]{3}):bbb$', t)
        if mo:
            ext = int(mo.group(1), 2) if len(mo.group(1)) == 3 else int(mo.group(1))
        elif t not in ('/r', 'ib') and not re.match(r'^(?:!\(11\)|11):rrr:bbb$', t):
            return []
    written = [o for o in ops if not o['implicit']]
    out = []
    for l in lens:
        for w in ws:
            lx = l or 16
            wy = w if w in (4, 8) else 4
            pats, masking, bcast, rc = [], 0, 0, 0
            for o in written:
                raw = o['raw']
                deco = re.findall(r'\{([^}]*)\}', raw)
                raw = re.sub(r'\s*\{[^}]*\}', '', raw).strip()
                for dd in deco:
                    if dd.startswith('k'):
                        # `k_zeroing` on a mask destination zeroes under
                        # the mask with EVEX.z clear: merge-masking only.
                        masking = 2 if 'z' in dd.split('|') else 1
                    # Embedded rounding (`{er}`) or exception suppression
                    # (`{sae}`): on a scalar row, or a packed one at 512 bits.
                    elif dd in ('er', 'sae') and l in (0, 64):
                        rc = 2 if dd == 'er' else 1
                mb = re.search(r'/b(16|32|64)$', raw)
                if mb:
                    bcast = int(mb.group(1)) // 8
                    raw = raw[:mb.start()]
                # `xxy` / `xxx`: the register holding half / a quarter of the
                # vector, and memory of that width.
                name = {16: 'xmm', 32: 'ymm', 64: 'zmm'}
                for k, reg, mem in (('xyz', lx, lx), ('xxy', max(16, lx // 2), lx // 2),
                                    ('xxx', 16, lx // 4)):
                    raw = raw.replace('m' + k, f'm{mem * 8}').replace(k, name[reg])
                pat = simd_pattern(raw, lx, wy)
                if pat is None:
                    break
                pats.append(pat)
            if len(pats) != len(written):
                break
            idx = [r if r is None else str(r) for r in roles]
            if any(r is not None and int(r) >= len(pats) for r in idx):
                ROW_ERRORS.append(f'{sig}: tag {tag.strip()} names an operand it lacks')
                break
            if tag.strip() == 'rm' and sum(p != 'Imm8' for p in pats) == 3:
                idx = [str(r) for r in (0, 2, 1)] + [None]
            reg, rm, vvvv, _ = idx
            if reg and rm and pats[int(reg)].startswith('M(') and not pats[int(rm)].startswith(('M(', 'VM', 'RM', 'KM')):
                reg, rm = rm, reg
            if ext is not None:
                reg = f'EXT | {ext}' if ext else 'EXT'
            if mnem in EVEX_UNMASKED:
                masking = 0
            if mnem in EVEX_EXACT_32 and w == 4:
                rc = 0
            bcast = EVEX_BCAST.get(mnem, bcast)
            mems = [int(m) for p in pats for m in re.findall(r'(?:VM|RM|KM)\(\d+, (\d+)\)|M\((\d+)\)', p) for m in m if m]
            n = mems[0] if mems else 1
            if tt == 't1s' and mems and n == lx and l:
                n = {'b': 1, 'w': 2}.get(mnem[-1], 8 if w in (True, 8) else 4) if mnem.startswith(('vpcompress', 'vpexpand')) else (8 if w in (True, 8) else 4)
            # A gather or scatter scales disp8 by the element it moves.
            if any(p.startswith('Vsib') for p in pats):
                n = 8 if w in (True, 8) else 4
            out.append({
                'mnem': mnem, 'ops': ', '.join(pats), 'pp': pp, 'map': mp,
                'opcode': f'0x{opcode:02X}', 'l': {0: 0, 16: 0, 32: 1, 64: 2}[l],
                'w': str(w in (True, 8)).lower(), 'reg': reg or 'NONE', 'rm': rm or 'NONE',
                'vvvv': vvvv or 'NONE', 'masking': masking, 'n': n, 'bcast': bcast,
                'rc': rc, 'src': f'{sig.strip()}  {enc.strip()}'})
    return out


def emit_evex(forms, out):
    lines = [
        '// @generated by tools/gen_isa.py from an external instruction-set',
        '// database. Do not edit by hand; re-run the generator to update.',
        '//',
        '// The x86 AVX-512 catalog interpreted by `super::simd`.',
        '',
        'use super::simd::{EForm, EXT, NONE, VPat::*};',
        '',
        '#[rustfmt::skip]',
        'pub(crate) static FORMS: &[EForm] = &[',
    ]
    for f in forms:
        lines.append(
            f'    EForm {{ mnemonic: "{f["mnem"]}", ops: &[{f["ops"]}], pp: {f["pp"]}, '
            f'map: {f["map"]}, opcode: {f["opcode"]}, l: {f["l"]}, w: {f["w"]}, '
            f'reg: {f["reg"]}, rm: {f["rm"]}, vvvv: {f["vvvv"]}, masking: {f["masking"]}, '
            f'n: {f["n"]}, bcast: {f["bcast"]}, rc: {f["rc"]} }},  // {f["src"]}')
    lines += ['];', '']
    open(out, 'w').write('\n'.join(lines))
    print(f'wrote {len(forms)} forms to {out}', file=sys.stderr)


def schema_row(it):
    """A row in the schema `main` reads: the signature under its mode key and
    the encoding under `op`. The current database puts the signature under
    `inst` and `tag : encoding` under the mode key."""
    if 'inst' not in it:
        return it
    for mode in ('any', 'x64', 'x86', 'apx'):
        if mode in it:
            tag, _, enc = it[mode].partition(':')
            return {mode: it['inst'], 'op': f'[{tag.strip().upper()}] {enc.strip()}'}
    return {}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--db', required=True)
    ap.add_argument('--out', required=True)
    ap.add_argument('--simd-out')
    ap.add_argument('--evex-out')
    args = ap.parse_args()
    d = json.load(open(args.db))
    if args.simd_out:
        emit_simd(simd_forms(d), args.simd_out)
    if args.evex_out:
        emit_evex(evex_forms(d), args.evex_out)
    aliases = d.get('aliases', {})
    # AT&T spellings the database does not carry; GCC inline asm uses these for
    # the accumulator sign-extends.
    att_aliases = {'cbw': ['cbtw'], 'cwd': ['cwtd'], 'cwde': ['cwtl'],
                   'cdqe': ['cltq'], 'cdq': ['cltd'], 'cqo': ['cqto'],
                   'xlatb': ['xlat']}
    forms = []
    seen = set()
    rows = [schema_row(it) for g in d['instructions'] if g['category'] in CATS
            for it in g['instructions']]
    rows += [{'any': sig, 'op': op} for sig, op in EXTRA]
    rows += [{'x86': sig, 'op': op} for sig, op in EXTRA_LEGACY]
    long_mnems = {sig_ops(it.get('any') or it.get('x64'))[0] for it in rows
                  if it.get('any') or it.get('x64')}
    for it in rows:
        sig = it.get('any') or it.get('x64')
        legacy = not sig and 'x86' in it
        if legacy:
            sig = it['x86']
            if sig_ops(sig)[0] in long_mnems | LEGACY_DENY:
                continue
        if not sig:
            continue
        mnem, ops = sig_ops(sig)
        if mnem in DENY:
            continue
        enc = parse_op(it['op'])
        if enc is None:
            continue
        opbytes = ' '.join(f'{b:02X}' for b in enc['pp'] + enc['opbytes'])
        mnem = RENAME.get((mnem, opbytes), mnem)
        if fix := OPERAND_FIX.get((mnem, opbytes)):
            ops = [dict(o, raw=fix.get(o['raw'], o['raw'])) for o in ops]
        # Emit the canonical mnemonic and every alias spelling of it (the
        # condition-code aliases: sete == setz, and so on).
        alias_names = aliases.get(mnem, {}).get('aliases', []) + att_aliases.get(mnem, [])
        for name in [mnem] + alias_names:
            f = build_form(name, ops, enc)
            if f is None:
                continue
            f['legacy'] = str(legacy).lower()
            key = (f['mnem'], f['ops'], f['opcode'], f['imm'])
            if key in seen:
                continue
            seen.add(key)
            forms.append(f)
    # An operandless form's implicit registers fix its width when the opcode
    # has members at other widths (`cbw` / `cwde` / `cdqe` on `98`), so the
    # mode's own operand size does not stand in for it.
    def opcode_key(f):
        pp = f['pp'].split(', ') if f['pp'] else []
        return (f['map'], f['opcode'], tuple(pp[1:] if pp[:1] == ['0x66'] else pp))
    widths = {}
    for f in forms:
        if not f['ops'] and f['implicit_w']:
            widths.setdefault(opcode_key(f), set()).add(f['implicit_w'])
    for f in forms:
        many = len(widths.get(opcode_key(f), ())) > 1
        f['width'] = f['implicit_w'] if not f['ops'] and many else 0
    # Sort by mnemonic so the consumer can binary-search the catalog; the sort
    # is stable, preserving database (preference) order among a mnemonic's forms
    # for the shortest-encoding tie-break.
    forms.sort(key=lambda f: f['mnem'])
    emit(forms, args.out)


def emit(forms, out):
    lines = []
    lines.append('// @generated by tools/gen_isa.py from an external instruction-set')
    lines.append('// database. Do not edit by hand; re-run the generator to update.')
    lines.append('//')
    lines.append('// The x86-64 GP / system encoder catalog interpreted by')
    lines.append('// `super::table::encode`.')
    lines.append('')
    lines.append('use super::table::{Form, ImmC, Map, OpPat::*, RegField::*, RexW::*, W};')
    lines.append('use Mnem::*;')
    lines.append('')
    # One enum variant per distinct mnemonic, in the same (sorted) order as the
    # catalog, so `Mnem`'s derived Ord matches the FORMS row order and the
    # encoder can binary-search on the integer discriminant.
    mnems = sorted({f['mnem'] for f in forms})

    def variant(m):
        return m[0].upper() + m[1:]

    lines.append('/// Every mnemonic the catalog encodes. Generated; the native emitter')
    lines.append('/// passes these instead of strings, and the inline-asm parser maps a')
    lines.append('/// token to one via `Mnem::from_name`.')
    lines.append('#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]')
    lines.append('pub(crate) enum Mnem {')
    for m in mnems:
        lines.append(f'    {variant(m)},')
    lines.append('}')
    lines.append('')
    lines.append('#[rustfmt::skip]')
    lines.append('pub(crate) static FORMS: &[Form] = &[')
    for f in forms:
        lines.append(
            f'    Form {{ mnem: {variant(f["mnem"])}, mnemonic: "{f["mnem"]}", '
            f'ops: &[{f["ops"]}], '
            f'pp: &[{f["pp"]}], map: Map::{f["map"]}, opcode: &[{f["opcode"]}], '
            f'plus_r: {f["plus_r"]}, rexw: {f["rexw"]}, reg: {f["reg"]}, '
            f'rm: {f["rm"]}, imm: {f["imm"]}, imm_op: {f["imm_op"]}, '
            f'imm2: {f["imm2"]}, legacy: {f["legacy"]}, width: {f["width"]} }},'
            f'  // {f["src"]}')
    lines.append('];')
    lines.append('')
    open(out, 'w').write('\n'.join(lines))
    print(f'wrote {len(forms)} forms to {out}', file=sys.stderr)


if __name__ == '__main__':
    main()
