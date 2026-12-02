use alloc::string::String;
use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Loc {
    pub file: usize,
    pub line: u32,
    pub col: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    User = 1,
    Lex = 2,
    Parse = 3,
    Check = 4,
    Lower = 5,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HareError {
    pub kind: ErrorKind,
    pub loc: Loc,
    pub file_name: String,
    pub message: String,
}

impl HareError {
    pub fn new(kind: ErrorKind, loc: Loc, message: impl Into<String>) -> Self {
        Self {
            kind,
            loc,
            file_name: String::new(),
            message: message.into(),
        }
    }

    pub fn with_file(mut self, name: impl Into<String>) -> Self {
        if self.file_name.is_empty() {
            self.file_name = name.into();
        }
        self
    }

    pub fn exit_code(&self) -> i32 {
        match self.kind {
            ErrorKind::User => 1,
            ErrorKind::Lex => 2,
            ErrorKind::Parse => 3,
            ErrorKind::Check => 4,
            ErrorKind::Lower => 1,
        }
    }
}

impl fmt::Display for HareError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = if self.file_name.is_empty() {
            "<input>"
        } else {
            &self.file_name
        };
        let label = match self.kind {
            ErrorKind::User => "error",
            ErrorKind::Lex => "syntax error",
            ErrorKind::Parse => "syntax error",
            ErrorKind::Check => "error",
            ErrorKind::Lower => "codegen error",
        };
        if self.loc.line > 0 {
            write!(
                f,
                "{}:{}:{}: {}: {}",
                name, self.loc.line, self.loc.col, label, self.message
            )
        } else {
            write!(f, "{}: {}: {}", name, label, self.message)
        }
    }
}

#[cfg(feature = "std")]
impl std::error::Error for HareError {}

pub type HareResult<T> = Result<T, HareError>;
