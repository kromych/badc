const builtin = @import("builtin");
pub const Os = struct {
    pub const Tag = builtin.OsTag;
};
pub const Cpu = struct {
    pub const Arch = builtin.CpuArch;
    pub const Feature = struct {
        pub const Set = builtin.CpuFeatureSet;
    };
};
pub const x86 = FeatureSetFns(builtin.X86Feature);
pub const aarch64 = FeatureSetFns(builtin.Aarch64Feature);

/// `std.Target.<arch>`'s `Feature` and its set functions.
fn FeatureSetFns(comptime F: type) type {
    return struct {
        pub const Feature = F;

        pub fn featureSet(features: []const F) Cpu.Feature.Set {
            var x: Cpu.Feature.Set = .empty;
            for (features) |feature| x.addFeature(@intFromEnum(feature));
            return x;
        }
        pub fn featureSetHas(set: Cpu.Feature.Set, feature: F) bool {
            return set.isEnabled(@intFromEnum(feature));
        }
        pub fn featureSetHasAny(set: Cpu.Feature.Set, features: anytype) bool {
            inline for (features) |feature| {
                if (set.isEnabled(@intFromEnum(@as(F, feature)))) return true;
            }
            return false;
        }
        pub fn featureSetHasAll(set: Cpu.Feature.Set, features: anytype) bool {
            inline for (features) |feature| {
                if (!set.isEnabled(@intFromEnum(@as(F, feature)))) return false;
            }
            return true;
        }
    };
}
