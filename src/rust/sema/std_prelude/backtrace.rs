

pub mod backtrace {
    #[non_exhaustive]
    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub enum BacktraceStatus {
        Unsupported,
        Disabled,
        Captured,
    }

    pub struct Backtrace {
        status_: BacktraceStatus,
    }

    impl Backtrace {
        pub fn capture() -> Backtrace {
            Backtrace { status_: BacktraceStatus::Disabled }
        }
        pub fn force_capture() -> Backtrace {
            Backtrace { status_: BacktraceStatus::Captured }
        }
        pub const fn disabled() -> Backtrace {
            Backtrace { status_: BacktraceStatus::Disabled }
        }
        pub fn status(&self) -> BacktraceStatus {
            self.status_
        }
    }

    impl crate::fmt::Display for Backtrace {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.write_str("disabled backtrace")
        }
    }

    impl crate::fmt::Debug for Backtrace {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.write_str("Backtrace(<disabled>)")
        }
    }
}

