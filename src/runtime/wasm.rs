//! One pool of compiled members per target and thread. Both direct
//! lowering and the object linker use the same member index.

use super::OnDemandSources;
use crate::badc_backend::linker::on_demand::{Member, RuntimeSources, select};
use crate::badc_backend::linker::wasm_link::{self, LinkRuntime, RuntimeObjects};
use crate::badc_codegen::wasm::Runtime;
use crate::{
    C5Error, CompileOptions, Target, WasmLinkItem, WasmLinkOptions, WasmLinked, WasmObject,
};
use std::collections::BTreeSet;

pub(crate) struct BundledRuntime;

struct Pool {
    sources: OnDemandSources,
    objects: RuntimeObjects,
}

impl Pool {
    fn new(target: Target) -> Self {
        let options = CompileOptions {
            freestanding: !target.is_wasi(),
            ..Default::default()
        };
        Self {
            sources: OnDemandSources::new(target, options),
            objects: RuntimeObjects::default(),
        }
    }

    fn with<R>(target: Target, f: impl FnOnce(&Self) -> R) -> R {
        std::thread_local! {
            static RT: Pool = Pool::new(Target::Wasm32);
            static WASI: Pool = Pool::new(Target::Wasm32Wasi);
            static RT64: Pool = Pool::new(Target::Wasm64);
            static WASI64: Pool = Pool::new(Target::Wasm64Wasi);
        }
        match target {
            Target::Wasm32Wasi => WASI.with(f),
            Target::Wasm64 => RT64.with(f),
            Target::Wasm64Wasi => WASI64.with(f),
            _ => RT.with(f),
        }
    }
}

impl Runtime for BundledRuntime {
    fn select(
        &self,
        target: Target,
        defined: &mut BTreeSet<String>,
        undefined: &mut BTreeSet<String>,
        pull: &mut dyn FnMut(&Member) -> Result<Vec<String>, C5Error>,
    ) -> Result<(), C5Error> {
        Pool::with(target, |pool| {
            select(pool.sources.members()?, defined, undefined, pull)
        })
    }
}

impl LinkRuntime for BundledRuntime {
    fn object(&self, target: Target, member: &Member) -> Result<WasmObject, C5Error> {
        Pool::with(target, |pool| pool.objects.object(self, member, target))
    }
}

/// Link a slice of already-parsed [`WasmObject`]s into a standalone `.wasm` binary.
pub fn link_wasm_objects(
    objects: Vec<WasmObject>,
    options: &WasmLinkOptions,
) -> Result<WasmLinked, C5Error> {
    let items = objects
        .into_iter()
        .map(|obj| WasmLinkItem::Object(Box::new(obj)))
        .collect();
    link_wasm_items(items, options)
}

/// Link ordered objects, archives, and `--start-group`/`--end-group` groups
/// into a standalone `.wasm` binary.
pub fn link_wasm_items(
    items: Vec<WasmLinkItem>,
    options: &WasmLinkOptions,
) -> Result<WasmLinked, C5Error> {
    wasm_link::link_wasm_items(items, options, &BundledRuntime, None)
}

impl super::RuntimeSet {
    /// Link with the precompiled WASI members in this target's runtime
    /// set. A freestanding link or an external sysroot uses its usual inputs.
    pub fn link_wasm_items(
        self,
        items: Vec<WasmLinkItem>,
        options: &WasmLinkOptions,
    ) -> Result<WasmLinked, C5Error> {
        let members = self
            .pool
            .into_iter()
            .map(|(name, bytes, symbols)| wasm_link::WasmArchiveMember {
                name,
                bytes,
                symbols,
            })
            .collect();
        wasm_link::link_wasm_items(items, options, &BundledRuntime, Some(members))
    }
}
