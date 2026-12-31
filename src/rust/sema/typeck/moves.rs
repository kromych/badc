//! Checks that a body uses a variable only while it has a value, moves only what it owns, and
//! writes only where it may.

use alloc::borrow::Cow;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::hash::HashMap;

use super::body::*;
use super::capture::{Mode, call_access, captures_of, has_destructor, taken};
use super::defs::AdtKind;
use super::flow::{Access, Event, Flow, Place, Point, Root, Step, Typed};
use super::select::Cx;
use super::ty::*;
use crate::rust::ast::FnKind;
use crate::rust::diag::{Phase, RustError};
use crate::rust::names;
use crate::rust::span::Span;

/// A variable or a part of one that moves on its own.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Path(u32);

struct PathInfo {
    place: Place,
    /// Its parts that are paths of their own.
    parts: Vec<(Step, Path)>,
}

/// What is known at a point, for each path.
#[derive(Clone, PartialEq, Eq)]
struct State {
    /// The value may have moved.
    moved: Bits,
    /// It may not have a value yet.
    unset: Bits,
    /// It may have got a value.
    set: Bits,
    /// It may still have one.
    held: Bits,
}

impl State {
    fn has_value(&self, path: Path) -> bool {
        !self.moved.has(path) && !self.unset.has(path)
    }
}

/// A bit for each path. Few bodies have more of them than one word has bits.
#[derive(Clone, PartialEq, Eq)]
enum Bits {
    Word(u64),
    Words(Vec<u64>),
}

impl Bits {
    fn new(len: usize) -> Self {
        match len {
            0..=64 => Self::Word(0),
            _ => Self::Words(alloc::vec![0; len.div_ceil(64)]),
        }
    }

    fn words(&self) -> &[u64] {
        match self {
            Self::Word(word) => core::slice::from_ref(word),
            Self::Words(words) => words,
        }
    }

    fn words_mut(&mut self) -> &mut [u64] {
        match self {
            Self::Word(word) => core::slice::from_mut(word),
            Self::Words(words) => words,
        }
    }

    fn has(&self, p: Path) -> bool {
        self.words()[p.0 as usize / 64] >> (p.0 % 64) & 1 != 0
    }

    fn put(&mut self, p: Path, value: bool) {
        let (word, bit) = (&mut self.words_mut()[p.0 as usize / 64], 1 << (p.0 % 64));
        match value {
            true => *word |= bit,
            false => *word &= !bit,
        }
    }

    /// Adds the bits of `other`. The result is whether there were new ones.
    fn join(&mut self, other: &Self) -> bool {
        let mut changed = false;
        for (a, b) in self.words_mut().iter_mut().zip(other.words()) {
            changed |= *b & !*a != 0;
            *a |= b;
        }
        changed
    }
}

impl State {
    fn join(&mut self, other: &Self) -> bool {
        let moved = self.moved.join(&other.moved);
        let unset = self.unset.join(&other.unset);
        let held = self.held.join(&other.held);
        self.set.join(&other.set) || moved || unset || held
    }
}

struct Check<'u, 'a> {
    cx: &'u mut Cx<'a>,
    out: &'u BodyTypes,
    flow: &'u Flow,
    paths: Vec<PathInfo>,
    /// The paths of whole variables and temporaries.
    variables: HashMap<Root, Path>,
    errors: Vec<RustError>,
    /// The errors about values that have moved, by their numbers, each with the point and the path.
    moved: Vec<(usize, u32, Path)>,
}

/// The uses that the events of a body make.
struct Uses<'u> {
    list: Vec<(Cow<'u, Place>, Access)>,
    /// Where in the list those of each point end.
    ends: Vec<u32>,
}

impl<'u> Uses<'u> {
    fn at(&self, point: usize) -> &[(Cow<'u, Place>, Access)] {
        let start = point.checked_sub(1).map_or(0, |before| self.ends[before]);
        &self.list[start as usize..self.ends[point] as usize]
    }
}

/// The ends of variables and temporaries, and the assignments, that are evaluated at compile
/// time, each with the types of the values that may still be there and the place in the source.
pub(super) fn held_at_ends(
    cx: &mut Cx<'_>,
    out: &BodyTypes,
    flow: &Flow,
) -> Vec<(Place, Vec<Ty>, Span)> {
    if flow.evaluated.is_empty() {
        return Vec::new();
    }
    let mut c = Check::new(cx, out, flow);
    let uses = c.find_paths();
    let states = c.states(&uses);
    let mut found = Vec::new();
    for &Point(i) in &flow.evaluated {
        let node = &flow.nodes[i as usize];
        let (Event::End(place) | Event::Drop(place)) = &node.event else {
            continue;
        };
        let (Some(state), Some((path, rest))) = (&states[i as usize], c.find(place)) else {
            continue;
        };
        let mut held = Vec::new();
        match rest.is_empty() {
            true => c.held(path, state, &mut held),
            // It is behind a pointer.
            false => held.push(place.ty()),
        }
        found.push((place.clone(), held, node.span));
    }
    found
}

/// The errors of the body, in the order of their places.
pub(super) fn check(cx: &mut Cx<'_>, out: &BodyTypes, flow: &Flow) -> Vec<RustError> {
    let mut c = Check::new(cx, out, flow);
    let uses = c.find_paths();
    let states = c.states(&uses);
    for (i, state) in states.iter().enumerate() {
        // Nothing leads to a point without a state.
        if let Some(state) = state {
            let mut state = state.clone();
            match &flow.nodes[i].event {
                Event::Capture(id) => c.check_named(*id, i as u32, &state),
                // To find the place takes the last pointer that leads there, which takes those
                // before it.
                Event::Name(place) => {
                    if let Some(pointer) = place.pointer() {
                        c.check_pointer(&pointer, i as u32, &state);
                    }
                }
                Event::Call(_) => {
                    for (place, access) in uses.at(i) {
                        if matches!(access, Access::Borrow | Access::BorrowMut) {
                            c.check_alignment(place, flow.nodes[i].span);
                        }
                    }
                }
                _ => {}
            }
            for (place, access) in uses.at(i) {
                c.check(place, *access, i as u32, &state);
                c.apply(place, *access, &mut state);
            }
        }
    }
    for (place, span) in &flow.packed {
        c.check_alignment(place, *span);
    }
    c.explain_moves(&uses, &states);
    c.errors.sort_by_key(|e| e.span);
    c.errors
}

impl<'u, 'a> Check<'u, 'a> {
    fn new(cx: &'u mut Cx<'a>, out: &'u BodyTypes, flow: &'u Flow) -> Self {
        Self {
            cx,
            out,
            flow,
            paths: Vec::new(),
            variables: HashMap::default(),
            errors: Vec::new(),
            moved: Vec::new(),
        }
    }

    /// The uses that the body makes, for which there are paths then.
    fn find_paths(&mut self) -> Uses<'u> {
        let flow = self.flow;
        let (list, ends) = (Vec::new(), Vec::with_capacity(flow.nodes.len()));
        let mut uses = Uses { list, ends };
        for node in &flow.nodes {
            self.uses(&node.event, &mut uses.list);
            uses.ends.push(uses.list.len() as u32);
        }
        for (place, access) in &uses.list {
            if matches!(access, Access::Move | Access::Assign | Access::Init) {
                self.path_of(place);
            }
        }
        for node in &flow.nodes {
            if let Event::Declare(id) = node.event {
                let ty = self.out.locals[id.0 as usize].ty;
                self.path_of(&Place::new(Root::Local(id), ty));
            }
        }
        uses
    }
}

impl Check<'_, '_> {
    /// No reference can point to a part of a packed struct or union that can need another
    /// alignment than it has there (Reference, `layout.repr.alignment`).
    fn check_alignment(&mut self, place: &Place, span: Span) {
        let Some(packing) = place.packing(self.cx) else {
            return;
        };
        let extent = self.cx.extent(place.ty());
        if extent.is_none_or(|e| e.align > u64::from(packing)) {
            let message = "reference to field of packed struct is unaligned";
            self.error(span, message.into());
        }
    }

    /// Adds the uses that an event makes to `out`.
    fn uses<'u>(&mut self, event: &'u Event, out: &mut Vec<(Cow<'u, Place>, Access)>) {
        match event {
            Event::Use(place, access) => {
                let access = taken(self.cx, *access, place.ty());
                out.push((Cow::Borrowed(place), access));
            }
            Event::Call(call) => {
                let access = call_access(self.cx, self.out, call);
                out.push((Cow::Borrowed(&call.place), access));
            }
            Event::Capture(id) => {
                for c in captures_of(self.cx, *id).iter() {
                    let access = match c.mode {
                        Mode::Ref => Access::Borrow,
                        Mode::Mut => Access::BorrowMut,
                        Mode::Value => taken(self.cx, Access::Take, c.place.ty()),
                    };
                    out.push((Cow::Owned(c.place.used(self.cx)), access));
                }
            }
            Event::None
            | Event::Name(_)
            | Event::Declare(_)
            | Event::Drop(_)
            | Event::End(_)
            | Event::Relocate(_)
            | Event::Activate(_) => {}
        }
    }

    /// What the patterns of a closure name has a value where the closure is made (Reference,
    /// `type.closure.capture.precision.wildcard.initialized`).
    fn check_named(&mut self, id: u32, at: u32, state: &State) {
        let Some(region) = self.flow.regions.iter().find(|r| r.id == id) else {
            return;
        };
        let own = self.out.closures[&id].locals.clone();
        for i in region.points.clone() {
            let node = &self.flow.nodes[i as usize];
            if let Event::Name(place) = &node.event
                && let Root::Local(local) = place.root
                && !own.contains(&local.0)
                && self.is_in_body(place, local, at)
            {
                self.check_value(place, Access::Inspect, node.span, at, state);
            }
        }
    }

    /// Whether the innermost body with the point `at` has the place in the variable `local`: a
    /// closure has only what it captures of a variable from around it.
    fn is_in_body(&mut self, place: &Place, local: LocalId, at: u32) -> bool {
        let Some(region) = self.region(at).filter(|_| !self.owner_of(local, at)) else {
            return true;
        };
        captures_of(self.cx, region).iter().any(|c| {
            let captured = c.place.used(self.cx);
            let mut steps = place.steps.iter().map(|s| s.0);
            captured.root == place.root && captured.steps.iter().all(|s| steps.next() == Some(s.0))
        })
    }

    /// The steps of `place` that lead to a part of the variable itself. The rest are behind
    /// a reference, or at a position that is not known.
    fn own_steps(&self, place: &Place) -> usize {
        let is_own = |i: usize| match place.steps[i].0 {
            Step::Deref => matches!(self.cx.kind(place.before(i)), TyKind::Adt(..)),
            Step::Field(_) | Step::Variant(_) | Step::Element(..) | Step::Elements(..) => true,
            Step::Overlap(_) | Step::Index | Step::FromEnd(..) | Step::Rest { .. } => false,
        };
        let count = place.steps.len();
        (0..count).find(|&i| !is_own(i)).unwrap_or(count)
    }

    fn new_path(&mut self, place: &Place, steps: usize) -> Path {
        let mut place = place.clone();
        place.steps.truncate(steps);
        let parts = Vec::new();
        self.paths.push(PathInfo { place, parts });
        Path(self.paths.len() as u32 - 1)
    }

    /// The part of `path` that `step` leads to.
    fn part_of(&self, path: Path, step: &Step) -> Option<Path> {
        let mut parts = self.paths[path.0 as usize].parts.iter();
        parts.find(|(s, _)| s == step).map(|(_, part)| *part)
    }

    /// Makes a path of the part of a variable that `place` is, or is in.
    fn path_of(&mut self, place: &Place) {
        let (Root::Local(_) | Root::Slot(_)) = place.root else {
            return;
        };
        let mut path = match self.variables.get(&place.root) {
            Some(path) => *path,
            None => {
                let path = self.new_path(place, 0);
                self.variables.insert(place.root, path);
                path
            }
        };
        for n in 0..self.own_steps(place) {
            let step = &place.steps[n].0;
            path = self.part_of(path, step).unwrap_or_else(|| {
                let part = self.new_path(place, n + 1);
                let parts = &mut self.paths[path.0 as usize].parts;
                parts.push((*step, part));
                part
            });
        }
    }

    /// The longest path that `place` is in, and the steps from there to the place.
    fn find<'p>(&self, place: &'p Place) -> Option<(Path, &'p [(Step, Typed)])> {
        let mut path = *self.variables.get(&place.root)?;
        for n in 0..self.own_steps(place) {
            match self.part_of(path, &place.steps[n].0) {
                Some(part) => path = part,
                None => return Some((path, &place.steps[n..])),
            }
        }
        Some((path, &place.steps[self.own_steps(place)..]))
    }

    fn with_parts(&self, path: Path, f: &mut dyn FnMut(Path)) {
        self.with_sharing(path, &[], f);
    }

    /// Calls `f` with `path` and with those of its parts that can share memory with the place to
    /// which `steps` lead from it.
    fn with_sharing(&self, path: Path, steps: &[(Step, Typed)], f: &mut dyn FnMut(Path)) {
        f(path);
        for (step, part) in &self.paths[path.0 as usize].parts {
            match steps {
                [] => self.with_sharing(*part, &[], f),
                // It can be each of the elements.
                [(Step::Index, _), rest @ ..] => self.with_sharing(*part, rest, f),
                [(own, _), rest @ ..] if own == step => self.with_sharing(*part, rest, f),
                _ => {}
            }
        }
    }

    /// The state before each point that control reaches.
    fn states(&self, uses: &Uses<'_>) -> Vec<Option<State>> {
        let count = self.flow.nodes.len();
        let next = self.flow.next();
        let mut states: Vec<Option<State>> = alloc::vec![None; count];
        let empty = Bits::new(self.paths.len());
        let mut set = empty.clone();
        // A closure starts with the variables around it, which have values.
        (0..self.paths.len()).for_each(|i| set.put(Path(i as u32), true));
        for region in &self.flow.regions {
            states[region.points.start as usize] = Some(State {
                moved: empty.clone(),
                unset: empty.clone(),
                set: set.clone(),
                held: set.clone(),
            });
        }
        states[0] = Some(State {
            moved: empty.clone(),
            unset: empty.clone(),
            set: empty.clone(),
            held: empty,
        });
        let mut open: Vec<u32> = (0..count as u32).rev().collect();
        let mut waits = alloc::vec![true; count];
        while let Some(i) = open.pop() {
            waits[i as usize] = false;
            let Some(mut state) = states[i as usize].clone() else {
                continue;
            };
            if let Event::Declare(id) = self.flow.nodes[i as usize].event
                && let Some(&path) = self.variables.get(&Root::Local(id))
            {
                self.with_parts(path, &mut |p| {
                    state.moved.put(p, false);
                    state.unset.put(p, true);
                    state.set.put(p, false);
                    state.held.put(p, false);
                });
            }
            for (place, access) in uses.at(i as usize) {
                self.apply(place, *access, &mut state);
            }
            if let Some(path) = self.emptied_at(i) {
                self.with_parts(path, &mut |p| state.held.put(p, false));
            }
            for &n in &next[i as usize] {
                let changed = match &mut states[n as usize] {
                    Some(known) => known.join(&state),
                    none => {
                        *none = Some(state.clone());
                        true
                    }
                };
                if changed && !core::mem::replace(&mut waits[n as usize], true) {
                    open.push(n);
                }
            }
        }
        states
    }

    /// The path that has nothing to drop after the point `i`.
    fn emptied_at(&self, i: u32) -> Option<Path> {
        let place = match &self.flow.nodes[i as usize].event {
            Event::End(place) => place,
            Event::Use(place, _) if self.flow.empty.contains(&Point(i)) => place,
            _ => return None,
        };
        let found = self.find(place).filter(|(_, rest)| rest.is_empty());
        found.map(|(path, _)| path)
    }

    /// Adds the types of the values that may still be in `path` to `out`.
    fn held(&mut self, path: Path, state: &State, out: &mut Vec<Ty>) {
        let PathInfo { place, parts } = &self.paths[path.0 as usize];
        let (ty, parts) = (place.ty(), parts.clone());
        let of_variant = match place.steps.last() {
            Some((Step::Variant(v), _)) => Some(*v),
            _ => None,
        };
        if parts.is_empty() || has_destructor(self.cx, ty) {
            out.extend(state.held.has(path).then_some(ty));
            return;
        }
        for (_, part) in &parts {
            self.held(*part, state, out);
        }
        if state.held.has(path) {
            // Those that never move alone.
            let has_path = |i: usize| parts.iter().any(|p| p.0 == Step::Field(i as u32));
            let fields = self.fields_of(ty, of_variant).into_iter().enumerate();
            out.extend(fields.filter(|(i, _)| !has_path(*i)).map(|(_, ty)| ty));
        }
    }

    /// The types of the fields of a tuple, a struct, or this variant of an enum. The memory of a
    /// box counts as well, and so do the elements of an array.
    fn fields_of(&mut self, ty: Ty, variant: Option<u32>) -> Vec<Ty> {
        match self.cx.kind(ty) {
            TyKind::Tuple(types) => types.to_vec(),
            TyKind::Adt(id, _) if Some(id) == self.cx.lang.boxed.map(AdtId::Generic) => {
                alloc::vec![ty]
            }
            TyKind::Adt(id, args) => {
                let Ok(info) = self.cx.sema.adt_info(id) else {
                    return Vec::new();
                };
                let variant = match (info.kind, variant) {
                    (AdtKind::Struct, _) => 0,
                    (AdtKind::Enum, Some(v)) => v as usize,
                    // Its variants have paths of their own.
                    _ => return Vec::new(),
                };
                let fields = info.variants[variant].fields.iter();
                let fields = fields.map(|f| self.cx.sema.tys.subst(f.ty, &args));
                fields.collect()
            }
            TyKind::Array(elem, _) => alloc::vec![elem],
            _ => Vec::new(),
        }
    }

    /// What a use changes.
    fn apply(&self, place: &Place, access: Access, state: &mut State) {
        let Some((path, steps)) = self.find(place) else {
            return;
        };
        let is_move = access == Access::Move;
        let is_set = matches!(access, Access::Assign | Access::Init);
        let is_whole = match steps {
            [] => is_move || is_set,
            // The fields of a union share their memory. What moves out of one takes all of them,
            // and the value of one gives all of them a value.
            [(Step::Overlap(_), _), rest @ ..] => is_move || is_set && rest.is_empty(),
            _ => false,
        };
        if !is_whole {
            return;
        }
        self.with_parts(path, &mut |p| {
            state.moved.put(p, is_move);
            state.held.put(p, !is_move);
            if !is_move {
                state.unset.put(p, false);
                state.set.put(p, true);
            }
        });
    }

    fn error(&mut self, span: Span, message: String) {
        self.add(RustError::new(Phase::Sema, span, message));
    }

    /// Adds the error unless there is one at the same place. The result is whether it did.
    fn add(&mut self, error: RustError) -> bool {
        let is_new = self.errors.iter().all(|e| e.span != error.span);
        if is_new {
            self.errors.push(error);
        }
        is_new
    }

    /// Adds to the errors about values that have moved where that was.
    fn explain_moves(&mut self, uses: &Uses<'_>, states: &[Option<State>]) {
        let moved = core::mem::take(&mut self.moved);
        if moved.is_empty() {
            return;
        }
        let mut before = alloc::vec![Vec::new(); self.flow.nodes.len()];
        for (from, to) in &self.flow.edges {
            before[to.0 as usize].push(from.0);
        }
        for (number, at, path) in moved {
            let moves = self.moves_before(path, at, &before, uses, states);
            let nodes = moves
                .iter()
                .map(|&i| (&self.flow.nodes[i as usize], i == at));
            let Some((node, is_same)) = nodes.min_by_key(|(node, _)| node.span) else {
                continue;
            };
            let into = match node.event {
                Event::Capture(id) => format!(" into the {}", self.cx.sema.kind_of_unnamed(id)),
                _ => String::new(),
            };
            let when = match is_same {
                true => ", in the previous iteration of the loop",
                false => "",
            };
            let ty = self.paths[path.0 as usize].place.ty();
            let ty = self.cx.sema.show_ty(ty);
            let name = self.name_of(path);
            let message = format!(
                "`{name}` moved{into} here{when}, as its type `{ty}` does not implement `Copy`"
            );
            let span = node.span;
            let error = self.errors[number].clone().with_note(span, message);
            self.errors[number] = error;
        }
    }

    /// The points from which the value of `path` can have been missing up to the point `at`,
    /// because it moved there.
    fn moves_before(
        &self,
        path: Path,
        at: u32,
        before: &[Vec<u32>],
        uses: &Uses<'_>,
        states: &[Option<State>],
    ) -> Vec<u32> {
        let mut seen = alloc::vec![false; before.len()];
        let mut open = alloc::vec![at];
        let mut found = Vec::new();
        while let Some(p) = open.pop() {
            for &i in &before[p as usize] {
                if core::mem::replace(&mut seen[i as usize], true) {
                    continue;
                }
                let Some(state) = &states[i as usize] else {
                    continue;
                };
                // Whether the value is missing after the point if it was missing before it or not.
                let is_moved_after = |was: bool| {
                    let mut state = state.clone();
                    state.moved.put(path, was);
                    for (place, access) in uses.at(i as usize) {
                        self.apply(place, *access, &mut state);
                    }
                    state.moved.has(path)
                };
                let is_new = matches!(self.flow.nodes[i as usize].event, Event::Declare(id)
                    if self.variables.get(&Root::Local(id)) == Some(&path));
                if is_moved_after(false) {
                    found.push(i);
                } else if !is_new && is_moved_after(true) {
                    open.push(i);
                }
            }
        }
        found
    }

    fn check(&mut self, place: &Place, access: Access, at: u32, state: &State) {
        let span = self.flow.nodes[at as usize].span;
        // What an inner closure does is checked in its body, except for what that means for the
        // closures around it.
        let is_capture = matches!(self.flow.nodes[at as usize].event, Event::Capture(_));
        match access {
            Access::Init => {}
            Access::Assign => {
                if place.steps.is_empty() && matches!(place.root, Root::Local(_)) {
                    self.check_assigned(place, span, at, state);
                } else {
                    self.check_base(place, at, state);
                    self.check_mutable(place, true, span, at);
                }
            }
            _ => {
                if self.check_value(place, access, span, at, state) {
                    return;
                }
                match access {
                    Access::BorrowMut if is_capture => {
                        self.check_captured_mut(place, false, span, at);
                    }
                    Access::BorrowMut => self.check_mutable(place, false, span, at),
                    Access::Move if is_capture => self.check_captured_move(place, span, at),
                    Access::Move => self.check_move(place, span, at),
                    _ => {}
                }
            }
        }
    }

    /// Checks that `place` and its parts have values. The result is whether there is an error.
    fn check_value(
        &mut self,
        place: &Place,
        access: Access,
        span: Span,
        at: u32,
        state: &State,
    ) -> bool {
        let Some((path, steps)) = self.find(place) else {
            return false;
        };
        let mut found = None;
        self.with_sharing(path, steps, &mut |p| {
            if !state.has_value(p) {
                found.get_or_insert(p);
            }
        });
        let Some(found) = found else {
            return false;
        };
        let name = self.name_of(path);
        let has_moved = state.moved.has(found);
        let message = if has_moved {
            let action = match access {
                Access::Borrow | Access::BorrowMut => "borrow",
                _ => "use",
            };
            let is_box = |p: Path| {
                let place = &self.paths[p.0 as usize].place;
                matches!(place.steps[..], [(Step::Deref, _)])
            };
            let partially = match found != path && !is_box(found) {
                true => "partially ",
                false => "",
            };
            format!("{action} of {partially}moved value: `{name}`")
        } else if state.set.has(found) {
            format!("used binding `{name}` is possibly-uninitialized")
        } else {
            format!("used binding `{name}` isn't initialized")
        };
        if self.add(RustError::new(Phase::Sema, span, message)) && has_moved {
            self.moved.push((self.errors.len() - 1, at, found));
        }
        true
    }

    /// A variable without `mut` gets one value.
    fn check_assigned(&mut self, place: &Place, span: Span, at: u32, state: &State) {
        let Root::Local(id) = place.root else {
            return;
        };
        let local = &self.out.locals[id.0 as usize];
        if local.is_mut {
            return self.check_mutable(place, true, span, at);
        }
        let name = names::written(&local.name);
        if self.owner_of(id, at) {
            let is_set = self.find(place).is_some_and(|(p, _)| state.set.has(p));
            if is_set {
                let message = format!("cannot assign twice to immutable variable `{name}`");
                self.not_mutable(id, span, message);
            }
            return;
        }
        let message = format!("cannot assign to `{name}`, as it is not declared as mutable");
        self.not_mutable(id, span, message);
    }

    /// Reports `message` about the variable, whose declaration lacks `mut`.
    fn not_mutable(&mut self, id: LocalId, span: Span, message: String) {
        let local = &self.out.locals[id.0 as usize];
        let name = names::written(&local.name);
        let error = RustError::new(Phase::Sema, span, message);
        let help = format!("consider changing this to be mutable: `mut {name}`");
        self.add(error.with_note(local.span, help));
    }

    /// Checks that `place`, through which something looks for a part, has a value. Other parts of
    /// it can have moved.
    fn check_pointer(&mut self, place: &Place, at: u32, state: &State) {
        let found = self.find(place);
        if !found.is_some_and(|(path, steps)| steps.is_empty() && state.has_value(path)) {
            let span = self.flow.nodes[at as usize].span;
            self.check_value(place, Access::Read, span, at, state);
        }
    }

    /// Checks that what the assigned place is a part of has a value.
    fn check_base(&mut self, place: &Place, at: u32, state: &State) {
        let span = self.flow.nodes[at as usize].span;
        for i in (0..place.steps.len()).rev() {
            let mut base = place.clone();
            base.steps.truncate(i);
            let needs_value = match place.steps[i].0 {
                Step::Deref | Step::Index | Step::FromEnd(..) | Step::Rest { .. } => true,
                Step::Field(_) => has_destructor(self.cx, base.ty()),
                Step::Overlap(_) | Step::Variant(_) | Step::Element(..) | Step::Elements(..) => {
                    false
                }
            };
            if needs_value {
                return self.check_pointer(&base, at, state);
            }
            let Some((path, _)) = self.find(&base) else {
                continue;
            };
            let name = self.name_of(path);
            let is_whole =
                i + 1 == place.steps.len() && matches!(place.steps[i].0, Step::Overlap(_));
            if state.moved.has(path) && !is_whole {
                return self.error(span, format!("assign to part of moved value: `{name}`"));
            }
            if state.unset.has(path) {
                let what = match state.set.has(path) {
                    true => "is possibly-uninitialized",
                    false => "isn't fully initialized",
                };
                let message = format!("partially assigned binding `{name}` {what}");
                return self.error(span, message);
            }
        }
    }

    /// The closure whose body has the point `at`, the innermost one.
    fn region(&self, at: u32) -> Option<u32> {
        let mut regions = self.flow.regions.iter();
        regions.find(|r| r.points.contains(&at)).map(|r| r.id)
    }

    /// Whether the variable belongs to the innermost body with the point `at`, and not to one
    /// around it.
    fn owner_of(&self, id: LocalId, at: u32) -> bool {
        let region = self.region(at);
        region.is_none_or(|r| self.out.closures[&r].locals.contains(&id.0))
    }

    /// Checks that the closure around the point `at` can change `place` if it captures it.
    fn check_captured_mut(&mut self, place: &Place, is_write: bool, span: Span, at: u32) {
        let Root::Local(id) = place.root else {
            return;
        };
        if self.owner_of(id, at) || self.demanded_at(at) != Some(FnKind::Fn) {
            return;
        }
        let name = self.describe(place).unwrap_or_default();
        let why = match place.steps.is_empty() {
            false => ", as `Fn` closures cannot mutate their captured variables",
            true => ", as it is a captured variable in a `Fn` closure",
        };
        self.error(span, cannot_change(&format!("`{name}`"), why, is_write));
    }

    /// Checks that `place` can be written, or borrowed mutably.
    fn check_mutable(&mut self, place: &Place, is_write: bool, span: Span, at: u32) {
        let action = |what: &str, why: &str| cannot_change(what, why, is_write);
        let name = self.describe(place);
        for i in (0..place.steps.len()).rev() {
            if place.steps[i].0 != Step::Deref {
                continue;
            }
            let pointer = match self.cx.kind(place.before(i)) {
                TyKind::Ref(true, _) => {
                    // The reference itself must not be behind a shared one.
                    continue;
                }
                TyKind::Ptr(true, _) => return,
                TyKind::Ref(false, _) => match (i, place.root) {
                    (0, Root::Returned(by, _)) => by.describe(self.cx, true),
                    _ => String::from("a `&` reference"),
                },
                TyKind::Ptr(false, _) => String::from("a `*const` pointer"),
                _ => continue,
            };
            let message = match (&name, is_write) {
                (Some(n), true) => {
                    action(&format!("`{n}`"), &format!(", which is behind {pointer}"))
                }
                (Some(n), false) => {
                    action(&format!("`{n}`"), &format!(", as it is behind {pointer}"))
                }
                (None, _) => action(&format!("data in {pointer}"), ""),
            };
            let error = RustError::new(Phase::Sema, span, message);
            let error = match place.root {
                Root::Local(id)
                    if i == 0 && !matches!(self.cx.kind(place.before(0)), TyKind::Ptr(..)) =>
                {
                    let local = &self.out.locals[id.0 as usize];
                    let of = names::written(&local.name);
                    let help = format!("consider making `{of}` a mutable reference: `&mut`");
                    error.with_note(local.span, help)
                }
                _ => error,
            };
            self.add(error);
            return;
        }
        let name = name.unwrap_or_default();
        let is_part = !place.steps.is_empty();
        match place.root {
            Root::Local(id) => {
                let through_ref = |i: usize| {
                    place.steps[i].0 == Step::Deref
                        && matches!(self.cx.kind(place.before(i)), TyKind::Ref(true, _))
                };
                let is_reached = (0..place.steps.len()).any(through_ref);
                let local = &self.out.locals[id.0 as usize];
                if !local.is_mut && !is_reached {
                    let of = names::written(&local.name);
                    let why = match is_part {
                        true => format!(", as `{of}` is not declared as mutable"),
                        false => String::from(", as it is not declared as mutable"),
                    };
                    let message = action(&format!("`{name}`"), &why);
                    return self.not_mutable(id, span, message);
                }
                self.check_captured_mut(place, is_write, span, at);
            }
            Root::Static(id) if !self.cx.sema.globals[id.0 as usize].is_mut => {
                let message = match is_part {
                    false => action(&format!("immutable static item `{name}`"), ""),
                    true => {
                        let of = Place::new(place.root, place.of);
                        let of = self.describe(&of).unwrap_or_default();
                        let why = format!(", as `{of}` is an immutable static item");
                        action(&format!("`{name}`"), &why)
                    }
                };
                self.error(span, message);
            }
            _ => {}
        }
    }

    /// The function trait that the context demands of the closure around the point `at`.
    fn demanded_at(&self, at: u32) -> Option<FnKind> {
        self.out.closures.get(&self.region(at)?)?.demanded
    }

    /// Checks that the closure around the point `at` can give away `place` if it captures it.
    fn check_captured_move(&mut self, place: &Place, span: Span, at: u32) {
        let Root::Local(id) = place.root else {
            return;
        };
        if !self.owner_of(id, at)
            && let Some(kind @ (FnKind::Fn | FnKind::FnMut)) = self.demanded_at(at)
        {
            let (name, kind) = (self.describe(place).unwrap_or_default(), kind.trait_name());
            let message =
                format!("cannot move out of `{name}`, a captured variable in an `{kind}` closure");
            self.error(span, message);
        }
    }

    /// Checks that the body owns the value in `place`, which moves.
    fn check_move(&mut self, place: &Place, span: Span, at: u32) {
        for i in 0..place.steps.len() {
            let before = place.before(i);
            let message = match (place.steps[i].0, self.cx.kind(before)) {
                (Step::Deref, TyKind::Ref(..) | TyKind::Ptr(..)) => {
                    // What fields of the target are there does not matter for an array in it.
                    let target = place.steps[i].1.ty;
                    if let TyKind::Slice(_) | TyKind::Array(..) = self.cx.kind(target)
                        && place.steps.len() > i + 1
                        && matches!(
                            place.steps[i + 1].0,
                            Step::Index | Step::Element(..) | Step::Elements(..)
                        )
                    {
                        self.interior_of(target)
                    } else {
                        self.behind(place, i)
                    }
                }
                (Step::Index, TyKind::Slice(_) | TyKind::Array(..)) => self.interior_of(before),
                (Step::Element(..), TyKind::Slice(_)) => self.interior_of(before),
                (Step::Field(_) | Step::Overlap(_), TyKind::Adt(..))
                    if has_destructor(self.cx, before) =>
                {
                    let ty = self.cx.sema.show_ty(before);
                    format!("cannot move out of type `{ty}`, which implements the `Drop` trait")
                }
                _ => continue,
            };
            return self.error(span, message);
        }
        match place.root {
            Root::Static(_) => {
                let of = self.describe(&Place::new(place.root, place.of));
                let of = of.unwrap_or_default();
                self.error(span, format!("cannot move out of static item `{of}`"));
            }
            _ => self.check_captured_move(place, span, at),
        }
    }

    fn interior_of(&mut self, ty: Ty) -> String {
        let what = match self.cx.kind(ty) {
            TyKind::Slice(_) => "slice",
            _ => "array",
        };
        let ty = self.cx.sema.show_ty(ty);
        format!("cannot move out of type `{ty}`, a non-copy {what}")
    }

    /// The error for a value that moves although the step `i` leads behind a pointer.
    fn behind(&mut self, place: &Place, i: usize) -> String {
        if let (0, Root::Returned(by, _)) = (i, place.root) {
            return format!("cannot move out of {}", by.describe(self.cx, false));
        }
        let pointer = match self.cx.kind(place.before(i)) {
            TyKind::Ref(false, _) => "shared reference",
            TyKind::Ref(true, _) => "mutable reference",
            _ => "raw pointer",
        };
        // A pattern takes the field of a variant.
        let variant = place
            .steps
            .iter()
            .position(|s| matches!(s.0, Step::Variant(_)));
        let shown = match variant {
            Some(v) => {
                let mut of = place.clone();
                of.steps.truncate(v);
                while matches!(of.steps.last(), Some((Step::Deref, _))) {
                    of.steps.pop();
                }
                of
            }
            None => place.clone(),
        };
        let Some(name) = self.describe(&shown) else {
            return format!("cannot move out of a {pointer}");
        };
        let as_variant = match variant.map(|v| (place.steps[v].0, place.before(v))) {
            Some((Step::Variant(index), ty)) => {
                let name = self.variant_name(ty, index).unwrap_or_default();
                format!(" as enum variant `{name}`")
            }
            _ => String::new(),
        };
        format!("cannot move out of `{name}`{as_variant} which is behind a {pointer}")
    }

    fn variant_name(&mut self, ty: Ty, index: u32) -> Option<String> {
        let TyKind::Adt(id, _) = self.cx.kind(ty) else {
            return None;
        };
        let info = self.cx.sema.adt_info(id).ok()?;
        let name = info.variants.get(index as usize)?.name;
        Some(self.cx.sema.tys.name(name).into())
    }

    fn name_of(&mut self, path: Path) -> String {
        let place = self.paths[path.0 as usize].place.clone();
        self.describe(&place).unwrap_or_default()
    }

    fn describe(&mut self, place: &Place) -> Option<String> {
        place.describe(self.cx, self.out)
    }
}

fn cannot_change(what: &str, why: &str, is_write: bool) -> String {
    match is_write {
        true => format!("cannot assign to {what}{why}"),
        false => format!("cannot borrow {what} as mutable{why}"),
    }
}
