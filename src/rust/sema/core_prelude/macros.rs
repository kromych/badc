// The macros of the standard library that are defined by rules. The compiler expands the others
// itself: `cfg`, `concat`, `format_args`, `stringify`, ...

macro_rules! panic {
    () => { $crate::panicking::panic("explicit panic") };
    ("{}", $arg:expr $(,)?) => {{ $crate::panicking::panic_display(&$arg); }};
    ($($arg:tt)+) => {{
        $crate::panicking::panic_fmt($crate::const_format_args!($($arg)+));
    }};
}

// The compiler takes `$name_2015` for `name` in the editions before 2021. There, a single
// argument is no format string.
macro_rules! __panic_2015 {
    () => {{ $crate::panicking::panic("explicit panic") }};
    ($payload:expr $(,)?) => {{ $crate::rt::begin_panic($payload); }};
    ("{}", $arg:expr $(,)?) => {{ $crate::panicking::panic_display(&$arg); }};
    ($($arg:tt)+) => {{
        $crate::panicking::panic_fmt($crate::const_format_args!($($arg)+));
    }};
}

// The same for the macro of `core`, whose single argument is a `&str`.
macro_rules! __core_panic_2015 {
    () => { $crate::panicking::panic("explicit panic") };
    ($message:literal $(,)?) => { $crate::panicking::panic($message) };
    ($message:expr $(,)?) => {{ $crate::panicking::panic_str_2015($message); }};
    ("{}", $arg:expr $(,)?) => {{ $crate::panicking::panic_display(&$arg); }};
    ($($arg:tt)+) => {{
        $crate::panicking::panic_fmt($crate::const_format_args!($($arg)+));
    }};
}

macro_rules! __unreachable_2015 {
    () => { $crate::unreachable!() };
    ($message:expr $(,)?) => { $crate::panicking::unreachable_display(&$message) };
    ($format:expr, $($arg:tt)*) => {
        $crate::panic!(
            $crate::concat!("internal error: entered unreachable code: ", $format),
            $($arg)*
        )
    };
}

macro_rules! __assert_2015 {
    ($cond:expr $(,)?) => { $crate::assert!($cond) };
    ($cond:expr, $($arg:tt)+) => { if !$cond { $crate::__panic_2015!($($arg)+) } };
}

macro_rules! __debug_assert_2015 {
    ($($arg:tt)*) => {
        if $crate::cfg!(debug_assertions) { $crate::__assert_2015!($($arg)*); }
    };
}

macro_rules! unreachable {
    () => { $crate::panicking::panic("internal error: entered unreachable code") };
    ($($arg:tt)+) => {
        $crate::panic!(
            "internal error: entered unreachable code: {}",
            $crate::format_args!($($arg)+)
        )
    };
}

macro_rules! unimplemented {
    () => { $crate::panicking::panic("not implemented") };
    ($($arg:tt)+) => { $crate::panic!("not implemented: {}", $crate::format_args!($($arg)+)) };
}

macro_rules! todo {
    () => { $crate::panicking::panic("not yet implemented") };
    ($($arg:tt)+) => { $crate::panic!("not yet implemented: {}", $crate::format_args!($($arg)+)) };
}

macro_rules! assert {
    ($cond:expr $(,)?) => {
        if !$cond {
            $crate::panicking::panic($crate::concat!(
                "assertion failed: ",
                $crate::stringify!($cond)
            ))
        }
    };
    ($cond:expr, $($arg:tt)+) => { if !$cond { $crate::panic!($($arg)+) } };
}

macro_rules! assert_eq {
    ($left:expr, $right:expr $(,)?) => {{
        match (&$left, &$right) {
            (left_val, right_val) => {
                if !(*left_val == *right_val) {
                    let kind = $crate::panicking::AssertKind::Eq;
                    let none = $crate::option::Option::None;
                    $crate::panicking::assert_failed(kind, &*left_val, &*right_val, none);
                }
            }
        }
    }};
    ($left:expr, $right:expr, $($arg:tt)+) => {{
        match (&$left, &$right) {
            (left_val, right_val) => {
                if !(*left_val == *right_val) {
                    let kind = $crate::panicking::AssertKind::Eq;
                    $crate::panicking::assert_failed(
                        kind,
                        &*left_val,
                        &*right_val,
                        $crate::option::Option::Some($crate::format_args!($($arg)+)),
                    );
                }
            }
        }
    }};
}

macro_rules! assert_ne {
    ($left:expr, $right:expr $(,)?) => {{
        match (&$left, &$right) {
            (left_val, right_val) => {
                if *left_val == *right_val {
                    let kind = $crate::panicking::AssertKind::Ne;
                    let none = $crate::option::Option::None;
                    $crate::panicking::assert_failed(kind, &*left_val, &*right_val, none);
                }
            }
        }
    }};
    ($left:expr, $right:expr, $($arg:tt)+) => {{
        match (&$left, &$right) {
            (left_val, right_val) => {
                if *left_val == *right_val {
                    let kind = $crate::panicking::AssertKind::Ne;
                    $crate::panicking::assert_failed(
                        kind,
                        &*left_val,
                        &*right_val,
                        $crate::option::Option::Some($crate::format_args!($($arg)+)),
                    );
                }
            }
        }
    }};
}

macro_rules! assert_matches {
    ($left:expr, $(|)? $($pattern:pat_param)|+ $(if $guard:expr)? $(,)?) => {{
        match $left {
            $($pattern)|+ $(if $guard)? => {}
            ref left_val => {
                $crate::panicking::assert_matches_failed(
                    left_val,
                    $crate::stringify!($($pattern)|+ $(if $guard)?),
                    $crate::option::Option::None,
                );
            }
        }
    }};
    ($left:expr, $(|)? $($pattern:pat_param)|+ $(if $guard:expr)?, $($arg:tt)+) => {{
        match $left {
            $($pattern)|+ $(if $guard)? => {}
            ref left_val => {
                $crate::panicking::assert_matches_failed(
                    left_val,
                    $crate::stringify!($($pattern)|+ $(if $guard)?),
                    $crate::option::Option::Some($crate::format_args!($($arg)+)),
                );
            }
        }
    }};
}

macro_rules! debug_assert {
    ($($arg:tt)*) => { if $crate::cfg!(debug_assertions) { $crate::assert!($($arg)*); } };
}

macro_rules! debug_assert_eq {
    ($($arg:tt)*) => { if $crate::cfg!(debug_assertions) { $crate::assert_eq!($($arg)*); } };
}

macro_rules! debug_assert_ne {
    ($($arg:tt)*) => { if $crate::cfg!(debug_assertions) { $crate::assert_ne!($($arg)*); } };
}

macro_rules! debug_assert_matches {
    ($($arg:tt)*) => { if $crate::cfg!(debug_assertions) { $crate::assert_matches!($($arg)*); } };
}

macro_rules! matches {
    ($expression:expr, $pattern:pat $(if $guard:expr)? $(,)?) => {
        match $expression {
            $pattern $(if $guard)? => true,
            _ => false,
        }
    };
}

macro_rules! r#try {
    ($expr:expr $(,)?) => {
        match $expr {
            $crate::result::Result::Ok(val) => val,
            $crate::result::Result::Err(err) => {
                return $crate::result::Result::Err($crate::convert::From::from(err));
            }
        }
    };
}

macro_rules! ready {
    ($e:expr $(,)?) => {
        match $e {
            $crate::task::Poll::Ready(t) => t,
            $crate::task::Poll::Pending => return $crate::task::Poll::Pending,
        }
    };
}

macro_rules! pin {
    ($value:expr $(,)?) => {{
        super let mut pinned: $crate::pin::__Pinned<_> = $crate::pin::__Pinned { value: $value };
        unsafe { $crate::pin::__pin(&mut pinned) }
    }};
}

macro_rules! addr_of {
    ($place:expr) => { &raw const $place };
}

macro_rules! addr_of_mut {
    ($place:expr) => { &raw mut $place };
}

macro_rules! write {
    ($dst:expr, $($arg:tt)*) => { $dst.write_fmt($crate::format_args!($($arg)*)) };
}

macro_rules! writeln {
    ($dst:expr $(,)?) => { $crate::write!($dst, "\n") };
    ($dst:expr, $($arg:tt)*) => { $dst.write_fmt($crate::format_args_nl!($($arg)*)) };
}

macro_rules! format {
    // The temporaries of the arguments end with the block.
    ($($arg:tt)*) => {{ $crate::fmt::format($crate::format_args!($($arg)*)) }};
}

macro_rules! print {
    ($($arg:tt)*) => {{ $crate::io::_print($crate::format_args!($($arg)*)); }};
}

macro_rules! println {
    () => { $crate::print!("\n") };
    ($($arg:tt)*) => {{ $crate::io::_print($crate::format_args_nl!($($arg)*)); }};
}

macro_rules! eprint {
    ($($arg:tt)*) => {{ $crate::io::_eprint($crate::format_args!($($arg)*)); }};
}

macro_rules! eprintln {
    () => { $crate::eprint!("\n") };
    ($($arg:tt)*) => {{ $crate::io::_eprint($crate::format_args_nl!($($arg)*)); }};
}

macro_rules! dbg {
    () => {
        $crate::eprintln!("[{}:{}:{}]", $crate::file!(), $crate::line!(), $crate::column!())
    };
    ($val:expr $(,)?) => {
        match $val {
            tmp => {
                $crate::eprintln!(
                    "[{}:{}:{}] {} = {:#?}",
                    $crate::file!(),
                    $crate::line!(),
                    $crate::column!(),
                    $crate::stringify!($val),
                    &&tmp as &dyn $crate::fmt::Debug,
                );
                tmp
            }
        }
    };
    ($($val:expr),+ $(,)?) => { ($($crate::dbg!($val)),+,) };
}

macro_rules! vec {
    () => { $crate::vec::Vec::new() };
    ($elem:expr; $n:expr) => { $crate::vec::from_elem($elem, $n) };
    ($($x:expr),+ $(,)?) => { $crate::vec::__from_array([$($x),+]) };
}

macro_rules! thread_local {
    () => {};
    ($(#[$attr:meta])* $vis:vis static $name:ident: $t:ty = const $init:block; $($rest:tt)*) => {
        $crate::thread_local!(@constant $(#[$attr])* $vis $name, $t, $init);
        $crate::thread_local!($($rest)*);
    };
    ($(#[$attr:meta])* $vis:vis static $name:ident: $t:ty = const $init:block) => {
        $crate::thread_local!(@constant $(#[$attr])* $vis $name, $t, $init);
    };
    ($(#[$attr:meta])* $vis:vis static $name:ident: $t:ty = $init:expr; $($rest:tt)*) => {
        $crate::thread_local!(@key $(#[$attr])* $vis $name, $t, $init);
        $crate::thread_local!($($rest)*);
    };
    ($(#[$attr:meta])* $vis:vis static $name:ident: $t:ty = $init:expr) => {
        $crate::thread_local!(@key $(#[$attr])* $vis $name, $t, $init);
    };
    (@constant $(#[$attr:meta])* $vis:vis $name:ident, $t:ty, $init:expr) => {
        $(#[$attr])* $vis const $name: $crate::thread::LocalKey<$t> = {
            const __INIT: $t = $init;
            $crate::thread::LocalKey::__new(if $crate::mem::needs_drop::<$t>() {
                |_| {
                    #[thread_local]
                    static __VALUE: $crate::thread::__Constant<$t> =
                        $crate::thread::__Constant::new(__INIT);
                    __VALUE.get()
                }
            } else {
                |_| {
                    #[thread_local]
                    static __VALUE: $t = __INIT;
                    &raw const __VALUE
                }
            })
        };
    };
    (@key $(#[$attr:meta])* $vis:vis $name:ident, $t:ty, $init:expr) => {
        $(#[$attr])* $vis const $name: $crate::thread::LocalKey<$t> = {
            fn __init() -> $t { $init }
            $crate::thread::LocalKey::__new(|first| {
                #[thread_local]
                static __VALUE: $crate::thread::__Lazy<$t> = $crate::thread::__Lazy::new();
                __VALUE.get(first, __init)
            })
        };
    };
}
