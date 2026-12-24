//! The files of a crate: where `mod name;` and `include!` look for them.

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::ParseEnv;
use crate::rust::diag::{Phase, RustError};
use crate::rust::lexer;
use crate::rust::span::{Source, Span};
use crate::rust::token::{Kw, Token, TokenKind};

/// Where the files that a place in a source file names are. The place is in the file itself or
/// in an inline module or a function body of it.
#[derive(Debug, Default)]
pub(crate) struct Dirs {
    /// The directory that a `#[path]` starts from.
    own: String,
    /// The directory of the files of the modules. That of a file `name.rs` is `name`, unless the
    /// file is the root of the crate or a `#[path]` names it.
    modules: String,
    /// Whether only a `#[path]` can name a file: in a function body.
    is_body: bool,
    /// The path of the file.
    file: String,
    /// The place of the declaration of the module that the file is.
    outer: Option<Rc<Dirs>>,
}

/// A file of a module, ready to be parsed.
pub(crate) struct ModuleFile {
    pub(crate) stream: u32,
    pub(crate) tokens: Vec<Token>,
    pub(crate) dirs: Rc<Dirs>,
}

impl Dirs {
    /// The places of a file whose modules are in its own directory.
    pub(super) fn of_file(path: &str, outer: Option<Rc<Dirs>>) -> Self {
        let own = String::from(parent(path));
        Self {
            modules: own.clone(),
            own,
            is_body: false,
            file: String::from(path),
            outer,
        }
    }

    /// The places of the inline module `name`; `path` is the value of its `#[path]`.
    pub(super) fn inline(&self, name: &str, path: Option<&str>) -> Self {
        let own = match path {
            Some(path) => join(&self.own, path),
            None => join(&self.modules, name),
        };
        Self {
            modules: own.clone(),
            own,
            is_body: self.is_body && path.is_none(),
            file: self.file.clone(),
            outer: self.outer.clone(),
        }
    }

    pub(super) fn body(&self) -> Self {
        Self {
            own: self.own.clone(),
            modules: self.modules.clone(),
            is_body: true,
            file: self.file.clone(),
            outer: self.outer.clone(),
        }
    }

    /// The files from `path` out to the root, if `path` is one of the files that it is in.
    fn cycle(&self, path: &str) -> Option<String> {
        let mut chain = alloc::vec![path];
        let mut dirs = Some(self);
        while let Some(d) = dirs {
            chain.push(&d.file);
            if d.file == path {
                chain.reverse();
                return Some(chain.join(" -> "));
            }
            dirs = d.outer.as_deref();
        }
        None
    }
}

impl ParseEnv<'_> {
    /// Reads the file of `mod name;`; `path` is the value of its `#[path]`.
    pub(super) fn read_module(
        &self,
        dirs: &Rc<Dirs>,
        name: &str,
        path: Option<&str>,
        span: Span,
    ) -> Result<ModuleFile, Vec<RustError>> {
        let fail = |message: String| Err(RustError::new(Phase::Parse, span, message).into());
        let (file, is_named, text) = if let Some(path) = path {
            let file = join(&dirs.own, path);
            match self.read(&file, span)? {
                Some(text) => (file, false, text),
                None => return fail(format!("cannot read `{file}`: there is no such file")),
            }
        } else if dirs.is_body {
            return fail(String::from(
                "a module in a function body needs a `#[path]` to be in a file of its own",
            ));
        } else {
            let base = join(&dirs.modules, name);
            let (file, inner) = (format!("{base}.rs"), format!("{base}/mod.rs"));
            match (self.read(&file, span)?, self.read(&inner, span)?) {
                (Some(text), None) => (file, true, text),
                (None, Some(text)) => (inner, false, text),
                (None, None) => {
                    let looked = format!("neither `{file}` nor `{inner}` exists");
                    return fail(format!("file not found for module `{name}`: {looked}"));
                }
                (Some(_), Some(_)) => {
                    let found = format!("both `{file}` and `{inner}` exist");
                    return fail(format!("ambiguous file for module `{name}`: {found}"));
                }
            }
        };
        if let Some(chain) = dirs.cycle(&file) {
            return fail(format!("circular modules: {chain}"));
        }
        let mut own = Dirs::of_file(&file, Some(Rc::clone(dirs)));
        if is_named {
            own.modules = join(&own.own, name);
        }
        self.module_file(file, text, own, span)
    }

    /// Reads the file that `include!` at `span` names. A module of it is next to it.
    pub(super) fn read_included(
        &self,
        dirs: &Rc<Dirs>,
        path: &str,
        span: Span,
    ) -> Result<ModuleFile, Vec<RustError>> {
        let file = self.beside(path, span);
        let Some(text) = self.read(&file, span)? else {
            let message = format!("cannot read `{file}`: there is no such file");
            return Err(RustError::new(Phase::Macro, span, message).into());
        };
        let own = Dirs::of_file(&file, Some(Rc::clone(dirs)));
        self.module_file(file, text, own, span)
    }

    /// The tokens of a file of the crate.
    pub(super) fn lex(&self, source: &Source) -> Result<Vec<Token>, Vec<RustError>> {
        let tokens = lexer::lex(source)?;
        note_path_roots(&tokens, &mut self.path_roots.borrow_mut());
        Ok(tokens)
    }

    fn module_file(
        &self,
        file: String,
        text: Vec<u8>,
        dirs: Dirs,
        span: Span,
    ) -> Result<ModuleFile, Vec<RustError>> {
        let text = String::from_utf8(text).map_err(|_| {
            let message = format!("cannot read `{file}`: it is not valid UTF-8");
            RustError::new(Phase::Lex, span, message)
        })?;
        let source = self.sources.add(file, text, self.origin)?;
        Ok(ModuleFile {
            stream: self.new_stream(),
            tokens: self.lex(&source)?,
            dirs: Rc::new(dirs),
        })
    }

    /// `path` as `include!` and its relatives at `span` see it: from the directory of the file.
    pub(super) fn beside(&self, path: &str, span: Span) -> String {
        match self.sources.find(span.start) {
            Some((_, source)) => join(parent(&source.name), path),
            None => String::from(path),
        }
    }

    /// The contents of a file, or `None` if there is no such file.
    pub(super) fn read(&self, path: &str, span: Span) -> Result<Option<Vec<u8>>, RustError> {
        let Some(host) = self.host else {
            return Ok(None);
        };
        host.read(path).map_err(|why| {
            let message = format!("cannot read `{path}`: {why}");
            RustError::new(Phase::Parse, span, message)
        })
    }
}

/// Adds the names with which the paths in `tokens` begin: before `::`, after a leading `::`,
/// and alone in `use` and `extern crate`.
fn note_path_roots(tokens: &[Token], roots: &mut BTreeSet<String>) {
    let kind = |i: usize| tokens.get(i).map(|t| &t.kind);
    let is_segment = |i: Option<usize>| match i.and_then(kind) {
        Some(TokenKind::Ident(_) | TokenKind::Gt | TokenKind::Shr) => true,
        Some(TokenKind::Kw(kw)) => {
            matches!(kw, Kw::Crate | Kw::Super | Kw::SelfLower | Kw::SelfUpper)
        }
        _ => false,
    };
    let mut in_use = false;
    for (i, token) in tokens.iter().enumerate() {
        match &token.kind {
            TokenKind::Kw(Kw::Use) => in_use = true,
            TokenKind::Semi => in_use = false,
            TokenKind::Ident(name) => {
                let before = i.checked_sub(1).and_then(kind);
                let is_root = match before {
                    Some(TokenKind::ColonColon) => !is_segment(i.checked_sub(2)),
                    Some(TokenKind::Kw(Kw::Crate | Kw::Use)) => true,
                    _ => in_use || kind(i + 1) == Some(&TokenKind::ColonColon),
                };
                if is_root && !roots.contains(name) {
                    roots.insert(name.clone());
                }
            }
            _ => {}
        }
    }
}

fn is_separator(c: char) -> bool {
    c == '/' || (cfg!(windows) && c == '\\')
}

/// The directory of a file; empty for the current one.
fn parent(path: &str) -> &str {
    match path.rfind(is_separator) {
        Some(0) => &path[..1],
        Some(end) => &path[..end],
        None => "",
    }
}

/// `path` as seen from `dir`.
fn join(dir: &str, path: &str) -> String {
    let has_drive = cfg!(windows) && path.as_bytes().get(1) == Some(&b':');
    if dir.is_empty() || path.starts_with(is_separator) || has_drive {
        return String::from(path);
    }
    let separator = if dir.ends_with(is_separator) { "" } else { "/" };
    format!("{dir}{separator}{path}")
}
