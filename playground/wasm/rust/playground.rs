//! The graphics, input, and controls of the playground.
//!
//! A program opens the canvas with [`init`] and draws one frame after the other while
//! [`frame`] returns true. A slider, a button, or another control appears where the program
//! asks for its value.

use std::ffi::CString;
use std::ops::{BitOr, RangeInclusive};

/// The constants and the functions of `<playground.h>`, on which the others here are built.
pub mod raw {
    use super::{Vertex, Vertex2d};
    use std::ffi::{c_char, c_void};

    macro_rules! constants {
        ($($ty:ident { $($name:ident = $value:expr,)* })*) => {
            $($(pub const $name: $ty = $value;)*)*
        };
    }
    constants! {
        u32 {
            PG_INIT_RESIZABLE = 1 << 0,
            PG_INIT_PIXELATED = 1 << 1,
            PG_INIT_ANTIALIAS = 1 << 2,
            PG_INIT_DEPTH = 1 << 3,
            PG_INIT_PRESERVE_BUFFER = 1 << 4,
            PG_CAP_2D = 1 << 0,
            PG_CAP_WEBGL2 = 1 << 1,
            PG_CAP_HEADLESS = 1 << 2,
            PG_CAP_CONTROLS = 1 << 3,
            PG_3D_DEPTH_TEST = 1 << 0,
            PG_3D_DEPTH_WRITE = 1 << 1,
            PG_3D_CULL_BACK = 1 << 2,
            PG_3D_CULL_FRONT = 1 << 3,
            PG_3D_WIREFRAME = 1 << 4,
            PG_3D_LIT = 1 << 5,
            PG_3D_BLEND = 1 << 6,
            PG_MOUSE_LEFT = 1 << 0,
            PG_MOUSE_RIGHT = 1 << 1,
            PG_MOUSE_MIDDLE = 1 << 2,
        }
        i32 {
            PG_PIXFMT_RGBA8 = 0,
            PG_PIXFMT_XRGB8 = 1,
            PG_PIXFMT_RGB8 = 2,
            PG_PIXFMT_R8 = 3,
            PG_FILTER_NEAREST = 0,
            PG_FILTER_LINEAR = 1,
            PG_BLEND_ALPHA = 0,
            PG_BLEND_ADD = 1,
            PG_BLEND_MULTIPLY = 2,
            PG_BLEND_NONE = 3,
            PG_USAGE_STATIC = 0,
            PG_USAGE_DYNAMIC = 1,
            PG_PRIM_TRIS = 0,
            PG_PRIM_LINES = 1,
            PG_PRIM_POINTS = 2,
            PG_LIGHT_OFF = 0,
            PG_LIGHT_DIR = 1,
            PG_LIGHT_POINT = 2,
            PG_MOD_SHIFT = 1 << 0,
            PG_MOD_CTRL = 1 << 1,
            PG_MOD_ALT = 1 << 2,
            PG_MOD_META = 1 << 3,
            PG_EVT_NONE = 0,
            PG_EVT_KEY_DOWN = 1,
            PG_EVT_KEY_UP = 2,
            PG_EVT_CHAR = 3,
            PG_EVT_MOUSE_MOVE = 4,
            PG_EVT_MOUSE_DOWN = 5,
            PG_EVT_MOUSE_UP = 6,
            PG_EVT_WHEEL = 7,
            PG_EVT_RESIZE = 8,
            PG_KEY_SPACE = 32,
            PG_KEY_ESCAPE = 256,
            PG_KEY_ENTER = 257,
            PG_KEY_TAB = 258,
            PG_KEY_BACKSPACE = 259,
            PG_KEY_LEFT = 260,
            PG_KEY_RIGHT = 261,
            PG_KEY_UP = 262,
            PG_KEY_DOWN = 263,
            PG_KEY_SHIFT = 264,
            PG_KEY_CTRL = 265,
            PG_KEY_ALT = 266,
            PG_KEY_HOME = 267,
            PG_KEY_END = 268,
            PG_KEY_PAGE_UP = 269,
            PG_KEY_PAGE_DOWN = 270,
            PG_KEY_F1 = 290,
            PG_KEY_F2 = 291,
            PG_KEY_F3 = 292,
            PG_KEY_F4 = 293,
            PG_KEY_F5 = 294,
            PG_KEY_F6 = 295,
            PG_KEY_F7 = 296,
            PG_KEY_F8 = 297,
            PG_KEY_F9 = 298,
            PG_KEY_F10 = 299,
            PG_KEY_F11 = 300,
            PG_KEY_F12 = 301,
            PG_CMAP_VIRIDIS = 0,
            PG_CMAP_PLASMA = 1,
            PG_CMAP_INFERNO = 2,
            PG_CMAP_TURBO = 3,
            PG_CMAP_COOLWARM = 4,
            PG_CMAP_GRAY = 5,
        }
    }

    #[repr(C)]
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Event {
        pub kind: i32,
        pub code: i32,
        pub mods: i32,
        pub codepoint: u32,
        pub x: f32,
        pub y: f32,
        pub dx: f32,
        pub dy: f32,
    }

    unsafe extern "C" {
        pub fn pg_init(w: i32, h: i32, title: *const c_char) -> i32;
        pub fn pg_init_ex(w: i32, h: i32, title: *const c_char, flags: u32) -> i32;
        pub safe fn pg_frame() -> i32;
        pub safe fn pg_present();
        pub safe fn pg_width() -> i32;
        pub safe fn pg_height() -> i32;
        pub safe fn pg_time() -> f64;
        pub safe fn pg_dt() -> f32;
        pub safe fn pg_caps() -> u32;

        pub safe fn pg_key_down(key: i32) -> i32;
        pub safe fn pg_key_pressed(key: i32) -> i32;
        pub safe fn pg_key_released(key: i32) -> i32;
        pub fn pg_mouse(x: *mut f32, y: *mut f32, buttons: *mut u32);
        pub fn pg_mouse_delta(dx: *mut f32, dy: *mut f32, wheel: *mut f32);
        pub fn pg_poll_event(out: *mut Event) -> i32;

        pub fn pg_slider_f(
            id: *const c_char,
            label: *const c_char,
            min: f32,
            max: f32,
            default: f32,
            step: f32,
        ) -> f32;
        pub fn pg_slider_i(
            id: *const c_char,
            label: *const c_char,
            min: i32,
            max: i32,
            default: i32,
        ) -> i32;
        pub fn pg_checkbox(id: *const c_char, label: *const c_char, default: i32) -> i32;
        pub fn pg_button(id: *const c_char, label: *const c_char) -> i32;
        pub fn pg_select(
            id: *const c_char,
            label: *const c_char,
            options: *const c_char,
            default: i32,
        ) -> i32;

        pub fn pg_blit(pixels: *const c_void, w: i32, h: i32);
        pub fn pg_blit_ex(
            pixels: *const c_void,
            w: i32,
            h: i32,
            stride: i32,
            format: i32,
            dx: f32,
            dy: f32,
            dw: f32,
            dh: f32,
            filter: i32,
        );
        pub fn pg_tex_create(
            w: i32,
            h: i32,
            format: i32,
            filter: i32,
            pixels: *const c_void,
        ) -> i32;
        pub fn pg_tex_update(
            tex: i32,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            format: i32,
            pixels: *const c_void,
        );
        pub safe fn pg_tex_destroy(tex: i32);

        pub safe fn pg_clear(color: u32);
        pub safe fn pg_save();
        pub safe fn pg_restore();
        pub safe fn pg_translate(x: f32, y: f32);
        pub safe fn pg_rotate(radians: f32);
        pub safe fn pg_scale(sx: f32, sy: f32);
        pub safe fn pg_clip(x: f32, y: f32, w: f32, h: f32);
        pub safe fn pg_unclip();
        pub safe fn pg_blend(mode: i32);
        pub safe fn pg_rect(x: f32, y: f32, w: f32, h: f32, color: u32);
        pub safe fn pg_rect_stroke(x: f32, y: f32, w: f32, h: f32, line: f32, color: u32);
        pub safe fn pg_circle(x: f32, y: f32, r: f32, color: u32);
        pub safe fn pg_circle_stroke(x: f32, y: f32, r: f32, line: f32, color: u32);
        pub safe fn pg_line(x0: f32, y0: f32, x1: f32, y1: f32, line: f32, color: u32);
        pub safe fn pg_tri(x0: f32, y0: f32, x1: f32, y1: f32, x2: f32, y2: f32, color: u32);
        pub fn pg_poly(points: *const [f32; 2], count: i32, color: u32, line: f32);
        pub fn pg_quads_2d(vertices: *const Vertex2d, count: i32, tex: i32);
        pub safe fn pg_sprite(
            tex: i32,
            sx: f32,
            sy: f32,
            sw: f32,
            sh: f32,
            dx: f32,
            dy: f32,
            dw: f32,
            dh: f32,
            tint: u32,
        );
        pub fn pg_text(x: f32, y: f32, size: f32, color: u32, text: *const c_char);

        pub fn pg_3d_begin(view: *const f32, projection: *const f32);
        pub safe fn pg_3d_end();
        pub safe fn pg_3d_clear_depth();
        pub safe fn pg_3d_state(flags: u32);
        pub safe fn pg_3d_ambient(r: f32, g: f32, b: f32);
        pub safe fn pg_3d_light(
            slot: i32,
            kind: i32,
            x: f32,
            y: f32,
            z: f32,
            r: f32,
            g: f32,
            b: f32,
            intensity: f32,
        );
        pub safe fn pg_3d_material(color: u32, specular: f32, shininess: f32, tex: i32);
        pub fn pg_mesh_create(
            vertices: *const Vertex,
            vertex_count: i32,
            indices: *const u32,
            index_count: i32,
            usage: i32,
        ) -> i32;
        pub fn pg_mesh_update(
            mesh: i32,
            vertices: *const Vertex,
            vertex_count: i32,
            indices: *const u32,
            index_count: i32,
        );
        pub safe fn pg_mesh_destroy(mesh: i32);
        pub fn pg_draw_mesh(mesh: i32, model: *const f32, primitive: i32);
        pub fn pg_draw_verts_3d(
            vertices: *const Vertex,
            count: i32,
            model: *const f32,
            primitive: i32,
        );

        pub fn pg_shader_create(vertex: *const c_char, fragment: *const c_char) -> i32;
        pub safe fn pg_shader_use(shader: i32);
        pub safe fn pg_shader_destroy(shader: i32);
        pub safe fn pg_draw_fullscreen();
        pub fn pg_uniform_f(shader: i32, name: *const c_char, values: *const f32, count: i32);
        pub fn pg_uniform_i(shader: i32, name: *const c_char, value: i32);
        pub fn pg_uniform_tex(shader: i32, name: *const c_char, slot: i32, tex: i32);
        pub safe fn pg_target_create(w: i32, h: i32, has_depth: i32) -> i32;
        pub safe fn pg_target_bind(target: i32);
        pub safe fn pg_target_tex(target: i32) -> i32;
        pub safe fn pg_target_destroy(target: i32);
    }
}

use raw::*;

/// The text up to its first zero byte, as C has it.
fn c(text: &str) -> CString {
    let text = text.split('\0').next().unwrap_or_default();
    CString::new(text).unwrap_or_default()
}

fn count<T>(items: &[T]) -> i32 {
    items.len().try_into().expect("too many items")
}

macro_rules! flags {
    ($($(#[$doc:meta])* $name:ident($bits:ty) { $($flag:ident = $value:expr),* $(,)? })*) => {$(
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
        pub struct $name(pub $bits);
        impl $name {
            $(pub const $flag: $name = $name($value);)*
            /// Whether all flags of `other` are set.
            pub const fn contains(self, other: $name) -> bool {
                self.0 & other.0 == other.0
            }
        }
        impl BitOr for $name {
            type Output = $name;
            fn bitor(self, other: $name) -> $name {
                $name(self.0 | other.0)
            }
        }
    )*};
}
flags! {
    /// How [`init_with`] opens the canvas.
    Canvas(u32) {
        RESIZABLE = PG_INIT_RESIZABLE,
        PIXELATED = PG_INIT_PIXELATED,
        ANTIALIAS = PG_INIT_ANTIALIAS,
        DEPTH = PG_INIT_DEPTH,
        PRESERVE_BUFFER = PG_INIT_PRESERVE_BUFFER,
    }
    /// What the page can do.
    Caps(u32) {
        CANVAS_2D = PG_CAP_2D,
        WEBGL2 = PG_CAP_WEBGL2,
        HEADLESS = PG_CAP_HEADLESS,
        CONTROLS = PG_CAP_CONTROLS,
    }
    /// Buttons of the mouse.
    Buttons(u32) { LEFT = PG_MOUSE_LEFT, RIGHT = PG_MOUSE_RIGHT, MIDDLE = PG_MOUSE_MIDDLE }
    /// Keys that are down together with another one.
    Mods(i32) { SHIFT = PG_MOD_SHIFT, CTRL = PG_MOD_CTRL, ALT = PG_MOD_ALT, META = PG_MOD_META }
    /// How triangles in space are drawn.
    State(u32) {
        DEPTH_TEST = PG_3D_DEPTH_TEST,
        DEPTH_WRITE = PG_3D_DEPTH_WRITE,
        CULL_BACK = PG_3D_CULL_BACK,
        CULL_FRONT = PG_3D_CULL_FRONT,
        WIREFRAME = PG_3D_WIREFRAME,
        LIT = PG_3D_LIT,
        BLEND = PG_3D_BLEND,
    }
}

// The canvas

/// Opens a canvas. Returns false if there is none, as in a run without graphics.
pub fn init(width: i32, height: i32, title: &str) -> bool {
    init_with(width, height, title, Canvas::default())
}
pub fn init_with(width: i32, height: i32, title: &str, canvas: Canvas) -> bool {
    unsafe { pg_init_ex(width, height, c(title).as_ptr(), canvas.0) != 0 }
}
/// Shows what was drawn and waits for the next frame. Returns false when the program should end.
pub fn frame() -> bool {
    pg_frame() != 0
}
/// Shows what was drawn so far.
pub fn present() {
    pg_present();
}
/// The width and the height of the canvas.
pub fn size() -> (i32, i32) {
    (pg_width(), pg_height())
}
/// The seconds since the canvas was opened.
pub fn time() -> f64 {
    pg_time()
}
/// The seconds since the frame before.
pub fn dt() -> f32 {
    pg_dt()
}
pub fn caps() -> Caps {
    Caps(pg_caps())
}

// Colors

/// A color, 0xRRGGBBAA.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Color(pub u32);

impl Color {
    pub const WHITE: Color = Color::rgb(255, 255, 255);
    pub const BLACK: Color = Color::rgb(0, 0, 0);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
        Color::rgba(r, g, b, 255)
    }
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
        Color(u32::from_be_bytes([r, g, b, a]))
    }
    /// The same color with another opacity.
    pub const fn with_alpha(self, a: u8) -> Color {
        Color(self.0 & !0xff | a as u32)
    }
    /// A color by its hue, its saturation, and its value, each from 0 to 1.
    pub fn hsv(h: f32, s: f32, v: f32) -> Color {
        let h = 6.0 * h.rem_euclid(1.0);
        let part = |n: f32| {
            let k = (n + h) % 6.0;
            v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)
        };
        let [r, g, b] = [5.0, 3.0, 1.0].map(|n| (255.0 * part(n)).round() as u8);
        Color::rgb(r, g, b)
    }
    /// The bytes of a pixel: red, green, blue, and the opacity.
    pub const fn pixel(self) -> [u8; 4] {
        self.0.to_be_bytes()
    }
}

/// Colors for the numbers from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Colormap {
    Viridis = PG_CMAP_VIRIDIS as isize,
    Plasma = PG_CMAP_PLASMA as isize,
    Inferno = PG_CMAP_INFERNO as isize,
    Turbo = PG_CMAP_TURBO as isize,
    Coolwarm = PG_CMAP_COOLWARM as isize,
    Gray = PG_CMAP_GRAY as isize,
}

impl Colormap {
    pub const ALL: [Colormap; 6] = {
        use Colormap::*;
        [Viridis, Plasma, Inferno, Turbo, Coolwarm, Gray]
    };
    pub const NAMES: [&str; 6] = ["Viridis", "Plasma", "Inferno", "Turbo", "Coolwarm", "Gray"];

    /// The color of a number; those outside of the range have that of its nearer end.
    pub fn color(self, t: f32) -> Color {
        let t = t.max(0.0).min(1.0);
        // The colors of 0, 1/4, 1/2, 3/4, and 1, each 0xRRGGBB.
        let stops: [u32; 5] = match self {
            Colormap::Viridis => [0x440154, 0x3b528b, 0x21918c, 0x5ec962, 0xfde725],
            Colormap::Plasma => [0x0d0887, 0x7e03a8, 0xcc4778, 0xf89540, 0xf0f921],
            Colormap::Inferno => [0x000004, 0x57106e, 0xbc3754, 0xf98e09, 0xfcffa4],
            Colormap::Turbo => [0x30123b, 0x28bceb, 0xa4fc3c, 0xfb7e21, 0x7a0403],
            Colormap::Coolwarm => [0x3b4cc0, 0x8db0fe, 0xdddddd, 0xf49a7b, 0xb40426],
            Colormap::Gray => {
                let level = (t * 255.0 + 0.5) as u8;
                return Color::rgb(level, level, level);
            }
        };
        let low = ((4.0 * t) as usize).min(3);
        let rest = 4.0 * t - low as f32;
        let mix = |shift: u32| {
            let [a, b] = [low, low + 1].map(|i| f32::from((stops[i] >> shift) as u8));
            (a + (b - a) * rest + 0.5) as u8
        };
        Color::rgb(mix(16), mix(8), mix(0))
    }
}

// Input

/// A key: that of a letter or a digit is its character in ASCII, in upper case.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key(pub i32);

impl Key {
    pub const SPACE: Key = Key(PG_KEY_SPACE);
    pub const ESCAPE: Key = Key(PG_KEY_ESCAPE);
    pub const ENTER: Key = Key(PG_KEY_ENTER);
    pub const TAB: Key = Key(PG_KEY_TAB);
    pub const BACKSPACE: Key = Key(PG_KEY_BACKSPACE);
    pub const LEFT: Key = Key(PG_KEY_LEFT);
    pub const RIGHT: Key = Key(PG_KEY_RIGHT);
    pub const UP: Key = Key(PG_KEY_UP);
    pub const DOWN: Key = Key(PG_KEY_DOWN);
    pub const SHIFT: Key = Key(PG_KEY_SHIFT);
    pub const CTRL: Key = Key(PG_KEY_CTRL);
    pub const ALT: Key = Key(PG_KEY_ALT);
    pub const HOME: Key = Key(PG_KEY_HOME);
    pub const END: Key = Key(PG_KEY_END);
    pub const PAGE_UP: Key = Key(PG_KEY_PAGE_UP);
    pub const PAGE_DOWN: Key = Key(PG_KEY_PAGE_DOWN);

    /// The function key with the number `n`, from 1 to 12.
    pub const fn f(n: i32) -> Key {
        Key(PG_KEY_F1 + n - 1)
    }
    pub fn is_down(self) -> bool {
        pg_key_down(self.0) != 0
    }
    /// Whether it went down since the frame before.
    pub fn is_pressed(self) -> bool {
        pg_key_pressed(self.0) != 0
    }
    pub fn is_released(self) -> bool {
        pg_key_released(self.0) != 0
    }
}

impl From<char> for Key {
    fn from(c: char) -> Key {
        Key(c.to_ascii_uppercase() as i32)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mouse {
    pub x: f32,
    pub y: f32,
    pub buttons: Buttons,
}
impl Mouse {
    pub fn is_down(&self) -> bool {
        self.buttons.contains(Buttons::LEFT)
    }
}
pub fn mouse() -> Mouse {
    let mut m = Mouse::default();
    unsafe { pg_mouse(&mut m.x, &mut m.y, &mut m.buttons.0) };
    m
}

/// How far the mouse and its wheel moved since the frame before.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Motion {
    pub dx: f32,
    pub dy: f32,
    pub wheel: f32,
}
pub fn mouse_delta() -> Motion {
    let mut m = Motion::default();
    unsafe { pg_mouse_delta(&mut m.dx, &mut m.dy, &mut m.wheel) };
    m
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    KeyDown(Key, Mods),
    KeyUp(Key, Mods),
    Char(char),
    MouseMove { x: f32, y: f32, dx: f32, dy: f32 },
    MouseDown { x: f32, y: f32, button: Buttons },
    MouseUp { x: f32, y: f32, button: Buttons },
    Wheel(f32),
    Resize { width: f32, height: f32 },
}

/// The events since the last call.
pub fn events() -> impl Iterator<Item = Event> {
    std::iter::from_fn(|| {
        loop {
            let mut e = raw::Event::default();
            if unsafe { pg_poll_event(&mut e) } == 0 {
                return None;
            }
            let (key, mods, button) = (Key(e.code), Mods(e.mods), Buttons(e.code as u32));
            let (x, y) = (e.x, e.y);
            return Some(match e.kind {
                PG_EVT_KEY_DOWN => Event::KeyDown(key, mods),
                PG_EVT_KEY_UP => Event::KeyUp(key, mods),
                PG_EVT_CHAR => Event::Char(char::from_u32(e.codepoint).unwrap_or_default()),
                PG_EVT_MOUSE_MOVE => Event::MouseMove {
                    x,
                    y,
                    dx: e.dx,
                    dy: e.dy,
                },
                PG_EVT_MOUSE_DOWN => Event::MouseDown { x, y, button },
                PG_EVT_MOUSE_UP => Event::MouseUp { x, y, button },
                PG_EVT_WHEEL => Event::Wheel(e.dy),
                PG_EVT_RESIZE => Event::Resize {
                    width: x,
                    height: y,
                },
                _ => continue,
            });
        }
    })
}

// Controls. The page tells them apart by `id`.

pub fn slider(id: &str, label: &str, range: RangeInclusive<f32>, default: f32, step: f32) -> f32 {
    let (id, label, (min, max)) = (c(id), c(label), range.into_inner());
    unsafe { pg_slider_f(id.as_ptr(), label.as_ptr(), min, max, default, step) }
}
pub fn slider_int(id: &str, label: &str, range: RangeInclusive<i32>, default: i32) -> i32 {
    let (id, label, (min, max)) = (c(id), c(label), range.into_inner());
    unsafe { pg_slider_i(id.as_ptr(), label.as_ptr(), min, max, default) }
}
pub fn checkbox(id: &str, label: &str, default: bool) -> bool {
    unsafe { pg_checkbox(c(id).as_ptr(), c(label).as_ptr(), default.into()) != 0 }
}
/// Whether the button was pressed since the frame before.
pub fn button(id: &str, label: &str) -> bool {
    unsafe { pg_button(c(id).as_ptr(), c(label).as_ptr()) != 0 }
}
/// The index of the option that is chosen. The names have no commas.
pub fn select(id: &str, label: &str, options: &[&str], default: usize) -> usize {
    let (id, label, list) = (c(id), c(label), c(&options.join(",")));
    let chosen = unsafe { pg_select(id.as_ptr(), label.as_ptr(), list.as_ptr(), default as i32) };
    (chosen.max(0) as usize).min(options.len().saturating_sub(1))
}

// Drawing in the plane

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blend {
    Alpha = PG_BLEND_ALPHA as isize,
    Add = PG_BLEND_ADD as isize,
    Multiply = PG_BLEND_MULTIPLY as isize,
    None = PG_BLEND_NONE as isize,
}
/// What is between two pixels of a picture that is drawn larger or smaller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    Nearest = PG_FILTER_NEAREST as isize,
    Linear = PG_FILTER_LINEAR as isize,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }
}

pub fn clear(color: Color) {
    pg_clear(color.0);
}
/// Runs `draw`, behind which the transformation and the clip are the same as before it.
pub fn saved<T>(draw: impl FnOnce() -> T) -> T {
    pg_save();
    let value = draw();
    pg_restore();
    value
}
pub fn translate(x: f32, y: f32) {
    pg_translate(x, y);
}
pub fn rotate(radians: f32) {
    pg_rotate(radians);
}
pub fn scale(sx: f32, sy: f32) {
    pg_scale(sx, sy);
}
/// Limits what is drawn to a rectangle, or to none.
pub fn clip(area: Option<Rect>) {
    match area {
        Some(r) => pg_clip(r.x, r.y, r.w, r.h),
        None => pg_unclip(),
    }
}
pub fn blend(mode: Blend) {
    pg_blend(mode as i32);
}
pub fn rect(x: f32, y: f32, w: f32, h: f32, color: Color) {
    pg_rect(x, y, w, h, color.0);
}
pub fn rect_outline(x: f32, y: f32, w: f32, h: f32, line: f32, color: Color) {
    pg_rect_stroke(x, y, w, h, line, color.0);
}
pub fn circle(x: f32, y: f32, radius: f32, color: Color) {
    pg_circle(x, y, radius, color.0);
}
pub fn circle_outline(x: f32, y: f32, radius: f32, line: f32, color: Color) {
    pg_circle_stroke(x, y, radius, line, color.0);
}
pub fn line(from: [f32; 2], to: [f32; 2], width: f32, color: Color) {
    pg_line(from[0], from[1], to[0], to[1], width, color.0);
}
pub fn triangle([a, b, c]: [[f32; 2]; 3], color: Color) {
    pg_tri(a[0], a[1], b[0], b[1], c[0], c[1], color.0);
}
pub fn polygon(points: &[[f32; 2]], color: Color) {
    unsafe { pg_poly(points.as_ptr(), count(points), color.0, 0.0) };
}
/// Lines from each point to the next one.
pub fn path(points: &[[f32; 2]], width: f32, color: Color) {
    unsafe { pg_poly(points.as_ptr(), count(points), color.0, width) };
}
/// Text whose top left corner is at `x` and `y`.
pub fn text(x: f32, y: f32, size: f32, color: Color, text: &str) {
    unsafe { pg_text(x, y, size, color.0, c(text).as_ptr()) };
}

/// The number of pixels of a picture must fit its size.
#[track_caller]
fn check(pixels: &[[u8; 4]], w: i32, h: i32) {
    let needed = u64::try_from(w).unwrap_or(0) * u64::try_from(h).unwrap_or(0);
    assert_eq!(
        pixels.len() as u64,
        needed,
        "a picture of {w} by {h} pixels"
    );
}

/// Draws the pixels, `w` in each row, into the rectangle `to`.
#[track_caller]
pub fn blit(pixels: &[[u8; 4]], w: i32, h: i32, to: Rect, filter: Filter) {
    check(pixels, w, h);
    let from = pixels.as_ptr().cast();
    unsafe {
        pg_blit_ex(
            from,
            w,
            h,
            0,
            PG_PIXFMT_RGBA8,
            to.x,
            to.y,
            to.w,
            to.h,
            filter as i32,
        )
    };
}

/// A picture that the page keeps.
#[derive(Debug)]
pub struct Texture(i32);

impl Texture {
    #[track_caller]
    pub fn new(pixels: &[[u8; 4]], w: i32, h: i32, filter: Filter) -> Texture {
        check(pixels, w, h);
        Texture(unsafe {
            pg_tex_create(w, h, PG_PIXFMT_RGBA8, filter as i32, pixels.as_ptr().cast())
        })
    }
    /// Replaces the pixels from `x` and `y` on.
    #[track_caller]
    pub fn update(&self, x: i32, y: i32, pixels: &[[u8; 4]], w: i32, h: i32) {
        check(pixels, w, h);
        unsafe { pg_tex_update(self.0, x, y, w, h, PG_PIXFMT_RGBA8, pixels.as_ptr().cast()) };
    }
    /// Draws the part `from`, whose colors are multiplied by `tint`.
    pub fn draw(&self, from: Rect, to: Rect, tint: Color) {
        let (x, y, w, h) = (to.x, to.y, to.w, to.h);
        pg_sprite(self.0, from.x, from.y, from.w, from.h, x, y, w, h, tint.0);
    }
}
impl Drop for Texture {
    fn drop(&mut self) {
        pg_tex_destroy(self.0);
    }
}
fn id_of(texture: Option<&Texture>) -> i32 {
    texture.map_or(0, |t| t.0)
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vertex2d {
    pub at: [f32; 2],
    /// The place in the texture, from 0 to 1.
    pub uv: [f32; 2],
    pub color: Color,
}
/// Draws a quadrangle for every four vertices.
pub fn quads(vertices: &[Vertex2d], texture: Option<&Texture>) {
    unsafe { pg_quads_2d(vertices.as_ptr(), count(vertices), id_of(texture)) };
}

// Drawing in space

/// The columns of a matrix, one after the other.
pub type Mat4 = [f32; 16];

pub mod mat4 {
    use super::Mat4;

    pub const IDENTITY: Mat4 = scale(1.0, 1.0, 1.0);

    /// `a` times `b`: what applies `b` first.
    pub fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
        std::array::from_fn(|i| (0..4).map(|k| a[4 * k + i % 4] * b[i / 4 * 4 + k]).sum())
    }
    pub const fn scale(x: f32, y: f32, z: f32) -> Mat4 {
        [
            x, 0.0, 0.0, 0.0, 0.0, y, 0.0, 0.0, 0.0, 0.0, z, 0.0, 0.0, 0.0, 0.0, 1.0,
        ]
    }
    pub const fn translate(x: f32, y: f32, z: f32) -> Mat4 {
        [
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, x, y, z, 1.0,
        ]
    }
    pub fn rotate_x(radians: f32) -> Mat4 {
        let (s, c) = radians.sin_cos();
        [
            1.0, 0.0, 0.0, 0.0, 0.0, c, s, 0.0, 0.0, -s, c, 0.0, 0.0, 0.0, 0.0, 1.0,
        ]
    }
    pub fn rotate_y(radians: f32) -> Mat4 {
        let (s, c) = radians.sin_cos();
        [
            c, 0.0, -s, 0.0, 0.0, 1.0, 0.0, 0.0, s, 0.0, c, 0.0, 0.0, 0.0, 0.0, 1.0,
        ]
    }
    pub fn rotate_z(radians: f32) -> Mat4 {
        let (s, c) = radians.sin_cos();
        [
            c, s, 0.0, 0.0, -s, c, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ]
    }
    /// A view with the angle `fov` from the bottom to the top.
    pub fn perspective(fov: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
        let (f, depth) = (1.0 / (0.5 * fov).tan(), near - far);
        let mut m = scale(f / aspect, f, (far + near) / depth);
        (m[11], m[14], m[15]) = (-1.0, 2.0 * far * near / depth, 0.0);
        m
    }
    /// The view from `eye` to `target`.
    pub fn look_at(eye: [f32; 3], target: [f32; 3], up: [f32; 3]) -> Mat4 {
        let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let cross = |a: [f32; 3], b: [f32; 3]| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let unit = |a: [f32; 3]| {
            let length = dot(a, a).sqrt();
            a.map(|x| if length > 1e-8 { x / length } else { x })
        };
        let front = unit([target[0] - eye[0], target[1] - eye[1], target[2] - eye[2]]);
        let side = unit(cross(front, up));
        let up = cross(side, front);
        let mut m = IDENTITY;
        for i in 0..3 {
            (m[4 * i], m[4 * i + 1], m[4 * i + 2]) = (side[i], up[i], -front[i]);
        }
        (m[12], m[13], m[14]) = (-dot(side, eye), -dot(up, eye), dot(front, eye));
        m
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vertex {
    pub at: [f32; 3],
    pub normal: [f32; 3],
    /// The place in the texture, from 0 to 1.
    pub uv: [f32; 2],
    pub color: Color,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Primitive {
    Triangles = PG_PRIM_TRIS as isize,
    Lines = PG_PRIM_LINES as isize,
    Points = PG_PRIM_POINTS as isize,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Light {
    Off,
    /// Light from far away in this direction.
    Direction([f32; 3]),
    Point([f32; 3]),
}

/// Runs `draw` for what is in space.
pub fn scene<T>(view: &Mat4, projection: &Mat4, draw: impl FnOnce() -> T) -> T {
    unsafe { pg_3d_begin(view.as_ptr(), projection.as_ptr()) };
    let value = draw();
    pg_3d_end();
    value
}
pub fn clear_depth() {
    pg_3d_clear_depth();
}
pub fn state(state: State) {
    pg_3d_state(state.0);
}
pub fn ambient([r, g, b]: [f32; 3]) {
    pg_3d_ambient(r, g, b);
}
/// Sets the light with the number `slot`.
pub fn light(slot: i32, light: Light, [r, g, b]: [f32; 3], intensity: f32) {
    let (kind, [x, y, z]) = match light {
        Light::Off => (PG_LIGHT_OFF, [0.0; 3]),
        Light::Direction(d) => (PG_LIGHT_DIR, d),
        Light::Point(p) => (PG_LIGHT_POINT, p),
    };
    pg_3d_light(slot, kind, x, y, z, r, g, b, intensity);
}
pub fn material(color: Color, specular: f32, shininess: f32, texture: Option<&Texture>) {
    pg_3d_material(color.0, specular, shininess, id_of(texture));
}
pub fn draw(vertices: &[Vertex], model: &Mat4, primitive: Primitive) {
    let n = count(vertices);
    unsafe { pg_draw_verts_3d(vertices.as_ptr(), n, model.as_ptr(), primitive as i32) };
}

/// Vertices that the page keeps.
#[derive(Debug)]
pub struct Mesh(i32);

impl Mesh {
    /// Without indices, the vertices are drawn in their order. `changes` says whether the mesh
    /// is updated often.
    pub fn new(vertices: &[Vertex], indices: &[u32], changes: bool) -> Mesh {
        let (n, m) = (count(vertices), count(indices));
        let (vertices, indices) = (vertices.as_ptr(), indices.as_ptr());
        Mesh(unsafe { pg_mesh_create(vertices, n, indices, m, changes.into()) })
    }
    pub fn update(&self, vertices: &[Vertex], indices: &[u32]) {
        let (n, m) = (count(vertices), count(indices));
        unsafe { pg_mesh_update(self.0, vertices.as_ptr(), n, indices.as_ptr(), m) };
    }
    pub fn draw(&self, model: &Mat4, primitive: Primitive) {
        unsafe { pg_draw_mesh(self.0, model.as_ptr(), primitive as i32) };
    }
}
impl Drop for Mesh {
    fn drop(&mut self) {
        pg_mesh_destroy(self.0);
    }
}

/// A program for the graphics processor, in GLSL.
#[derive(Debug)]
pub struct Shader(i32);

impl Shader {
    /// `None` if it does not compile. The page has a program for the vertices.
    pub fn new(vertex: Option<&str>, fragment: &str) -> Option<Shader> {
        let vertex = vertex.map(c);
        let vertex = vertex.as_ref().map_or(std::ptr::null(), |v| v.as_ptr());
        let shader = unsafe { pg_shader_create(vertex, c(fragment).as_ptr()) };
        (shader > 0).then_some(Shader(shader))
    }
    pub fn set(&self, name: &str, values: &[f32]) {
        unsafe { pg_uniform_f(self.0, c(name).as_ptr(), values.as_ptr(), count(values)) };
    }
    pub fn set_int(&self, name: &str, value: i32) {
        unsafe { pg_uniform_i(self.0, c(name).as_ptr(), value) };
    }
    pub fn set_texture(&self, name: &str, slot: i32, texture: &Texture) {
        unsafe { pg_uniform_tex(self.0, c(name).as_ptr(), slot, texture.0) };
    }
    /// Runs `draw` with this program in place of that of the page.
    pub fn with<T>(&self, draw: impl FnOnce() -> T) -> T {
        pg_shader_use(self.0);
        let value = draw();
        pg_shader_use(0);
        value
    }
}
impl Drop for Shader {
    fn drop(&mut self) {
        pg_shader_destroy(self.0);
    }
}
/// Draws the whole canvas with the shader.
pub fn draw_fullscreen() {
    pg_draw_fullscreen();
}

/// A picture to draw to.
#[derive(Debug)]
pub struct Target {
    id: i32,
    texture: std::mem::ManuallyDrop<Texture>,
}

impl Target {
    pub fn new(w: i32, h: i32, has_depth: bool) -> Target {
        let id = pg_target_create(w, h, has_depth.into());
        // The texture belongs to the target.
        let texture = std::mem::ManuallyDrop::new(Texture(pg_target_tex(id)));
        Target { id, texture }
    }
    pub fn texture(&self) -> &Texture {
        &self.texture
    }
    /// Runs `draw`, which draws to this picture instead of the canvas.
    pub fn with<T>(&self, draw: impl FnOnce() -> T) -> T {
        pg_target_bind(self.id);
        let value = draw();
        pg_target_bind(0);
        value
    }
}
impl Drop for Target {
    fn drop(&mut self) {
        pg_target_destroy(self.id);
    }
}
