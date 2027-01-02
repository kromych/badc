//! Sorts, and searches in what is sorted. The functions whose names end in `Context` sort the
//! positions from `a` to `b` with the `lessThan` and the `swap` of the context.
const std = @import("std");
const debug = std.debug;
const math = std.math;
const mem = std.mem;

/// Up to this length, an insertion sort takes the least time.
const run_len = 16;

/// Sorts in O(n log n), and keeps the order of equal elements. It takes at most 8 KiB, or the
/// memory of one element.
pub fn block(
    comptime T: type,
    items: []T,
    context: anytype,
    comptime lessThanFn: fn (@TypeOf(context), lhs: T, rhs: T) bool,
) void {
    if (items.len <= run_len) return insertion(T, items, context, lessThanFn);
    const cache_len = comptime blk: {
        var len: usize = 1024;
        while (len > 1 and len * @sizeOf(T) > 8192) len /= 2;
        break :blk len;
    };
    MergeSort(T, @TypeOf(context), lessThanFn, cache_len).sort(items, context);
}

/// A merge sort that copies the left side of a merge to a cache of `cache_len` elements, which is
/// a power of two. A longer left side needs elements of `items` that all differ, the keys. Both
/// sides are divided into blocks, and the blocks are put in the order of their first elements. The
/// keys move with them, so that they tell a block of the left side from one of the right. What is
/// left is to merge neighbors. Further keys, the room, change places with a block that is longer
/// than the cache.
fn MergeSort(
    comptime T: type,
    comptime Context: type,
    comptime lessThan: fn (Context, lhs: T, rhs: T) bool,
    comptime cache_len: usize,
) type {
    return struct {
        items: []T,
        context: Context,
        cache: *[cache_len]T,
        room: []T,

        const Self = @This();

        /// The elements from `start` on of the side that a merge has not used up.
        const Rest = struct { start: usize, of_right: bool };

        fn sort(items: []T, context: Context) void {
            const n = items.len;
            var i: usize = 1;
            while (i < n and !lessThan(context, items[i], items[i - 1])) i += 1;
            if (i == n) return;
            if (i == 1) {
                while (i < n and lessThan(context, items[i], items[i - 1])) i += 1;
                if (i == n) return mem.reverse(T, items);
            }

            var cache: [cache_len]T = undefined;
            var s: Self = .{ .items = items, .context = context, .cache = &cache, .room = items[0..0] };
            var block_len = cache_len;
            var keys: usize = 0;
            // A left side has at most half of the elements.
            if (n / 2 > cache_len) {
                while (block_len < n / block_len) block_len *= 2;
                const blocks = n / block_len;
                const wanted = blocks + if (block_len > cache_len) block_len else 0;
                keys = s.collectKeys(wanted);
                if (keys == wanted) {
                    s.room = items[blocks..keys];
                } else {
                    block_len = 0;
                }
            }
            s.sortRuns(keys);
            // The run at the start can be shorter than the others.
            var len: usize = run_len;
            while (len < n - keys) : (len *= 2) {
                // Few keys are enough for few blocks.
                const of_level = if (block_len > 0) block_len else @max(cache_len, 2 * len / floorPowerOfTwo(keys));
                var hi = n;
                while (hi - keys > len) {
                    const mid = hi - len;
                    const lo = mid - @min(mid - keys, len);
                    if (lessThan(context, items[mid], items[mid - 1])) {
                        if (mid - lo <= of_level) {
                            _ = s.merge(lo, mid, hi, true);
                        } else {
                            s.mergeBlocks(lo, mid, hi, of_level);
                        }
                    }
                    hi = lo;
                }
            }
            if (keys > 0) {
                pdq(T, items[0..keys], context, lessThan);
                _ = s.mergeByRotation(0, keys, n, true);
            }
        }

        fn sortRuns(s: *Self, start: usize) void {
            var end = s.items.len;
            while (end > start) {
                const first = end - @min(end - start, run_len);
                insertion(T, s.items[first..end], s.context, lessThan);
                end = first;
            }
        }

        /// Moves the first `wanted` elements that differ from each other to the start, sorted, and
        /// returns their number, which is smaller if there are not as many.
        fn collectKeys(s: *Self, wanted: usize) usize {
            const items = s.items;
            var first: usize = 0;
            var count: usize = 1;
            var i: usize = 1;
            while (i < items.len and count < wanted) : (i += 1) {
                const key = items[i];
                const at = s.countBefore(first, first + count, key, false);
                if (at < count and !lessThan(s.context, key, items[first + at])) continue;
                mem.rotate(T, items[first..i], count);
                first = i - count;
                mem.copyBackwards(T, items[first + at + 1 .. i + 1], items[first + at .. i]);
                items[first + at] = key;
                count += 1;
            }
            mem.rotate(T, items[0 .. first + count], first);
            return count;
        }

        /// The number of sorted elements from `a` to `b` that are less than `key`, with those equal
        /// to it if `or_equal`.
        fn countBefore(s: *Self, a: usize, b: usize, key: T, or_equal: bool) usize {
            var low = a;
            var high = b;
            while (low < high) {
                const mid = low + (high - low) / 2;
                const item = s.items[mid];
                if (if (or_equal) !lessThan(s.context, key, item) else lessThan(s.context, item, key)) {
                    low = mid + 1;
                } else {
                    high = mid;
                }
            }
            return low - a;
        }

        /// Merges what is sorted from `lo` to `mid` and from `mid` to `hi`. The left side is longer
        /// than `len`, the length of a block, and the right side is a multiple of it.
        fn mergeBlocks(s: *Self, lo: usize, mid: usize, hi: usize, len: usize) void {
            const items = s.items;
            const base = lo + (mid - lo) % len;
            const count = (hi - base) / len;
            const keys = items[0..count];
            const first_of_right = keys[(mid - base) / len];
            for (0..count - 1) |i| {
                var least = i;
                for (i + 1..count) |j| {
                    const a = &items[base + least * len];
                    const b = &items[base + j * len];
                    if (lessThan(s.context, b.*, a.*) or
                        (!lessThan(s.context, a.*, b.*) and lessThan(s.context, keys[j], keys[least]))) least = j;
                }
                if (least == i) continue;
                mem.swap(T, &keys[i], &keys[least]);
                for (items[base + i * len ..][0..len], items[base + least * len ..][0..len]) |*a, *b| mem.swap(T, a, b);
            }
            var start = base;
            var of_left = lessThan(s.context, keys[0], first_of_right);
            for (1..count) |i| {
                const next = base + i * len;
                const next_of_left = lessThan(s.context, keys[i], first_of_right);
                if (next_of_left == of_left) {
                    start = next;
                    continue;
                }
                const rest = s.merge(start, next, next + len, of_left);
                start = rest.start;
                if (rest.of_right) of_left = next_of_left;
            }
            pdq(T, keys, s.context, lessThan);
            if (base > lo) _ = s.merge(lo, base, hi, true);
        }

        /// Merges what is sorted from `lo` to `mid` and from `mid` to `hi` until one side is used
        /// up. Of equal elements, those of the left side come first if `left_first`.
        fn merge(s: *Self, lo: usize, mid: usize, hi: usize, left_first: bool) Rest {
            const len = mid - lo;
            if (len <= cache_len) return s.mergeThrough(false, s.cache[0..len], lo, hi, left_first);
            if (len <= s.room.len) return s.mergeThrough(true, s.room[0..len], lo, hi, left_first);
            return s.mergeByRotation(lo, mid, hi, left_first);
        }

        /// The left side goes to `store`, and with `exchange` what is there has to be kept.
        fn mergeThrough(s: *Self, comptime exchange: bool, store: []T, lo: usize, hi: usize, left_first: bool) Rest {
            const items = s.items;
            const move = struct {
                inline fn move(to: *T, from: *T) void {
                    if (exchange) mem.swap(T, to, from) else to.* = from.*;
                }
            }.move;
            for (store, items[lo..][0..store.len]) |*to, *from| move(to, from);
            var left: usize = 0;
            var right = lo + store.len;
            var out = lo;
            while (left < store.len and right < hi) : (out += 1) {
                const a = &store[left];
                const b = &items[right];
                if (if (left_first) lessThan(s.context, b.*, a.*) else !lessThan(s.context, a.*, b.*)) {
                    move(&items[out], b);
                    right += 1;
                } else {
                    move(&items[out], a);
                    left += 1;
                }
            }
            if (left == store.len) return .{ .start = right, .of_right = true };
            for (items[out..hi], store[left..]) |*to, *from| move(to, from);
            return .{ .start = out, .of_right = false };
        }

        /// The time grows with the length of the left side times the number of different elements.
        fn mergeByRotation(s: *Self, start: usize, middle: usize, hi: usize, left_first: bool) Rest {
            const items = s.items;
            var lo = start;
            var mid = middle;
            while (mid < hi) {
                lo += s.countBefore(lo, mid, items[mid], left_first);
                if (lo == mid) return .{ .start = mid, .of_right = true };
                const n = 1 + s.countBefore(mid + 1, hi, items[lo], !left_first);
                mem.rotate(T, items[lo .. mid + n], mid - lo);
                lo += n;
                mid += n;
            }
            return .{ .start = lo, .of_right = false };
        }
    };
}

fn floorPowerOfTwo(n: usize) usize {
    return @as(usize, 1) << math.log2_int(usize, n);
}

fn Positions(comptime T: type, comptime Context: type, comptime lessThanFn: fn (Context, lhs: T, rhs: T) bool) type {
    return struct {
        items: []T,
        context: Context,

        pub fn lessThan(s: @This(), a: usize, b: usize) bool {
            return lessThanFn(s.context, s.items[a], s.items[b]);
        }

        pub fn swap(s: @This(), a: usize, b: usize) void {
            mem.swap(T, &s.items[a], &s.items[b]);
        }
    };
}

/// Sorts in O(n log n), and in O(n) what is sorted already, in either direction. It does not keep
/// the order of equal elements.
pub fn pdq(
    comptime T: type,
    items: []T,
    context: anytype,
    comptime lessThanFn: fn (context: @TypeOf(context), lhs: T, rhs: T) bool,
) void {
    const positions: Positions(T, @TypeOf(context), lessThanFn) = .{ .items = items, .context = context };
    pdqContext(0, items.len, positions);
}

/// A quicksort that goes on with a heap sort after too many uneven partitions.
pub fn pdqContext(a: usize, b: usize, context: anytype) void {
    debug.assert(a <= b);
    quick(a, b, context, if (b > a) math.log2_int(usize, b - a) else 0, true);
}

/// Without `is_first`, no element from `first` on is less than the one before it.
fn quick(first: usize, last: usize, context: anytype, uneven_allowed: usize, is_first: bool) void {
    var a = first;
    var b = last;
    var allowed = uneven_allowed;
    var leftmost = is_first;
    while (b - a > run_len) {
        const len = b - a;
        pivotToStart(a, b, context);
        if (!leftmost and !context.lessThan(a - 1, a)) {
            a = skipEqual(a, b, context);
            continue;
        }
        const pivot, const in_order = partition(a, b, context);
        const left = pivot - a;
        const right = b - pivot - 1;
        if (@min(left, right) < len / 8) {
            if (allowed == 0) return heapContext(a, b, context);
            allowed -= 1;
            scatter(a, pivot, context);
            scatter(pivot + 1, b, context);
        } else if (in_order and insertFew(a, pivot, context) and insertFew(pivot + 1, b, context)) {
            return;
        }
        // The recursion for the shorter part has at most log2(n) levels.
        if (left < right) {
            quick(a, pivot, context, allowed, leftmost);
            a = pivot + 1;
            leftmost = false;
        } else {
            quick(pivot + 1, b, context, allowed, false);
            b = pivot;
        }
    }
    insertionContext(a, b, context);
}

fn pivotToStart(a: usize, b: usize, context: anytype) void {
    const mid = a + (b - a) / 2;
    if (b - a <= 128) return medianToSecond(mid, a, b - 1, context);
    medianToSecond(a, mid, b - 1, context);
    medianToSecond(a + 1, mid - 1, b - 2, context);
    medianToSecond(a + 2, mid + 1, b - 3, context);
    medianToSecond(mid - 1, mid, mid + 1, context);
    context.swap(a, mid);
}

fn medianToSecond(x: usize, y: usize, z: usize, context: anytype) void {
    if (context.lessThan(y, x)) context.swap(x, y);
    if (!context.lessThan(z, y)) return;
    context.swap(y, z);
    if (context.lessThan(y, x)) context.swap(x, y);
}

/// Puts what is less than the element at `a` before it, and the others after it. Returns its new
/// position, and whether the others were on their sides already.
fn partition(a: usize, b: usize, context: anytype) struct { usize, bool } {
    var i = a + 1;
    var j = b - 1;
    var in_order = true;
    while (true) : (in_order = false) {
        while (i <= j and context.lessThan(i, a)) i += 1;
        while (i <= j and !context.lessThan(j, a)) j -= 1;
        if (i > j) break;
        context.swap(i, j);
        i += 1;
        j -= 1;
    }
    context.swap(a, j);
    return .{ j, in_order };
}

/// No element is less than the one at `a`. Puts those equal to it first, and returns the position
/// after them.
fn skipEqual(a: usize, b: usize, context: anytype) usize {
    var i = a + 1;
    var j = b - 1;
    while (true) {
        while (i <= j and !context.lessThan(a, i)) i += 1;
        while (i <= j and context.lessThan(a, j)) j -= 1;
        if (i > j) return i;
        context.swap(i, j);
        i += 1;
        j -= 1;
    }
}

/// Swaps some elements, since the pattern that gave an uneven partition can repeat in its parts.
fn scatter(a: usize, b: usize, context: anytype) void {
    const quarter = (b - a) / 4;
    if (quarter < 4) return;
    for (0..3) |i| {
        context.swap(a + i, a + quarter + i);
        context.swap(b - 1 - i, b - 1 - quarter - i);
    }
}

/// An insertion sort that gives up when it has to move more than a few elements.
fn insertFew(a: usize, b: usize, context: anytype) bool {
    var moved: usize = 0;
    var i = a + 1;
    while (i < b) : (i += 1) {
        moved += insertOne(a, i, context);
        if (moved > 8) return false;
    }
    return true;
}

/// Moves the element at `i` to its place in the sorted ones from `a` to `i`.
fn insertOne(a: usize, i: usize, context: anytype) usize {
    var j = i;
    while (j > a and context.lessThan(j, j - 1)) : (j -= 1) context.swap(j, j - 1);
    return i - j;
}

/// Sorts in O(n log n) without regard to the order of equal elements.
pub fn heap(
    comptime T: type,
    items: []T,
    context: anytype,
    comptime lessThanFn: fn (@TypeOf(context), lhs: T, rhs: T) bool,
) void {
    const positions: Positions(T, @TypeOf(context), lessThanFn) = .{ .items = items, .context = context };
    heapContext(0, items.len, positions);
}

pub fn heapContext(a: usize, b: usize, context: anytype) void {
    debug.assert(a <= b);
    var i = (b - a) / 2;
    while (i > 0) {
        i -= 1;
        siftDown(a, i, b - a, context);
    }
    var len = b - a;
    while (len > 1) {
        len -= 1;
        context.swap(a, a + len);
        siftDown(a, 0, len, context);
    }
}

/// Moves the element `start` of the heap at `a` down to where neither child is greater.
fn siftDown(a: usize, start: usize, len: usize, context: anytype) void {
    var i = start;
    while (i < len / 2) {
        var child = 2 * i + 1;
        if (child + 1 < len and context.lessThan(a + child, a + child + 1)) child += 1;
        if (!context.lessThan(a + i, a + child)) return;
        context.swap(a + i, a + child);
        i = child;
    }
}

/// Sorts in O(n^2), and in O(n) if few elements are out of place. It keeps the order of equal ones.
pub fn insertion(
    comptime T: type,
    items: []T,
    context: anytype,
    comptime lessThanFn: fn (@TypeOf(context), lhs: T, rhs: T) bool,
) void {
    var i: usize = 1;
    while (i < items.len) : (i += 1) {
        const item = items[i];
        var j = i;
        while (j > 0 and lessThanFn(context, item, items[j - 1])) : (j -= 1) items[j] = items[j - 1];
        items[j] = item;
    }
}

pub fn insertionContext(a: usize, b: usize, context: anytype) void {
    debug.assert(a <= b);
    var i = a + 1;
    while (i < b) : (i += 1) _ = insertOne(a, i, context);
}

/// The `lessThan` of a sort from the least to the greatest: `sort(u8, items, {}, asc(u8))`.
pub fn asc(comptime T: type) fn (void, T, T) bool {
    return struct {
        fn lessThan(_: void, a: T, b: T) bool {
            return a < b;
        }
    }.lessThan;
}

/// The `lessThan` of a sort from the greatest to the least.
pub fn desc(comptime T: type) fn (void, T, T) bool {
    return struct {
        fn lessThan(_: void, a: T, b: T) bool {
            return a > b;
        }
    }.lessThan;
}

pub fn isSorted(
    comptime T: type,
    items: []const T,
    context: anytype,
    comptime lessThan: fn (context: @TypeOf(context), lhs: T, rhs: T) bool,
) bool {
    var i: usize = 1;
    while (i < items.len) : (i += 1) {
        if (lessThan(context, items[i], items[i - 1])) return false;
    }
    return true;
}

/// The position of an element of the sorted `items` for which `compareFn` gives `.eq`. It gives
/// the order of `context` relative to the element.
pub fn binarySearch(
    comptime T: type,
    items: []const T,
    context: anytype,
    comptime compareFn: fn (@TypeOf(context), T) math.Order,
) ?usize {
    var low: usize = 0;
    var high = items.len;
    while (low < high) {
        const mid = low + (high - low) / 2;
        switch (compareFn(context, items[mid])) {
            .eq => return mid,
            .gt => low = mid + 1,
            .lt => high = mid,
        }
    }
    return null;
}

/// The position of the first element of the sorted `items` that is not less than `context`.
pub fn lowerBound(
    comptime T: type,
    items: []const T,
    context: anytype,
    comptime compareFn: fn (@TypeOf(context), T) math.Order,
) usize {
    return partitionPoint(T, items, context, struct {
        fn isLess(c: @TypeOf(context), item: T) bool {
            return compareFn(c, item) == .gt;
        }
    }.isLess);
}

/// The position of the first element of the sorted `items` that is greater than `context`.
pub fn upperBound(
    comptime T: type,
    items: []const T,
    context: anytype,
    comptime compareFn: fn (@TypeOf(context), T) math.Order,
) usize {
    return partitionPoint(T, items, context, struct {
        fn isNotGreater(c: @TypeOf(context), item: T) bool {
            return compareFn(c, item) != .lt;
        }
    }.isNotGreater);
}

/// The position of the first element for which `predicate` is false. It is true for all before, and
/// false for all after.
pub fn partitionPoint(
    comptime T: type,
    items: []const T,
    context: anytype,
    comptime predicate: fn (@TypeOf(context), T) bool,
) usize {
    var low: usize = 0;
    var high = items.len;
    while (low < high) {
        const mid = low + (high - low) / 2;
        if (predicate(context, items[mid])) low = mid + 1 else high = mid;
    }
    return low;
}

/// The positions of `lowerBound` and `upperBound`.
pub fn equalRange(
    comptime T: type,
    items: []const T,
    context: anytype,
    comptime compareFn: fn (@TypeOf(context), T) math.Order,
) struct { usize, usize } {
    const low = lowerBound(T, items, context, compareFn);
    return .{ low, low + upperBound(T, items[low..], context, compareFn) };
}

/// The position of the first of the least elements.
pub fn argMin(
    comptime T: type,
    items: []const T,
    context: anytype,
    comptime lessThan: fn (@TypeOf(context), lhs: T, rhs: T) bool,
) ?usize {
    if (items.len == 0) return null;
    var least: usize = 0;
    for (items[1..], 1..) |item, i| {
        if (lessThan(context, item, items[least])) least = i;
    }
    return least;
}

pub fn min(
    comptime T: type,
    items: []const T,
    context: anytype,
    comptime lessThan: fn (context: @TypeOf(context), lhs: T, rhs: T) bool,
) ?T {
    return items[argMin(T, items, context, lessThan) orelse return null];
}

/// The position of the first of the greatest elements.
pub fn argMax(
    comptime T: type,
    items: []const T,
    context: anytype,
    comptime lessThan: fn (context: @TypeOf(context), lhs: T, rhs: T) bool,
) ?usize {
    if (items.len == 0) return null;
    var greatest: usize = 0;
    for (items[1..], 1..) |item, i| {
        if (lessThan(context, items[greatest], item)) greatest = i;
    }
    return greatest;
}

pub fn max(
    comptime T: type,
    items: []const T,
    context: anytype,
    comptime lessThan: fn (context: @TypeOf(context), lhs: T, rhs: T) bool,
) ?T {
    return items[argMax(T, items, context, lessThan) orelse return null];
}
