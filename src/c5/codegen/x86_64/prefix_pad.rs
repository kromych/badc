//! Branch-group padding as redundant segment prefixes on the instructions
//! ahead of the group, as GNU as pads under `-malign-branch-prefix-size=5`;
//! NOPs only where they cannot take all of it. The first pass records each
//! group's run: the instructions since the last transfer, inline assembly or
//! undescribed bytes. A run holds no branch or padding, so the second pass
//! places the group's padding at the run's first instruction.

use alloc::vec::Vec;

/// GNU as's `-malign-branch-prefix-size` default and limit.
const MAX_PREFIXES: u8 = 5;

/// A group that may pad: first-pass offsets of its run and padding, the bytes
/// between padding and group, its second-pass length or the `(first branch,
/// open)` that decide it, and `(instruction, room)` per candidate.
struct Request {
    from: usize,
    at: usize,
    lead: usize,
    len: usize,
    open: Option<(usize, usize)>,
    cands: Vec<(u32, u8)>,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Pass {
    #[default]
    Off,
    Record,
    Apply,
}

/// One function's prefix padding over the two passes of its block loop.
#[derive(Default)]
pub(crate) struct PrefixPads {
    pass: Pass,
    /// Table-encoded instructions begun in this pass.
    insns: u32,
    /// First pass: where the run's described code ends (none outside the
    /// blocks), the block's start, the last instruction found to lead no
    /// transfer, and the run's `(instruction, at, room)`.
    tiled: Option<usize>,
    block: usize,
    plain: Option<usize>,
    run: Vec<(u32, usize, u8)>,
    requests: Vec<Request>,
    /// Second pass: the next request, the run's `(instruction, count)` and
    /// the next to emit, and where the group's padding then falls.
    next: usize,
    placed: Vec<(u32, u8)>,
    taken: usize,
    expect: Option<usize>,
}

impl PrefixPads {
    pub(crate) fn recording() -> Self {
        Self {
            pass: Pass::Record,
            ..Self::default()
        }
    }

    pub(crate) fn begin_pass(&mut self) {
        self.insns = 0;
        self.next = 0;
        self.hold();
        self.placed.clear();
        self.expect = None;
    }

    /// The first pass ended: each group's length in the second.
    pub(crate) fn plan(&mut self, prev: &[u8], closed: &[bool]) {
        if self.pass != Pass::Record {
            return;
        }
        for r in &mut self.requests {
            if let Some((first, open)) = r.open {
                r.len = match closed.get(open) {
                    Some(true) => usize::from(prev.get(first).copied().unwrap_or(0)),
                    _ => 0,
                };
            }
        }
        self.requests.retain(|r| r.len > 0 && r.lead + r.len < 32);
        self.pass = Pass::Apply;
    }

    #[inline(always)]
    pub(crate) fn tracking(&self) -> bool {
        self.tiled.is_some()
    }

    /// A block begins at `at`; a run goes on from the block falling into it.
    pub(crate) fn enter_block(&mut self, at: usize) {
        if self.pass == Pass::Record {
            self.block = at;
            self.resume(at);
        }
    }

    /// Inline assembly or the code past the blocks follows.
    pub(crate) fn hold(&mut self) {
        self.tiled = None;
        self.run.clear();
    }

    pub(crate) fn resume(&mut self, at: usize) {
        if self.pass == Pass::Record && self.tiled != Some(at) {
            self.run.clear();
            self.tiled = Some(at);
        }
    }

    pub(crate) fn truncated(&mut self, len: usize) {
        self.plain = None;
        if self.tiled.is_some_and(|t| t > len) {
            self.run.clear();
            self.tiled = Some(len);
        }
    }

    /// The instruction at `at` ends `code`.
    #[inline]
    pub(crate) fn described(&mut self, code: &[u8], at: usize) {
        if self.tiled != Some(at) || (self.plain != Some(at) && room(&code[at..]).is_none()) {
            self.run.clear();
        }
        self.tiled = Some(code.len());
    }

    /// A forward rel8 jump lands at `target`, which no prefix may precede.
    pub(crate) fn landed(&mut self, target: usize) {
        self.run.retain(|c| c.1 >= target);
    }

    /// A group whose padding goes at `at`, `lead` bytes ahead of it. Returns
    /// where its prefixes may start when in an earlier block, for relaxation.
    pub(crate) fn group(
        &mut self,
        at: usize,
        lead: usize,
        len: usize,
        open: Option<(usize, usize)>,
    ) -> Option<usize> {
        match self.pass {
            Pass::Off => None,
            Pass::Record => {
                let mut earlier = None;
                if self.tiled == Some(at)
                    && let Some(&(_, from, _)) = self.run.first()
                {
                    let cands = self.run.iter().map(|&(n, _, r)| (n, r)).collect();
                    self.requests.push(Request {
                        from,
                        at,
                        lead,
                        len,
                        open,
                        cands,
                    });
                    earlier = (from < self.block).then_some(from);
                }
                self.run.clear();
                earlier
            }
            Pass::Apply => {
                debug_assert!(
                    self.expect.is_none_or(|e| e == at),
                    "prefix padding planned the group at {:?}, it is at {at}",
                    self.expect
                );
                self.expect = None;
                self.placed.clear();
                self.taken = 0;
                None
            }
        }
    }

    pub(crate) fn cut(&mut self) {
        self.run.clear();
    }

    /// The prefixes and their byte ahead of `insn`, encoded next at `at`.
    #[inline]
    pub(crate) fn begin_insn(&mut self, at: usize, insn: &[u8]) -> (u8, u8) {
        let n = self.insns;
        match self.pass {
            Pass::Off => return (0, 0),
            Pass::Record => {
                self.insns += 1;
                if self.tiled == Some(at) {
                    let room = room(insn);
                    self.plain = room.map(|_| at);
                    if let Some((r, _)) = room
                        && r > 0
                    {
                        self.run.push((n, at, r));
                    }
                }
                return (0, 0);
            }
            Pass::Apply => self.insns += 1,
        }
        while let Some(r) = self.requests.get(self.next)
            && r.cands[0].0 <= n
        {
            self.next += 1;
            if r.cands[0].0 == n {
                self.place(at);
            }
        }
        let Some(&(k, count)) = self.placed.get(self.taken) else {
            return (0, 0);
        };
        if k != n {
            return (0, 0);
        }
        self.taken += 1;
        room(insn).map_or((0, 0), |(r, b)| (count.min(r), b))
    }

    /// Request `next - 1`'s run begins at `at`: place all its group's padding.
    fn place(&mut self, at: usize) {
        let r = &self.requests[self.next - 1];
        let point = at + (r.at - r.from);
        let off = (point + r.lead) % 32;
        if off + r.len < 32 {
            return;
        }
        let need = 32 - off;
        if r.cands.iter().map(|c| usize::from(c.1)).sum::<usize>() < need {
            return;
        }
        self.placed.clear();
        self.taken = 0;
        let mut left = need;
        for &(n, room) in &r.cands {
            let k = left.min(usize::from(room));
            if k > 0 {
                self.placed.push((n, k as u8));
            }
            left -= k;
        }
        self.expect = Some(point + need);
    }
}

/// The prefixes `insn` takes by GNU as's count, and their byte: its own
/// override, else `cs`. None for transfers; no room without operands, for
/// hint NOPs and x87, or RIP-relative, where a GOT or TLS relocation may sit.
pub(crate) fn room(insn: &[u8]) -> Option<(u8, u8)> {
    let mut i = 0;
    let mut count = 0u8;
    let mut seg = None;
    while let Some(&b) = insn.get(i)
        && matches!(
            b,
            0x26 | 0x2E | 0x36 | 0x3E | 0x64 | 0x65 | 0x66 | 0x67 | 0xF0 | 0xF2 | 0xF3
        )
    {
        if !matches!(b, 0x66 | 0x67 | 0xF0 | 0xF2 | 0xF3) {
            seg = Some(b);
        }
        count += 1;
        i += 1;
    }
    if insn.get(i).is_some_and(|b| b & 0xF0 == 0x40) {
        count += 1;
        i += 1;
    }
    // VEX / EVEX bytes, map (1: 0F, 2: 0F 38, 3: 0F 3A), opcode, ModRM.
    let (vex, map, op, m) = match *insn.get(i)? {
        0xC5 => (2, 1, *insn.get(i + 2)?, i + 3),
        0xC4 => (3, insn.get(i + 1)? & 0x1F, *insn.get(i + 3)?, i + 4),
        0x62 => (4, insn.get(i + 1)? & 0x07, *insn.get(i + 4)?, i + 5),
        0x0F => match *insn.get(i + 1)? {
            0x38 => (0, 2, *insn.get(i + 2)?, i + 3),
            0x3A => (0, 3, *insn.get(i + 2)?, i + 3),
            o => (0, 1, o, i + 2),
        },
        o => (0, 0, o, i + 1),
    };
    count += if vex > 0 { vex } else { map.min(2) };
    let modrm = insn.get(m).copied();
    let reg = modrm.map_or(0, |m| (m >> 3) & 7);
    let transfer = match (vex, map) {
        (0, 0) => {
            matches!(op, 0x70..=0x7F | 0x9A | 0xC2 | 0xC3 | 0xCA..=0xCF | 0xE0..=0xE3 | 0xE8..=0xEB | 0xF1 | 0xF4)
                || (op == 0xFF && (2..=5).contains(&reg))
                || (matches!(op, 0xC6 | 0xC7) && modrm == Some(0xF8))
        }
        (0, 1) => {
            matches!(op, 0x00 | 0x01 | 0x05..=0x09 | 0x0B | 0x30..=0x37 | 0x80..=0x8F | 0xAA | 0xB9 | 0xFF)
        }
        _ => false,
    };
    if transfer {
        return None;
    }
    let has_modrm = match (vex, map) {
        (0, 0) => matches!(
            op,
            0x00..=0x03
                | 0x08..=0x0B
                | 0x10..=0x13
                | 0x18..=0x1B
                | 0x20..=0x23
                | 0x28..=0x2B
                | 0x30..=0x33
                | 0x38..=0x3B
                | 0x63
                | 0x69
                | 0x6B
                | 0x80..=0x8B
                | 0x8D
                | 0xC0
                | 0xC1
                | 0xC6
                | 0xC7
                | 0xD0..=0xD3
                | 0xF6
                | 0xF7
                | 0xFE
                | 0xFF
        ),
        (0, 1) => {
            !matches!(op, 0x0E | 0x0F | 0x18..=0x1F | 0x77 | 0xA0..=0xA2 | 0xA8 | 0xA9 | 0xAE | 0xC8..=0xCF)
        }
        (_, 1) => op != 0x77,
        _ => true,
    };
    let in_opcode = match (vex, map) {
        (0, 0) => {
            (op < 0x40 && matches!(op & 7, 4 | 5))
                || matches!(op, 0x50..=0x5F | 0x68 | 0x6A | 0x91..=0x97 | 0xA8 | 0xA9 | 0xB0..=0xBF)
        }
        (0, 1) => matches!(op, 0xC8..=0xCF),
        _ => false,
    };
    let byte = seg.unwrap_or(0x2E);
    let rip = has_modrm && modrm.is_some_and(|m| m & 0xC7 == 0x05);
    if rip || !(has_modrm || in_opcode) {
        return Some((0, byte));
    }
    let len = u8::try_from(insn.len()).unwrap_or(u8::MAX);
    let room = MAX_PREFIXES
        .min(15u8.saturating_sub(len))
        .saturating_sub(count);
    Some((room, byte))
}

#[cfg(test)]
mod tests {
    use super::room;

    #[test]
    fn room_counts_prefixes_escapes_and_length() {
        assert_eq!(room(&[0x48, 0xFF, 0xC5]), Some((4, 0x2E)));
        assert_eq!(room(&[0x81, 0xF9, 0x01, 0x01, 0, 0]), Some((5, 0x2E)));
        assert_eq!(room(&[0x48, 0x0F, 0xB6, 0x75, 0xFF]), Some((3, 0x2E)));
        assert_eq!(room(&[0xF3, 0x48, 0x0F, 0xB8, 0xC0]), Some((2, 0x2E)));
        assert_eq!(room(&[0x66, 0x0F, 0x38, 0x00, 0xC1]), Some((2, 0x2E)));
        assert_eq!(room(&[0xC5, 0xF8, 0x28, 0xC1]), Some((3, 0x2E)));
        assert_eq!(room(&[0xC4, 0xE2, 0x79, 0x00, 0xC1]), Some((2, 0x2E)));
        assert_eq!(room(&[0x62, 0xF1, 0x6D, 0x48, 0xFE, 0xD9]), Some((1, 0x2E)));
        // 12 bytes: GNU as takes the REX off the three to 15 too.
        let long = [0x48, 0xC7, 0x84, 0xCB, 0, 0, 1, 0, 1, 0, 0, 0];
        assert_eq!(room(&long), Some((2, 0x2E)));
        assert_eq!(room(&[0x64, 0x8B, 0x04, 0x25, 0, 0, 0, 0]), Some((4, 0x64)));
        assert_eq!(room(&[0xF0, 0x0F, 0xC1, 0x07]), Some((3, 0x2E)));
    }

    #[test]
    fn room_leaves_operandless_rip_relative_and_hint_instructions() {
        assert_eq!(room(&[0x48, 0x8B, 0x05, 0, 0, 0, 0]), Some((0, 0x2E)));
        for insn in [
            &[0x48, 0x98][..],
            &[0x90],
            &[0x0F, 0x1F, 0x00],
            &[0xF3, 0x0F, 0x1E, 0xFA],
            &[0xC5, 0xF8, 0x77],
            &[0xD9, 0x00],
        ] {
            assert_eq!(room(insn), Some((0, 0x2E)), "{insn:02x?}");
        }
    }

    #[test]
    fn room_ends_at_transfers() {
        for insn in [
            &[0x74, 0x00][..],
            &[0x0F, 0x84, 0, 0, 0, 0],
            &[0xE9, 0, 0, 0, 0],
            &[0xE8, 0, 0, 0, 0],
            &[0xC3],
            &[0xFF, 0xD0],
            &[0xFF, 0x25, 0, 0, 0, 0],
            &[0x0F, 0x0B],
            &[0x0F, 0x05],
            &[0xC7, 0xF8, 0, 0, 0, 0],
        ] {
            assert_eq!(room(insn), None, "{insn:02x?}");
        }
    }
}
