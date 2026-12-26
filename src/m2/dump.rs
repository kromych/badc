use alloc::string::String;
use core::fmt::Write;

use super::ast::{
    BinaryOp, BlockBody, CaseLabel, CompilationUnit, ConstructorElement, DeclId, DeclKind,
    Designator, ExprId, ExprKind, FieldList, FormalType, Import, ModuleBlock, ProcBody,
    ProcHeading, QualIdent, Selector, StmtId, StmtKind, TypeId, TypeKind, UnaryOp, UnitKind,
};
use super::token::IntRadix;

pub fn dump_ast(unit: &CompilationUnit) -> String {
    let mut out = String::new();
    let mut d = Dumper {
        unit,
        out: &mut out,
        indent: 0,
    };
    d.dump_unit();
    out
}

struct Dumper<'a> {
    unit: &'a CompilationUnit,
    out: &'a mut String,
    indent: usize,
}

impl<'a> Dumper<'a> {
    fn pad(&mut self) {
        for _ in 0..self.indent {
            self.out.push_str("  ");
        }
    }

    fn dump_unit(&mut self) {
        match &self.unit.kind {
            UnitKind::Definition(m) => {
                let _ = writeln!(self.out, "(definition-module {}", m.name.name);
                self.indent += 1;
                for imp in &m.imports {
                    self.dump_import(imp);
                }
                if let Some(exp) = &m.export {
                    self.pad();
                    let kind = if exp.qualified {
                        "export-qualified"
                    } else {
                        "export"
                    };
                    let _ = write!(self.out, "({kind}");
                    for n in &exp.names {
                        let _ = write!(self.out, " {}", n.name);
                    }
                    let _ = writeln!(self.out, ")");
                }
                for &id in &m.decls {
                    self.dump_decl(id);
                }
                self.indent -= 1;
                let _ = writeln!(self.out, ")");
            }
            UnitKind::Implementation(m) | UnitKind::Program(m) => {
                let tag = match &self.unit.kind {
                    UnitKind::Implementation(_) => "implementation-module",
                    _ => "program-module",
                };
                let _ = write!(self.out, "({tag} {}", m.name.name);
                if let Some(prio) = m.priority {
                    let _ = write!(self.out, " [prio ");
                    self.dump_expr(prio);
                    self.out.push(']');
                }
                let _ = writeln!(self.out);
                self.indent += 1;
                for imp in &m.imports {
                    self.dump_import(imp);
                }
                self.dump_module_block(&m.block);
                self.indent -= 1;
                let _ = writeln!(self.out, ")");
            }
        }
    }

    fn dump_import(&mut self, imp: &Import) {
        self.pad();
        match &imp.from {
            Some(m) => {
                let _ = write!(self.out, "(from-import {}", m.name);
            }
            None => {
                let _ = write!(self.out, "(import");
            }
        }
        for n in &imp.names {
            let _ = write!(self.out, " {}", n.name);
        }
        let _ = writeln!(self.out, ")");
    }

    fn dump_module_block(&mut self, block: &ModuleBlock) {
        for &id in &block.decls {
            self.dump_decl(id);
        }
        if let Some(init) = &block.init {
            self.dump_block_body("begin", init);
        }
        if let Some(fin) = &block.finally {
            self.dump_block_body("finally", fin);
        }
    }

    fn dump_block_body(&mut self, label: &str, body: &BlockBody) {
        self.pad();
        let _ = writeln!(self.out, "({label}");
        self.indent += 1;
        for &s in &body.normal {
            self.dump_stmt(s);
        }
        if let Some(exc) = &body.except {
            self.pad();
            let _ = writeln!(self.out, "(except");
            self.indent += 1;
            for &s in exc {
                self.dump_stmt(s);
            }
            self.indent -= 1;
            self.pad();
            let _ = writeln!(self.out, ")");
        }
        self.indent -= 1;
        self.pad();
        let _ = writeln!(self.out, ")");
    }

    fn dump_decl(&mut self, id: DeclId) {
        let decl = self.unit.decl(id);
        match &decl.kind {
            DeclKind::Const(c) => {
                self.pad();
                let _ = write!(self.out, "(const {} ", c.name.name);
                self.dump_expr(c.value);
                let _ = writeln!(self.out, ")");
            }
            DeclKind::Type(t) => {
                self.pad();
                match t.ty {
                    Some(ty) => {
                        let _ = write!(self.out, "(type {} ", t.name.name);
                        self.dump_type(ty);
                        let _ = writeln!(self.out, ")");
                    }
                    None => {
                        let _ = writeln!(self.out, "(opaque-type {})", t.name.name);
                    }
                }
            }
            DeclKind::Var(v) => {
                self.pad();
                let _ = write!(self.out, "(var (");
                for (i, spec) in v.vars.iter().enumerate() {
                    if i > 0 {
                        self.out.push(' ');
                    }
                    self.out.push_str(&spec.name.name);
                    if let Some(addr) = spec.address {
                        self.out.push('[');
                        self.dump_expr(addr);
                        self.out.push(']');
                    }
                }
                let _ = write!(self.out, ") ");
                self.dump_type(v.ty);
                let _ = writeln!(self.out, ")");
            }
            DeclKind::Proc(p) => {
                self.pad();
                let _ = write!(self.out, "(proc ");
                self.dump_heading(&p.heading);
                match &p.body {
                    ProcBody::Forward => {
                        let _ = writeln!(self.out, " forward)");
                    }
                    ProcBody::Interface => {
                        let _ = writeln!(self.out, ")");
                    }
                    ProcBody::Defined(b) => {
                        let _ = writeln!(self.out);
                        self.indent += 1;
                        for &d in &b.decls {
                            self.dump_decl(d);
                        }
                        if let Some(body) = &b.body {
                            self.dump_block_body("begin", body);
                        }
                        self.indent -= 1;
                        self.pad();
                        let _ = writeln!(self.out, ")");
                    }
                }
            }
            DeclKind::LocalModule(m) => {
                self.pad();
                let _ = write!(self.out, "(local-module {}", m.name.name);
                if let Some(prio) = m.priority {
                    let _ = write!(self.out, " [prio ");
                    self.dump_expr(prio);
                    self.out.push(']');
                }
                let _ = writeln!(self.out);
                self.indent += 1;
                for imp in &m.imports {
                    self.dump_import(imp);
                }
                if let Some(exp) = &m.export {
                    self.pad();
                    let kind = if exp.qualified {
                        "export-qualified"
                    } else {
                        "export"
                    };
                    let _ = write!(self.out, "({kind}");
                    for n in &exp.names {
                        let _ = write!(self.out, " {}", n.name);
                    }
                    let _ = writeln!(self.out, ")");
                }
                self.dump_module_block(&m.block);
                self.indent -= 1;
                self.pad();
                let _ = writeln!(self.out, ")");
            }
        }
    }

    fn dump_heading(&mut self, h: &ProcHeading) {
        self.out.push_str(&h.name.name);
        self.out.push_str(" (");
        for (i, sec) in h.params.iter().enumerate() {
            if i > 0 {
                self.out.push_str("; ");
            }
            if sec.is_var {
                self.out.push_str("VAR ");
            }
            if sec.optional {
                self.out.push('[');
            }
            for (j, n) in sec.names.iter().enumerate() {
                if j > 0 {
                    self.out.push_str(", ");
                }
                self.out.push_str(&n.name);
            }
            self.out.push_str(": ");
            self.dump_formal_type(&sec.ty);
            if let Some(d) = sec.default {
                self.out.push_str(" = ");
                self.dump_expr(d);
            }
            if sec.optional {
                self.out.push(']');
            }
        }
        if h.is_variadic {
            if !h.params.is_empty() {
                self.out.push_str("; ");
            }
            self.out.push_str("...");
        }
        self.out.push(')');
        if let Some(ret) = &h.return_type {
            self.out.push_str(" -> ");
            self.dump_return(ret, h.optional_return);
        }
    }

    fn dump_return(&mut self, ret: &QualIdent, optional: bool) {
        if optional {
            self.out.push('[');
        }
        self.dump_qual_ident(ret);
        if optional {
            self.out.push(']');
        }
    }

    fn dump_formal_type(&mut self, ft: &FormalType) {
        for _ in 0..ft.open_array_dims {
            self.out.push_str("ARRAY OF ");
        }
        self.dump_qual_ident(&ft.base);
    }

    fn dump_qual_ident(&mut self, q: &QualIdent) {
        for (i, part) in q.parts.iter().enumerate() {
            if i > 0 {
                self.out.push('.');
            }
            self.out.push_str(&part.name);
        }
    }

    fn dump_type(&mut self, id: TypeId) {
        let ty = self.unit.ty(id);
        match &ty.kind {
            TypeKind::Named(q) => self.dump_qual_ident(q),
            TypeKind::Enum(names) => {
                self.out.push_str("(enum");
                for n in names {
                    let _ = write!(self.out, " {}", n.name);
                }
                self.out.push(')');
            }
            TypeKind::Subrange { base, low, high } => {
                self.out.push_str("(subrange");
                if let Some(q) = base {
                    self.out.push(' ');
                    self.dump_qual_ident(q);
                }
                self.out.push(' ');
                self.dump_expr(*low);
                self.out.push_str("..");
                self.dump_expr(*high);
                self.out.push(')');
            }
            TypeKind::Array { indices, elem } => {
                self.out.push_str("(array (");
                for (i, &idx) in indices.iter().enumerate() {
                    if i > 0 {
                        self.out.push(' ');
                    }
                    self.dump_type(idx);
                }
                self.out.push_str(") ");
                self.dump_type(*elem);
                self.out.push(')');
            }
            TypeKind::Record {
                fields,
                default_align,
            } => {
                self.out.push_str("(record");
                if let Some(a) = default_align {
                    self.out.push_str(" (bytealignment ");
                    self.dump_expr(*a);
                    self.out.push(')');
                }
                self.dump_field_lists(fields);
                self.out.push(')');
            }
            TypeKind::Aligned { inner, align } => {
                self.out.push_str("(aligned ");
                self.dump_type(*inner);
                self.out.push(' ');
                self.dump_expr(*align);
                self.out.push(')');
            }
            TypeKind::Set { packed, base } => {
                let tag = if *packed { "packedset" } else { "set" };
                let _ = write!(self.out, "({tag} ");
                self.dump_type(*base);
                self.out.push(')');
            }
            TypeKind::Pointer { target } => {
                self.out.push_str("(pointer ");
                self.dump_type(*target);
                self.out.push(')');
            }
            TypeKind::Procedure {
                params,
                return_type,
                optional_return,
            } => {
                self.out.push_str("(proc-type (");
                for (i, p) in params.iter().enumerate() {
                    if i > 0 {
                        self.out.push_str(", ");
                    }
                    if p.is_var {
                        self.out.push_str("VAR ");
                    }
                    self.dump_formal_type(&p.ty);
                }
                self.out.push(')');
                if let Some(ret) = return_type {
                    self.out.push_str(" -> ");
                    self.dump_return(ret, *optional_return);
                }
                self.out.push(')');
            }
        }
    }

    fn dump_field_lists(&mut self, fields: &[FieldList]) {
        for fl in fields {
            self.out.push(' ');
            match fl {
                FieldList::Fixed {
                    names, ty, unused, ..
                } => {
                    self.out.push('(');
                    for (i, n) in names.iter().enumerate() {
                        if i > 0 {
                            self.out.push(',');
                        }
                        self.out.push_str(&n.name);
                    }
                    self.out.push_str(": ");
                    self.dump_type(*ty);
                    if *unused {
                        self.out.push_str(" (unused)");
                    }
                    self.out.push(')');
                }
                FieldList::Variant {
                    tag,
                    tag_type,
                    variants,
                    else_fields,
                    ..
                } => {
                    self.out.push_str("(case ");
                    if let Some(t) = tag {
                        self.out.push_str(&t.name);
                        self.out.push(':');
                    }
                    self.dump_qual_ident(tag_type);
                    for v in variants {
                        self.out.push_str(" (arm (");
                        self.dump_case_labels(&v.labels);
                        self.out.push(')');
                        self.dump_field_lists(&v.fields);
                        self.out.push(')');
                    }
                    if let Some(ef) = else_fields {
                        self.out.push_str(" (else");
                        self.dump_field_lists(ef);
                        self.out.push(')');
                    }
                    self.out.push(')');
                }
            }
        }
    }

    fn dump_stmt(&mut self, id: StmtId) {
        let stmt = self.unit.stmt(id);
        self.pad();
        match &stmt.kind {
            StmtKind::Assign { target, value } => {
                self.out.push_str("(assign ");
                self.dump_designator(target);
                self.out.push(' ');
                self.dump_expr(*value);
                let _ = writeln!(self.out, ")");
            }
            StmtKind::Call {
                callee,
                args,
                discard_result,
                ..
            } => {
                self.out.push_str(if *discard_result {
                    "(func-call "
                } else {
                    "(call "
                });
                self.dump_designator(callee);
                for &a in args {
                    self.out.push(' ');
                    self.dump_expr(a);
                }
                let _ = writeln!(self.out, ")");
            }
            StmtKind::If {
                cond,
                then_body,
                elsifs,
                else_body,
            } => {
                self.out.push_str("(if ");
                self.dump_expr(*cond);
                let _ = writeln!(self.out);
                self.indent += 1;
                self.dump_stmt_block("then", then_body);
                for ef in elsifs {
                    self.pad();
                    self.out.push_str("(elsif ");
                    self.dump_expr(ef.cond);
                    let _ = writeln!(self.out);
                    self.indent += 1;
                    for &s in &ef.body {
                        self.dump_stmt(s);
                    }
                    self.indent -= 1;
                    self.pad();
                    let _ = writeln!(self.out, ")");
                }
                if let Some(eb) = else_body {
                    self.dump_stmt_block("else", eb);
                }
                self.indent -= 1;
                self.pad();
                let _ = writeln!(self.out, ")");
            }
            StmtKind::Case {
                expr,
                branches,
                else_body,
            } => {
                self.out.push_str("(case ");
                self.dump_expr(*expr);
                let _ = writeln!(self.out);
                self.indent += 1;
                for br in branches {
                    self.pad();
                    self.out.push_str("(arm (");
                    self.dump_case_labels(&br.labels);
                    let _ = writeln!(self.out, ")");
                    self.indent += 1;
                    for &s in &br.body {
                        self.dump_stmt(s);
                    }
                    self.indent -= 1;
                    self.pad();
                    let _ = writeln!(self.out, ")");
                }
                if let Some(eb) = else_body {
                    self.dump_stmt_block("else", eb);
                }
                self.indent -= 1;
                self.pad();
                let _ = writeln!(self.out, ")");
            }
            StmtKind::While { cond, body } => {
                self.out.push_str("(while ");
                self.dump_expr(*cond);
                let _ = writeln!(self.out);
                self.indent += 1;
                for &s in body {
                    self.dump_stmt(s);
                }
                self.indent -= 1;
                self.pad();
                let _ = writeln!(self.out, ")");
            }
            StmtKind::Repeat { body, until } => {
                let _ = writeln!(self.out, "(repeat");
                self.indent += 1;
                for &s in body {
                    self.dump_stmt(s);
                }
                self.pad();
                self.out.push_str("(until ");
                self.dump_expr(*until);
                let _ = writeln!(self.out, ")");
                self.indent -= 1;
                self.pad();
                let _ = writeln!(self.out, ")");
            }
            StmtKind::Loop { body } => {
                let _ = writeln!(self.out, "(loop");
                self.indent += 1;
                for &s in body {
                    self.dump_stmt(s);
                }
                self.indent -= 1;
                self.pad();
                let _ = writeln!(self.out, ")");
            }
            StmtKind::For {
                var,
                start,
                end,
                step,
                body,
            } => {
                let _ = write!(self.out, "(for {} ", var.name);
                self.dump_expr(*start);
                self.out.push(' ');
                self.dump_expr(*end);
                if let Some(st) = step {
                    self.out.push_str(" by ");
                    self.dump_expr(*st);
                }
                let _ = writeln!(self.out);
                self.indent += 1;
                for &s in body {
                    self.dump_stmt(s);
                }
                self.indent -= 1;
                self.pad();
                let _ = writeln!(self.out, ")");
            }
            StmtKind::With { target, body } => {
                self.out.push_str("(with ");
                self.dump_designator(target);
                let _ = writeln!(self.out);
                self.indent += 1;
                for &s in body {
                    self.dump_stmt(s);
                }
                self.indent -= 1;
                self.pad();
                let _ = writeln!(self.out, ")");
            }
            StmtKind::Exit => {
                let _ = writeln!(self.out, "(exit)");
            }
            StmtKind::Return(val) => {
                self.out.push_str("(return");
                if let Some(e) = val {
                    self.out.push(' ');
                    self.dump_expr(*e);
                }
                let _ = writeln!(self.out, ")");
            }
            StmtKind::Retry => {
                let _ = writeln!(self.out, "(retry)");
            }
            StmtKind::Asm(asm) => {
                let volatile = if asm.volatile { " volatile" } else { "" };
                let _ = write!(self.out, "(asm{volatile} {:?}", asm.template.value);
                if !asm.basic {
                    for (label, list) in [("outputs", &asm.outputs), ("inputs", &asm.inputs)] {
                        let _ = write!(self.out, " ({label}");
                        for el in list {
                            self.out.push_str(" (");
                            if let Some(n) = &el.name {
                                let _ = write!(self.out, "[{}] ", n.name);
                            }
                            let _ = write!(self.out, "{:?} ", el.constraint.value);
                            self.dump_expr(el.expr);
                            self.out.push(')');
                        }
                        self.out.push(')');
                    }
                    self.out.push_str(" (clobbers");
                    for c in &asm.clobbers {
                        let _ = write!(self.out, " {:?}", c.value);
                    }
                    self.out.push(')');
                }
                let _ = writeln!(self.out, ")");
            }
        }
    }

    fn dump_stmt_block(&mut self, label: &str, stmts: &[StmtId]) {
        self.pad();
        let _ = writeln!(self.out, "({label}");
        self.indent += 1;
        for &s in stmts {
            self.dump_stmt(s);
        }
        self.indent -= 1;
        self.pad();
        let _ = writeln!(self.out, ")");
    }

    fn dump_case_labels(&mut self, labels: &[CaseLabel]) {
        for (i, lbl) in labels.iter().enumerate() {
            if i > 0 {
                self.out.push_str(", ");
            }
            match lbl {
                CaseLabel::Single(e) => self.dump_expr(*e),
                CaseLabel::Range { low, high, .. } => {
                    self.dump_expr(*low);
                    self.out.push_str("..");
                    self.dump_expr(*high);
                }
            }
        }
    }

    fn dump_designator(&mut self, d: &Designator) {
        self.out.push_str(&d.base.name);
        for sel in &d.selectors {
            match sel {
                Selector::Field(f) => {
                    self.out.push('.');
                    self.out.push_str(&f.name);
                }
                Selector::Index { indices, .. } => {
                    self.out.push('[');
                    for (i, &idx) in indices.iter().enumerate() {
                        if i > 0 {
                            self.out.push_str(", ");
                        }
                        self.dump_expr(idx);
                    }
                    self.out.push(']');
                }
                Selector::Deref { .. } => self.out.push('^'),
            }
        }
    }

    fn dump_expr(&mut self, id: ExprId) {
        let expr = self.unit.expr(id);
        match &expr.kind {
            ExprKind::Int { value, radix } => match radix {
                IntRadix::Decimal => {
                    let _ = write!(self.out, "{value}");
                }
                IntRadix::Binary => {
                    let _ = write!(self.out, "{value:b}A");
                }
                IntRadix::Octal => {
                    let _ = write!(self.out, "{value:o}B");
                }
                IntRadix::Hex => {
                    let _ = write!(self.out, "{value:X}H");
                }
            },
            ExprKind::Real(v) => {
                self.out.push_str(v);
            }
            ExprKind::RealProperty { ty, property } => {
                self.out.push_str("(real-property ");
                self.dump_qual_ident(ty);
                let _ = write!(self.out, " {})", property.name);
            }
            ExprKind::Char(c) => {
                let _ = write!(self.out, "{c:o}C");
            }
            ExprKind::String { value, .. } => {
                let _ = write!(self.out, "\"{}\"", value.escape_ascii());
            }
            ExprKind::Designator(d) => self.dump_designator(d),
            ExprKind::Call { callee, args } => {
                self.out.push_str("(call ");
                self.dump_designator(callee);
                for &a in args {
                    self.out.push(' ');
                    self.dump_expr(a);
                }
                self.out.push(')');
            }
            ExprKind::Constructor { ty, elements } => {
                self.out.push_str("(ctor");
                if let Some(q) = ty {
                    self.out.push(' ');
                    self.dump_qual_ident(q);
                }
                self.dump_ctor_elements(elements);
            }
            ExprKind::OpenArrayCtor { elem_ty, elements } => {
                self.out.push_str("(ctor ARRAY OF ");
                self.dump_qual_ident(elem_ty);
                self.dump_ctor_elements(elements);
            }
            ExprKind::Unary { op, operand } => {
                let sym = match op {
                    UnaryOp::Plus => "+",
                    UnaryOp::Minus => "-",
                    UnaryOp::Not => "NOT",
                    UnaryOp::BitNot => "BNOT",
                };
                let _ = write!(self.out, "({sym} ");
                self.dump_expr(*operand);
                self.out.push(')');
            }
            ExprKind::Binary { op, lhs, rhs } => {
                let sym = match op {
                    BinaryOp::Add => "+",
                    BinaryOp::Sub => "-",
                    BinaryOp::Mul => "*",
                    BinaryOp::RealDiv => "/",
                    BinaryOp::IntDiv => "DIV",
                    BinaryOp::Mod => "MOD",
                    BinaryOp::Rem => "REM",
                    BinaryOp::And => "AND",
                    BinaryOp::Or => "OR",
                    BinaryOp::BitAnd => "BAND",
                    BinaryOp::BitOr => "BOR",
                    BinaryOp::BitXor => "BXOR",
                    BinaryOp::Eq => "=",
                    BinaryOp::Ne => "#",
                    BinaryOp::Lt => "<",
                    BinaryOp::Le => "<=",
                    BinaryOp::Gt => ">",
                    BinaryOp::Ge => ">=",
                    BinaryOp::In => "IN",
                };
                let _ = write!(self.out, "({sym} ");
                self.dump_expr(*lhs);
                self.out.push(' ');
                self.dump_expr(*rhs);
                self.out.push(')');
            }
            ExprKind::Paren(inner) => {
                self.out.push_str("(paren ");
                self.dump_expr(*inner);
                self.out.push(')');
            }
        }
    }

    fn dump_ctor_elements(&mut self, elements: &[ConstructorElement]) {
        self.out.push_str(" {");
        for (i, el) in elements.iter().enumerate() {
            if i > 0 {
                self.out.push_str(", ");
            }
            match el {
                ConstructorElement::Single(e) => self.dump_expr(*e),
                ConstructorElement::Range { low, high, .. } => {
                    self.dump_expr(*low);
                    self.out.push_str("..");
                    self.dump_expr(*high);
                }
                ConstructorElement::Repeated { value, count, .. } => {
                    self.dump_expr(*value);
                    self.out.push_str(" BY ");
                    self.dump_expr(*count);
                }
            }
        }
        self.out.push_str("})");
    }
}
