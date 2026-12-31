//! How the types with fields or variants are stored: each field in the order of a list, and for an
//! enum the position of the variant first. A field or a variant that is not listed does not
//! compile.

macro_rules! structs {
    ($($name:ident { $($field:ident),* $(,)? })*) => { $(
        impl Stored for $name {
            fn write(&self, w: &mut Writer) {
                let Self { $($field),* } = self;
                $($field.write(w);)*
            }
            fn read(r: &mut Reader<'_>) -> Self {
                $(let $field = Stored::read(r);)*
                Self { $($field),* }
            }
        }
    )* };
}

macro_rules! enums {
    ($($name:ident {
        $($variant:ident $(($($part:ident),*))? $({ $($field:ident),* })?),* $(,)?
    })*) => { $(
        const _: () = {
            enum Tag {
                $($variant),*
            }
            impl Stored for $name {
                fn write(&self, w: &mut Writer) {
                    match self { $(
                        Self::$variant $(($($part),*))? $({ $($field),* })? => {
                            w.out.push(Tag::$variant as u8);
                            $($($part.write(w);)*)?
                            $($($field.write(w);)*)?
                        }
                    )* }
                }
                fn read(r: &mut Reader<'_>) -> Self {
                    let tag = r.byte();
                    $(
                        if tag == Tag::$variant as u8 {
                            $($(let $part = Stored::read(r);)*)?
                            $($(let $field = Stored::read(r);)*)?
                            return Self::$variant $(($($part),*))? $({ $($field),* })?;
                        }
                    )*
                    r.unknown(stringify!($name))
                }
            }
        };
    )* };
}
