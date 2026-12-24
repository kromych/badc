pub const time = struct {
    pub const ns_per_us: u64 = 1000;
    pub const ns_per_ms: u64 = 1000 * ns_per_us;
    pub const ns_per_s: u64 = 1000 * ns_per_ms;
    pub const us_per_ms: u64 = 1000;
    pub const us_per_s: u64 = 1000 * us_per_ms;
    pub const ms_per_s: u64 = 1000;
    pub const s_per_min: u64 = 60;
    pub const s_per_hour: u64 = 60 * s_per_min;
    pub const s_per_day: u64 = 24 * s_per_hour;
    pub const s_per_week: u64 = 7 * s_per_day;
    pub const ms_per_min: u64 = s_per_min * ms_per_s;
    pub const ms_per_hour: u64 = s_per_hour * ms_per_s;
    pub const ms_per_day: u64 = s_per_day * ms_per_s;
    pub const ms_per_week: u64 = s_per_week * ms_per_s;
    pub const us_per_min: u64 = s_per_min * us_per_s;
    pub const us_per_hour: u64 = s_per_hour * us_per_s;
    pub const us_per_day: u64 = s_per_day * us_per_s;
    pub const ns_per_min: u64 = s_per_min * ns_per_s;
    pub const ns_per_hour: u64 = s_per_hour * ns_per_s;
    pub const ns_per_day: u64 = s_per_day * ns_per_s;

    pub const epoch = struct {
        pub const epoch_year: u16 = 1970;
        pub const secs_per_min: u32 = 60;
        pub const secs_per_hour: u32 = 3600;
        pub const secs_per_day: u32 = 86400;

        pub const Month = enum(u4) {
            jan = 1,
            feb = 2,
            mar = 3,
            apr = 4,
            may = 5,
            jun = 6,
            jul = 7,
            aug = 8,
            sep = 9,
            oct = 10,
            nov = 11,
            dec = 12,

            pub fn numeric(self: Month) u4 {
                return @intFromEnum(self);
            }
        };

        pub fn isLeapYear(year: u16) bool {
            return (year % 4 == 0 and year % 100 != 0) or (year % 400 == 0);
        }

        pub fn getDaysInYear(year: u16) u9 {
            return if (isLeapYear(year)) 366 else 365;
        }

        pub fn getDaysInMonth(year: u16, month: Month) u5 {
            return switch (month) {
                .jan, .mar, .may, .jul, .aug, .oct, .dec => 31,
                .apr, .jun, .sep, .nov => 30,
                .feb => if (isLeapYear(year)) 29 else 28,
            };
        }
    };

    pub fn timestamp() i64 {
        return c.time(null);
    }

    pub fn milliTimestamp() i64 {
        return c.time(null) * 1000;
    }

    pub fn microTimestamp() i64 {
        return c.time(null) * 1000000;
    }

    pub fn nanoTimestamp() i128 {
        return @as(i128, c.time(null)) * 1000000000;
    }
};
