//! Compile-time concatenation of strings and sequences.

use alloc::format;
use alloc::vec::Vec;

use super::{Analyzer, ConstVal, Expr, ExprKind, TypeId, TypeKind, short_type_display};

impl Analyzer {
    pub(crate) fn eval_const_ct_concat(
        &mut self,
        lhs: &Expr,
        rhs: &Expr,
    ) -> Option<(TypeId, ConstVal)> {
        if is_reflect_call_ast(rhs) {
            let (lty, _) = self.eval_ct_concat_operand(lhs)?;
            let elem = self
                .types
                .slice_elem(lty)
                .or_else(|| self.types.array_info(lty).map(|(e, _)| e))
                .unwrap_or(lty);
            self.err(
                rhs.span,
                format!(
                    "Cannot cast 'reflection_ref' to '{}'.",
                    short_type_display(&self.types, elem)
                ),
            );
            return None;
        }
        if is_reflect_call_ast(lhs) {
            let (rty, _) = self.eval_ct_concat_operand(rhs)?;
            let elem = self
                .types
                .slice_elem(rty)
                .or_else(|| self.types.array_info(rty).map(|(e, _)| e))
                .unwrap_or(rty);
            self.err(
                lhs.span,
                format!(
                    "Cannot cast 'reflection_ref' to '{}'.",
                    short_type_display(&self.types, elem)
                ),
            );
            return None;
        }
        let (lty, lv) = self.eval_ct_concat_operand(lhs)?;
        let (rty, rv) = self.eval_ct_concat_operand(rhs)?;
        self.eval_const_ct_concat_vals(lty, lv, rty, rv)
    }

    fn eval_ct_concat_operand(&mut self, expr: &Expr) -> Option<(TypeId, ConstVal)> {
        if let ExprKind::TypedInit { ty, elems } = &expr.kind {
            let target = self.resolve_type(ty);
            let ut = self.types.unwrap_distinct(target);
            if let TypeKind::Array { elem, len } = self.types.get(ut).kind
                && elems
                    .iter()
                    .all(|el| el.designator.is_none() && !el.is_splat)
                && (elems.len() as u64) <= len
            {
                let mut items = Vec::with_capacity(len as usize);
                let mut ok = true;
                for el in elems {
                    if let Some(cv) = self
                        .eval_const_for_type(&el.value, elem)
                        .or_else(|| self.eval_const_expr(&el.value))
                    {
                        items.push(cv);
                    } else {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    while (items.len() as u64) < len {
                        items.push(ConstVal::Int(0));
                    }
                    return Some((target, ConstVal::List(items)));
                }
            }
        }
        self.eval_const_typed(expr)
    }

    pub(crate) fn unpack_ct_seq(
        &self,
        ty: TypeId,
        v: &ConstVal,
    ) -> Option<(Option<TypeId>, Vec<ConstVal>)> {
        let unw = self.types.unwrap_distinct(ty);
        if let TypeKind::Array { elem, len } | TypeKind::Vector { elem, len } =
            self.types.get(unw).kind
        {
            match v {
                ConstVal::List(items) => return Some((Some(elem), items.clone())),
                ConstVal::Bytes(b) | ConstVal::String(b) => {
                    let items: Option<Vec<ConstVal>> = (0..len as usize)
                        .map(|i| self.decode_const_elem(b, i, elem))
                        .collect();
                    return items.map(|it| (Some(elem), it));
                }
                _ => {}
            }
        }
        if let TypeKind::Slice(elem) = self.types.get(unw).kind {
            if unw == TypeId::STRING && matches!(v, ConstVal::String(_)) {
                return None;
            }
            match v {
                ConstVal::List(items) => return Some((Some(elem), items.clone())),
                ConstVal::Bytes(b) => {
                    let esz = self.types.size_of(elem).max(1) as usize;
                    let count = b.len() / esz;
                    let items: Option<Vec<ConstVal>> = (0..count)
                        .map(|i| self.decode_const_elem(b, i, elem))
                        .collect();
                    return items.map(|it| (Some(elem), it));
                }
                _ => {}
            }
        }
        if let ConstVal::List(items) = v {
            return Some((None, items.clone()));
        }
        None
    }

    fn const_val_to_byte(v: &ConstVal) -> Option<u8> {
        match v {
            ConstVal::Int(n) => Some(*n as u8),
            ConstVal::Uint(n) => Some(*n as u8),
            _ => None,
        }
    }

    pub(super) fn eval_const_ct_concat_vals(
        &mut self,
        lty: TypeId,
        lv: ConstVal,
        rty: TypeId,
        rv: ConstVal,
    ) -> Option<(TypeId, ConstVal)> {
        let lu = self.types.unwrap_distinct(lty);
        let ru = self.types.unwrap_distinct(rty);
        // 1. String concatenation (`"hello" +++ " world"`, `"foo" +++ '!'`, `(ZString)"foo" +++ '\0'`).
        let lu_is_char_ptr =
            matches!(self.types.get(lu).kind, TypeKind::Ptr(e) if e == TypeId::CHAR);
        if let ConstVal::String(mut a) = lv.clone()
            && (lu == TypeId::STRING || lu_is_char_ptr)
            && !matches!(self.types.get(ru).kind, TypeKind::Array { elem, .. } if self.types.unwrap_distinct(elem) == TypeId::STRING)
        {
            let res_str_ty = if lu_is_char_ptr { lty } else { TypeId::STRING };
            match &rv {
                ConstVal::String(b) | ConstVal::Bytes(b) => {
                    a.extend_from_slice(b);
                    return Some((res_str_ty, ConstVal::String(a)));
                }
                ConstVal::Int(c) => {
                    a.push(*c as u8);
                    return Some((res_str_ty, ConstVal::String(a)));
                }
                ConstVal::Uint(c) => {
                    a.push(*c as u8);
                    return Some((res_str_ty, ConstVal::String(a)));
                }
                ConstVal::List(items) => {
                    let bytes: Option<Vec<u8>> =
                        items.iter().map(Self::const_val_to_byte).collect();
                    if let Some(bs) = bytes {
                        a.extend_from_slice(&bs);
                        return Some((res_str_ty, ConstVal::String(a)));
                    }
                }
                _ => {}
            }
        }
        if let ConstVal::String(mut b) = rv.clone()
            && ru == TypeId::STRING
            && let Some(c) = Self::const_val_to_byte(&lv)
        {
            b.insert(0, c);
            return Some((TypeId::STRING, ConstVal::String(b)));
        }
        // 2. Raw byte-array concatenation (`x'403322' +++ "baz"`, `x'40334a' +++ 55`, `$bytes +++ $char_slice`).
        let lhs_is_byte_arr = matches!(
            (&lv, &self.types.get(lu).kind),
            (ConstVal::Bytes(_), TypeKind::Array { elem, .. }) if *elem == TypeId::CHAR
        );
        if lhs_is_byte_arr && let ConstVal::Bytes(mut a) = lv.clone() {
            match &rv {
                ConstVal::String(b) | ConstVal::Bytes(b) => {
                    a.extend_from_slice(b);
                    let arr_ty = self.types.make_array(TypeId::CHAR, a.len() as u64);
                    return Some((arr_ty, ConstVal::Bytes(a)));
                }
                ConstVal::Int(c) => {
                    a.push(*c as u8);
                    let arr_ty = self.types.make_array(TypeId::CHAR, a.len() as u64);
                    return Some((arr_ty, ConstVal::Bytes(a)));
                }
                ConstVal::Uint(c) => {
                    a.push(*c as u8);
                    let arr_ty = self.types.make_array(TypeId::CHAR, a.len() as u64);
                    return Some((arr_ty, ConstVal::Bytes(a)));
                }
                ConstVal::List(items) => {
                    let bytes: Option<Vec<u8>> =
                        items.iter().map(Self::const_val_to_byte).collect();
                    if let Some(bs) = bytes {
                        a.extend_from_slice(&bs);
                        let arr_ty = self.types.make_array(TypeId::CHAR, a.len() as u64);
                        return Some((arr_ty, ConstVal::Bytes(a)));
                    }
                }
                _ => {}
            }
        }
        // `(char[2]){1, 2} +++ "foo"` -> `char[5]`.
        if matches!(self.types.get(lu).kind, TypeKind::Array { elem, .. } if elem == TypeId::CHAR)
            && ru == TypeId::STRING
            && let ConstVal::String(ref b) = rv
            && let Some((_, l_items)) = self.unpack_ct_seq(lty, &lv)
        {
            let mut out: Vec<u8> = l_items.iter().filter_map(Self::const_val_to_byte).collect();
            if out.len() == l_items.len() {
                out.extend_from_slice(b);
                let arr_ty = self.types.make_array(TypeId::CHAR, out.len() as u64);
                return Some((arr_ty, ConstVal::Bytes(out)));
            }
        }
        // 3. Array / Slice / UntypedList sequence concatenation.
        let l_seq = self.unpack_ct_seq(lty, &lv);
        let r_seq = self.unpack_ct_seq(rty, &rv);
        // Check if one side is an element of the other side's sequence first (e.g. `(String[1]){"a"} +++ "b"` or `int[3][3] +++ int[3]`).
        let lhs_elem = l_seq.as_ref().and_then(|(e, _)| *e);
        let rhs_elem = r_seq.as_ref().and_then(|(e, _)| *e);
        let (elem_opt, mut out_items, lhs_is_slice) = match (l_seq, r_seq) {
            (Some((Some(le), mut li)), _)
                if self.types.unwrap_distinct(rty) == self.types.unwrap_distinct(le)
                    || (rhs_elem.is_none()
                        && !matches!(rv, ConstVal::List(_))
                        && self.can_implicitly_convert(rty, le)) =>
            {
                let conv = self.cast_const_val(rv, le).unwrap_or(ConstVal::Int(0));
                li.push(conv);
                (Some(le), li, self.types.is_slice(lu))
            }
            (_, Some((Some(re), mut ri)))
                if self.types.unwrap_distinct(lty) == self.types.unwrap_distinct(re)
                    || (lhs_elem.is_none()
                        && !matches!(lv, ConstVal::List(_))
                        && self.can_implicitly_convert(lty, re)) =>
            {
                let conv = self.cast_const_val(lv, re).unwrap_or(ConstVal::Int(0));
                ri.insert(0, conv);
                (Some(re), ri, self.types.is_slice(ru))
            }
            (Some((le, mut li)), Some((re, ri))) => {
                let target_elem = match (le, re) {
                    (Some(a), Some(b)) => {
                        if self.types.unwrap_distinct(a) == self.types.unwrap_distinct(b)
                            || (self.types.size_of(a) == 1
                                && self.types.size_of(b) == 1
                                && self.types.is_int(self.types.underlying_repr(a))
                                && self.types.is_int(self.types.underlying_repr(b)))
                        {
                            Some(a)
                        } else {
                            None
                        }
                    }
                    (Some(a), None)
                        if li.is_empty()
                            || ri.is_empty()
                            || ri
                                .iter()
                                .all(|it| self.cast_const_val(it.clone(), a).is_some()) =>
                    {
                        Some(a)
                    }
                    (None, Some(b))
                        if li.is_empty()
                            || ri.is_empty()
                            || li
                                .iter()
                                .all(|it| self.cast_const_val(it.clone(), b).is_some()) =>
                    {
                        Some(b)
                    }
                    (None, _) | (_, None) => None,
                };
                if let Some(te) = target_elem {
                    let mut converted_r = Vec::with_capacity(ri.len());
                    for item in ri {
                        converted_r.push(self.cast_const_val(item.clone(), te).unwrap_or(item));
                    }
                    li.extend(converted_r);
                    (
                        Some(te),
                        li,
                        self.types.is_slice(lu) || self.types.is_slice(ru),
                    )
                } else {
                    li.extend(ri);
                    (None, li, false)
                }
            }
            (Some((Some(te), mut li)), None) => {
                let item = self.cast_const_val(rv.clone(), te).unwrap_or(rv);
                li.push(item);
                (Some(te), li, self.types.is_slice(lu))
            }
            (None, Some((Some(te), mut ri))) => {
                let item = self.cast_const_val(lv.clone(), te).unwrap_or(lv);
                ri.insert(0, item);
                (Some(te), ri, self.types.is_slice(ru))
            }
            (Some((None, mut li)), None) => {
                li.push(rv);
                (None, li, false)
            }
            (None, Some((None, mut ri))) => {
                ri.insert(0, lv);
                (None, ri, false)
            }
            _ => return None,
        };
        if let Some(elem_ty) = elem_opt {
            if lhs_is_slice {
                let sl_ty = self.types.make_slice(elem_ty);
                return Some((sl_ty, ConstVal::List(out_items)));
            }
            let arr_ty = self.types.make_array(elem_ty, out_items.len() as u64);
            let esz = self.types.size_of(elem_ty) as usize;
            let mut packed = Vec::with_capacity(out_items.len().saturating_mul(esz));
            let mut all_bytes = true;
            for item in &mut out_items {
                if let Some(conv) = self.cast_const_val(item.clone(), elem_ty) {
                    *item = conv;
                }
                if let Some(enc) = self.serialize_const_bytes(item, elem_ty) {
                    packed.extend_from_slice(&enc);
                } else {
                    all_bytes = false;
                }
            }
            if all_bytes {
                return Some((arr_ty, ConstVal::Bytes(packed)));
            }
            return Some((arr_ty, ConstVal::List(out_items)));
        }
        Some((TypeId::VOID_PTR, ConstVal::List(out_items)))
    }
}

fn is_reflect_call_ast(expr: &Expr) -> bool {
    matches!(
        &expr.kind,
        ExprKind::Call { callee, args, .. }
            if args.len() == 1 && matches!(&callee.kind, ExprKind::Ident(n) if n == "$reflect")
    )
}
