
vectorize_elementwise.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	add	x2, x0, #0x0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1

<larger_f64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x6, x3, #3
               	mov	x4, #0x0                // =0
               	ldr	q0, [x2, x4]
               	add	x5, x1, x4
               	ldr	q1, [x5]
               	fcmgt	v2.2d, v0.2d, v1.2d
               	bsl	v2.16b, v0.16b, v1.16b
               	str	q2, [x5]
               	add	x4, x4, #0x10
               	cmp	x4, x6
               	b.ne	<addr>
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	d0, [x2, x3, lsl #3]
               	ldr	d1, [x1, x3, lsl #3]
               	fcmpe	d0, d1
               	fcsel	d0, d0, d1, gt
               	str	d0, [x1, x3, lsl #3]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<larger_f64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	d0, [x2, x3, lsl #3]
               	ldr	d1, [x1, x3, lsl #3]
               	fcmpe	d0, d1
               	fcsel	d0, d0, d1, gt
               	str	d0, [x1, x3, lsl #3]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<smaller_f64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x6, x3, #3
               	mov	x4, #0x0                // =0
               	ldr	q0, [x2, x4]
               	add	x5, x1, x4
               	ldr	q1, [x5]
               	fcmgt	v2.2d, v1.2d, v0.2d
               	bsl	v2.16b, v0.16b, v1.16b
               	str	q2, [x5]
               	add	x4, x4, #0x10
               	cmp	x4, x6
               	b.ne	<addr>
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	d0, [x2, x3, lsl #3]
               	ldr	d1, [x1, x3, lsl #3]
               	fcmpe	d0, d1
               	fcsel	d0, d0, d1, mi
               	str	d0, [x1, x3, lsl #3]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<smaller_f64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	d0, [x2, x3, lsl #3]
               	ldr	d1, [x1, x3, lsl #3]
               	fcmpe	d0, d1
               	fcsel	d0, d0, d1, mi
               	str	d0, [x1, x3, lsl #3]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<other_f64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x6, x3, #3
               	mov	x4, #0x0                // =0
               	ldr	q0, [x2, x4]
               	add	x5, x1, x4
               	ldr	q1, [x5]
               	fcmgt	v2.2d, v0.2d, v1.2d
               	bsl	v2.16b, v1.16b, v0.16b
               	str	q2, [x5]
               	add	x4, x4, #0x10
               	cmp	x4, x6
               	b.ne	<addr>
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	d0, [x2, x3, lsl #3]
               	ldr	d1, [x1, x3, lsl #3]
               	fcmpe	d0, d1
               	fcsel	d0, d1, d0, gt
               	str	d0, [x1, x3, lsl #3]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<other_f64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	d0, [x2, x3, lsl #3]
               	ldr	d1, [x1, x3, lsl #3]
               	fcmpe	d0, d1
               	fcsel	d0, d1, d0, gt
               	str	d0, [x1, x3, lsl #3]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<at_least_f64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x6, x3, #3
               	mov	x4, #0x0                // =0
               	ldr	q0, [x2, x4]
               	add	x5, x1, x4
               	ldr	q1, [x5]
               	fcmge	v2.2d, v0.2d, v1.2d
               	bsl	v2.16b, v0.16b, v1.16b
               	str	q2, [x5]
               	add	x4, x4, #0x10
               	cmp	x4, x6
               	b.ne	<addr>
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	d0, [x2, x3, lsl #3]
               	ldr	d1, [x1, x3, lsl #3]
               	fcmpe	d0, d1
               	fcsel	d0, d0, d1, ge
               	str	d0, [x1, x3, lsl #3]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<at_least_f64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	d0, [x2, x3, lsl #3]
               	ldr	d1, [x1, x3, lsl #3]
               	fcmpe	d0, d1
               	fcsel	d0, d0, d1, ge
               	str	d0, [x1, x3, lsl #3]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<not_above_f64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x6, x3, #3
               	mov	x4, #0x0                // =0
               	ldr	q0, [x2, x4]
               	add	x5, x1, x4
               	ldr	q1, [x5]
               	fcmgt	v2.2d, v0.2d, v1.2d
               	bsl	v2.16b, v1.16b, v0.16b
               	str	q2, [x5]
               	add	x4, x4, #0x10
               	cmp	x4, x6
               	b.ne	<addr>
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	d0, [x2, x3, lsl #3]
               	ldr	d1, [x1, x3, lsl #3]
               	fcmpe	d0, d1
               	fcsel	d0, d1, d0, gt
               	str	d0, [x1, x3, lsl #3]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<not_above_f64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	d0, [x2, x3, lsl #3]
               	ldr	d1, [x1, x3, lsl #3]
               	fcmpe	d0, d1
               	fcsel	d0, d1, d0, gt
               	str	d0, [x1, x3, lsl #3]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<not_below_f64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x6, x3, #3
               	mov	x4, #0x0                // =0
               	ldr	q0, [x2, x4]
               	add	x5, x1, x4
               	ldr	q1, [x5]
               	fcmge	v2.2d, v1.2d, v0.2d
               	bsl	v2.16b, v1.16b, v0.16b
               	str	q2, [x5]
               	add	x4, x4, #0x10
               	cmp	x4, x6
               	b.ne	<addr>
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	d0, [x2, x3, lsl #3]
               	ldr	d1, [x1, x3, lsl #3]
               	fcmpe	d0, d1
               	fcsel	d0, d1, d0, ls
               	str	d0, [x1, x3, lsl #3]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<not_below_f64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	d0, [x2, x3, lsl #3]
               	ldr	d1, [x1, x3, lsl #3]
               	fcmpe	d0, d1
               	fcsel	d0, d1, d0, ls
               	str	d0, [x1, x3, lsl #3]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<equal_f64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x6, x3, #3
               	mov	x4, #0x0                // =0
               	dup	v3.2d, v0.d[0]
               	add	x5, x1, x4
               	ldr	q1, [x5]
               	ldr	q2, [x2, x4]
               	fcmeq	v2.2d, v2.2d, v1.2d
               	bsl	v2.16b, v3.16b, v1.16b
               	str	q2, [x5]
               	add	x4, x4, #0x10
               	cmp	x4, x6
               	b.ne	<addr>
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	d1, [x1, x3, lsl #3]
               	ldr	d2, [x2, x3, lsl #3]
               	fcmp	d2, d1
               	fcsel	d1, d0, d1, eq
               	str	d1, [x1, x3, lsl #3]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<equal_f64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	d1, [x1, x3, lsl #3]
               	ldr	d2, [x2, x3, lsl #3]
               	fcmp	d2, d1
               	fcsel	d1, d0, d1, eq
               	str	d1, [x1, x3, lsl #3]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<larger_f32>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x6, x3, #2
               	mov	x4, #0x0                // =0
               	ldr	q0, [x2, x4]
               	add	x5, x1, x4
               	ldr	q1, [x5]
               	fcmgt	v2.4s, v0.4s, v1.4s
               	bsl	v2.16b, v0.16b, v1.16b
               	str	q2, [x5]
               	add	x4, x4, #0x10
               	cmp	x4, x6
               	b.ne	<addr>
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	s0, [x2, x3, lsl #2]
               	ldr	s1, [x1, x3, lsl #2]
               	fcmpe	s0, s1
               	fcsel	s0, s0, s1, gt
               	str	s0, [x1, x3, lsl #2]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<larger_f32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	s0, [x2, x3, lsl #2]
               	ldr	s1, [x1, x3, lsl #2]
               	fcmpe	s0, s1
               	fcsel	s0, s0, s1, gt
               	str	s0, [x1, x3, lsl #2]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<clamped_f32>:
               	mov	x3, #0x0                // =0
               	movi	d2, #0000000000000000
               	b	<addr>
               	str	s1, [x1, x3, lsl #2]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	s1, [x2, x3, lsl #2]
               	fcmpe	s1, s2
               	b.pl	<addr>
               	movi	d1, #0000000000000000
               	b	<addr>
               	fcmpe	s1, s0
               	fcsel	s1, s0, s1, gt
               	b	<addr>
               	ret

<clamped_f32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	movi	d2, #0000000000000000
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	str	s1, [x1, x3, lsl #2]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	s1, [x2, x3, lsl #2]
               	fcmpe	s1, s2
               	b.pl	<addr>
               	movi	d1, #0000000000000000
               	b	<addr>
               	fcmpe	s1, s0
               	fcsel	s1, s0, s1, gt
               	b	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<larger_i32>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x6, x3, #2
               	mov	x4, #0x0                // =0
               	ldr	q0, [x2, x4]
               	add	x5, x1, x4
               	ldr	q1, [x5]
               	smax	v0.4s, v0.4s, v1.4s
               	str	q0, [x5]
               	add	x4, x4, #0x10
               	cmp	x4, x6
               	b.ne	<addr>
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsw	x4, [x2, x3, lsl #2]
               	ldrsw	x5, [x1, x3, lsl #2]
               	cmp	w4, w5
               	csel	x4, x4, x5, gt
               	str	w4, [x1, x3, lsl #2]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<larger_i32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsw	x4, [x2, x3, lsl #2]
               	ldrsw	x5, [x1, x3, lsl #2]
               	cmp	w4, w5
               	csel	x4, x4, x5, gt
               	str	w4, [x1, x3, lsl #2]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<larger_u32>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x6, x3, #2
               	mov	x4, #0x0                // =0
               	add	x5, x1, x4
               	ldr	q0, [x5]
               	ldr	q1, [x2, x4]
               	umax	v0.4s, v0.4s, v1.4s
               	str	q0, [x5]
               	add	x4, x4, #0x10
               	cmp	x4, x6
               	b.ne	<addr>
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	w4, [x1, x3, lsl #2]
               	ldr	w5, [x2, x3, lsl #2]
               	cmp	w4, w5
               	csel	x4, x4, x5, hi
               	str	w4, [x1, x3, lsl #2]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<larger_u32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	w4, [x1, x3, lsl #2]
               	ldr	w5, [x2, x3, lsl #2]
               	cmp	w4, w5
               	csel	x4, x4, x5, hi
               	str	w4, [x1, x3, lsl #2]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<smaller_i16>:
               	sxtw	x0, w0
               	sxth	x3, w3
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x10
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff8
               	lsl	x6, x3, #1
               	mov	x4, #0x0                // =0
               	ldr	q0, [x2, x4]
               	add	x5, x1, x4
               	ldr	q1, [x5]
               	smin	v0.8h, v0.8h, v1.8h
               	str	q0, [x5]
               	add	x4, x4, #0x10
               	cmp	x4, x6
               	b.ne	<addr>
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsh	x4, [x2, x3, lsl #1]
               	ldrsh	x5, [x1, x3, lsl #1]
               	cmp	w4, w5
               	csel	x4, x5, x4, ge
               	strh	w4, [x1, x3, lsl #1]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<smaller_i16_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxth	x3, w3
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsh	x4, [x2, x3, lsl #1]
               	ldrsh	x5, [x1, x3, lsl #1]
               	cmp	w4, w5
               	csel	x4, x5, x4, ge
               	strh	w4, [x1, x3, lsl #1]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<smaller_u8>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x20
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff0
               	mov	x4, #0x0                // =0
               	movi	v0.16b, #0xc8
               	ldr	q1, [x2, x4]
               	umin	v1.16b, v1.16b, v0.16b
               	str	q1, [x1, x4]
               	add	x4, x4, #0x10
               	cmp	x4, x3
               	b.ne	<addr>
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrb	w4, [x2, x3]
               	cmp	w4, #0xc8
               	mov	x16, #0xc8              // =200
               	csel	x4, x16, x4, gt
               	strb	w4, [x1, x3]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<smaller_u8_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrb	w4, [x2, x3]
               	cmp	w4, #0xc8
               	mov	x16, #0xc8              // =200
               	csel	x4, x16, x4, gt
               	strb	w4, [x1, x3]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<larger_i64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x6, x3, #3
               	mov	x4, #0x0                // =0
               	ldr	q0, [x2, x4]
               	add	x5, x1, x4
               	ldr	q1, [x5]
               	cmgt	v2.2d, v0.2d, v1.2d
               	bsl	v2.16b, v0.16b, v1.16b
               	str	q2, [x5]
               	add	x4, x4, #0x10
               	cmp	x4, x6
               	b.ne	<addr>
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	x4, [x2, x3, lsl #3]
               	ldr	x5, [x1, x3, lsl #3]
               	cmp	x4, x5
               	csel	x4, x4, x5, gt
               	str	x4, [x1, x3, lsl #3]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<larger_i64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	x4, [x2, x3, lsl #3]
               	ldr	x5, [x1, x3, lsl #3]
               	cmp	x4, x5
               	csel	x4, x4, x5, gt
               	str	x4, [x1, x3, lsl #3]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<f32_of_i32>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	ldr	q0, [x2, x4]
               	scvtf	v0.4s, v0.4s
               	str	q0, [x1, x4]
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsw	x4, [x2, x3, lsl #2]
               	scvtf	s0, x4
               	str	s0, [x1, x3, lsl #2]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<f32_of_i32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsw	x4, [x2, x3, lsl #2]
               	scvtf	s0, x4
               	str	s0, [x1, x3, lsl #2]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<f32_of_u32>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	ldr	q0, [x2, x4]
               	ucvtf	v0.4s, v0.4s
               	str	q0, [x1, x4]
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	w4, [x2, x3, lsl #2]
               	scvtf	s0, x4
               	str	s0, [x1, x3, lsl #2]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<f32_of_u32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	w4, [x2, x3, lsl #2]
               	scvtf	s0, x4
               	str	s0, [x1, x3, lsl #2]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<f64_of_i64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	ldr	q0, [x2, x4]
               	scvtf	v0.2d, v0.2d
               	str	q0, [x1, x4]
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	x4, [x2, x3, lsl #3]
               	scvtf	d0, x4
               	str	d0, [x1, x3, lsl #3]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<f64_of_i64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	x4, [x2, x3, lsl #3]
               	scvtf	d0, x4
               	str	d0, [x1, x3, lsl #3]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<f64_of_u64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	ldr	q0, [x2, x4]
               	ucvtf	v0.2d, v0.2d
               	str	q0, [x1, x4]
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	x4, [x2, x3, lsl #3]
               	ucvtf	d0, x4
               	str	d0, [x1, x3, lsl #3]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<f64_of_u64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	x4, [x2, x3, lsl #3]
               	ucvtf	d0, x4
               	str	d0, [x1, x3, lsl #3]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<i64_of_f64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	fmov	d1, #2.00000000
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	fmov	d0, #2.00000000
               	dup	v0.2d, v0.d[0]
               	ldr	q2, [x2, x4]
               	fdiv	v2.2d, v2.2d, v0.2d
               	fcvtzs	v2.2d, v2.2d
               	str	q2, [x1, x4]
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	d0, [x2, x3, lsl #3]
               	fdiv	d0, d0, d1
               	fcvtzs	x4, d0
               	str	x4, [x1, x3, lsl #3]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<i64_of_f64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	fmov	d0, #2.00000000
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	d1, [x2, x3, lsl #3]
               	fdiv	d1, d1, d0
               	fcvtzs	x4, d1
               	str	x4, [x1, x3, lsl #3]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<scaled_i32>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	fmov	s2, #0.50000000
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	dup	v1.4s, v0.s[0]
               	fmov	s3, #0.50000000
               	ldr	q4, [x2, x4]
               	scvtf	v4.4s, v4.4s
               	mov	v5.16b, v1.16b
               	fmla	v5.4s, v4.4s, v3.s[0]
               	str	q5, [x1, x4]
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsw	x4, [x2, x3, lsl #2]
               	scvtf	s1, x4
               	fmadd	s1, s1, s2, s0
               	str	s1, [x1, x3, lsl #2]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<scaled_i32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	fmov	s1, #0.50000000
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsw	x4, [x2, x3, lsl #2]
               	scvtf	s2, x4
               	fmadd	s2, s2, s1, s0
               	str	s2, [x1, x3, lsl #2]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<i32_of_f32>:
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	s0, [x2, x3, lsl #2]
               	fcvtzs	x4, s0
               	str	w4, [x1, x3, lsl #2]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<i32_of_f32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	s0, [x2, x3, lsl #2]
               	fcvtzs	x4, s0
               	str	w4, [x1, x3, lsl #2]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<u32_of_f32>:
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	s0, [x2, x3, lsl #2]
               	fcvtzs	x4, s0
               	str	w4, [x1, x3, lsl #2]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<u32_of_f32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	s0, [x2, x3, lsl #2]
               	fcvtzs	x4, s0
               	str	w4, [x1, x3, lsl #2]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<root_f64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	ldr	q0, [x2, x4]
               	fsqrt	v0.2d, v0.2d
               	str	q0, [x1, x4]
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	d0, [x2, x3, lsl #3]
               	fsqrt	d0, d0
               	str	d0, [x1, x3, lsl #3]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<root_f64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	d0, [x2, x3, lsl #3]
               	fsqrt	d0, d0
               	str	d0, [x1, x3, lsl #3]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<root_f32>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	ldr	q0, [x2, x4]
               	fsqrt	v0.4s, v0.4s
               	str	q0, [x1, x4]
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	s0, [x2, x3, lsl #2]
               	fsqrt	s0, s0
               	str	s0, [x1, x3, lsl #2]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<root_f32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	s0, [x2, x3, lsl #2]
               	fsqrt	s0, s0
               	str	s0, [x1, x3, lsl #2]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<size_f64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	ldr	q0, [x2, x4]
               	fabs	v0.2d, v0.2d
               	str	q0, [x1, x4]
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	d0, [x2, x3, lsl #3]
               	fabs	d0, d0
               	str	d0, [x1, x3, lsl #3]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<size_f64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	d0, [x2, x3, lsl #3]
               	fabs	d0, d0
               	str	d0, [x1, x3, lsl #3]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<size_f32>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	ldr	q0, [x2, x4]
               	fabs	v0.4s, v0.4s
               	str	q0, [x1, x4]
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	s0, [x2, x3, lsl #2]
               	fabs	s0, s0
               	str	s0, [x1, x3, lsl #2]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<size_f32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	s0, [x2, x3, lsl #2]
               	fabs	s0, s0
               	str	s0, [x1, x3, lsl #2]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<length_f64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x6, x3, #3
               	mov	x4, #0x0                // =0
               	ldr	q0, [x2, x4]
               	add	x5, x1, x4
               	ldr	q1, [x5]
               	fmul	v1.2d, v1.2d, v1.2d
               	fmla	v1.2d, v0.2d, v0.2d
               	fsqrt	v0.2d, v1.2d
               	str	q0, [x5]
               	add	x4, x4, #0x10
               	cmp	x4, x6
               	b.ne	<addr>
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	d0, [x2, x3, lsl #3]
               	ldr	d1, [x1, x3, lsl #3]
               	fmul	d1, d1, d1
               	fmadd	d0, d0, d0, d1
               	fsqrt	d0, d0
               	str	d0, [x1, x3, lsl #3]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<length_f64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	d0, [x2, x3, lsl #3]
               	ldr	d1, [x1, x3, lsl #3]
               	fmul	d1, d1, d1
               	fmadd	d0, d0, d0, d1
               	fsqrt	d0, d0
               	str	d0, [x1, x3, lsl #3]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<negated_f64>:
               	sxtw	x0, w0
               	mov	x5, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x6, x3, #3
               	mov	x4, #0x0                // =0
               	movi	v2.2d, #0000000000000000
               	ldr	q0, [x2, x4]
               	fneg	v3.2d, v0.2d
               	fcmgt	v1.2d, v2.2d, v0.2d
               	bsl	v1.16b, v3.16b, v0.16b
               	str	q1, [x1, x4]
               	add	x4, x4, #0x10
               	cmp	x4, x6
               	b.ne	<addr>
               	b	<addr>
               	str	d0, [x1, x3, lsl #3]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	d0, [x2, x3, lsl #3]
               	fmov	d17, x5
               	fcmpe	d0, d17
               	b.pl	<addr>
               	fneg	d0, d0
               	b	<addr>
               	ret
               	mov	x3, x5
               	b	<addr>

<negated_f64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x4, #0x0                // =0
               	str	w4, [sp, #0x8]
               	b	<addr>
               	str	d0, [x1, x3, lsl #3]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	d0, [x2, x3, lsl #3]
               	fmov	d17, x4
               	fcmpe	d0, d17
               	b.pl	<addr>
               	fneg	d0, d0
               	b	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<size_i32>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	ldr	q0, [x2, x4]
               	abs	v0.4s, v0.4s
               	str	q0, [x1, x4]
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsw	x4, [x2, x3, lsl #2]
               	cmp	w4, #0x0
               	neg	x6, x4
               	csel	x4, x6, x4, lt
               	str	w4, [x1, x3, lsl #2]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<size_i32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x4, [sp, #0x8]
               	ldrsw	x3, [x2, x4, lsl #2]
               	cmp	w3, #0x0
               	neg	x6, x3
               	csel	x3, x6, x3, lt
               	str	w3, [x1, x4, lsl #2]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<size_i16>:
               	sxtw	x0, w0
               	sxth	x3, w3
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x10
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff8
               	lsl	x5, x3, #1
               	mov	x4, #0x0                // =0
               	ldr	q0, [x2, x4]
               	abs	v0.8h, v0.8h
               	str	q0, [x1, x4]
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsh	x4, [x2, x3, lsl #1]
               	neg	x5, x4
               	cmp	w4, #0x0
               	csel	x4, x5, x4, lt
               	strh	w4, [x1, x3, lsl #1]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<size_i16_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxth	x3, w3
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x4, [sp, #0x8]
               	ldrsh	x3, [x2, x4, lsl #1]
               	neg	x5, x3
               	cmp	w3, #0x0
               	csel	x3, x5, x3, lt
               	strh	w3, [x1, x4, lsl #1]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<size_i8>:
               	sxtw	x0, w0
               	sxtb	x3, w3
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x20
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff0
               	mov	x4, #0x0                // =0
               	ldr	q0, [x2, x4]
               	abs	v0.16b, v0.16b
               	str	q0, [x1, x4]
               	add	x4, x4, #0x10
               	cmp	x4, x3
               	b.ne	<addr>
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsb	x4, [x2, x3]
               	neg	x5, x4
               	cmp	w4, #0x0
               	csel	x4, x4, x5, ge
               	strb	w4, [x1, x3]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<size_i8_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtb	x3, w3
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x4, [sp, #0x8]
               	ldrsb	x3, [x2, x4]
               	neg	x5, x3
               	cmp	w3, #0x0
               	csel	x3, x3, x5, ge
               	strb	w3, [x1, x4]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<size_i64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	ldr	q0, [x2, x4]
               	abs	v0.2d, v0.2d
               	str	q0, [x1, x4]
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	x4, [x2, x3, lsl #3]
               	neg	x5, x4
               	cmp	x4, #0x0
               	csel	x4, x5, x4, lt
               	str	x4, [x1, x3, lsl #3]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<size_i64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x4, [sp, #0x8]
               	ldr	x3, [x2, x4, lsl #3]
               	neg	x5, x3
               	cmp	x3, #0x0
               	csel	x3, x5, x3, lt
               	str	x3, [x1, x4, lsl #3]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<minus_size_i32>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	movi	v2.2d, #0000000000000000
               	ldr	q0, [x2, x4]
               	neg	v3.4s, v0.4s
               	cmgt	v1.4s, v2.4s, v0.4s
               	bsl	v1.16b, v0.16b, v3.16b
               	str	q1, [x1, x4]
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsw	x4, [x2, x3, lsl #2]
               	neg	x5, x4
               	cmp	w4, #0x0
               	csel	x4, x4, x5, lt
               	str	w4, [x1, x3, lsl #2]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<minus_size_i32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x4, [sp, #0x8]
               	ldrsw	x3, [x2, x4, lsl #2]
               	neg	x5, x3
               	cmp	w3, #0x0
               	csel	x3, x3, x5, lt
               	str	w3, [x1, x4, lsl #2]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<same_u32>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff8
               	lsl	x6, x3, #2
               	mov	x4, #0x0                // =0
               	add	x5, x2, x4
               	ldp	q0, q1, [x5]
               	add	x5, x1, x4
               	stp	q0, q1, [x5]
               	add	x4, x4, #0x20
               	cmp	x4, x6
               	b.ne	<addr>
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	w4, [x2, x3, lsl #2]
               	str	w4, [x1, x3, lsl #2]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	ret

<same_u32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	w4, [x2, x3, lsl #2]
               	str	w4, [x1, x3, lsl #2]
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	str	d8, [sp, #-0x30]!
               	stp	x20, x21, [sp, #0x10]
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	mov	x21, #-0x1              // =-1
               	fmov	d8, #5.00000000
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	neg	x3, x0
               	tst	x0, #0x1
               	csel	x3, x0, x3, ne
               	scvtf	d0, x3
               	str	d0, [x2, x0, lsl #3]
               	str	d0, [x1, x0, lsl #3]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x3b14            // =15124
               	movk	x17, #0x13b1, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xd                // =13
               	msub	x4, x4, x5, x0
               	ldr	d0, [x3, x4, lsl #3]
               	str	d0, [x2, x0, lsl #3]
               	str	d0, [x1, x0, lsl #3]
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x3b14            // =15124
               	movk	x17, #0x13b1, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xd                // =13
               	msub	x1, x4, x5, x1
               	ldr	d0, [x3, x1, lsl #3]
               	str	d0, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x148              // =328
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	fmov	d8, #5.00000000
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	neg	x3, x0
               	tst	x0, #0x1
               	csel	x3, x0, x3, ne
               	scvtf	d0, x3
               	str	d0, [x2, x0, lsl #3]
               	str	d0, [x1, x0, lsl #3]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x3b14            // =15124
               	movk	x17, #0x13b1, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xd                // =13
               	msub	x4, x4, x5, x0
               	ldr	d0, [x3, x4, lsl #3]
               	str	d0, [x2, x0, lsl #3]
               	str	d0, [x1, x0, lsl #3]
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x3b14            // =15124
               	movk	x17, #0x13b1, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xd                // =13
               	msub	x1, x4, x5, x1
               	ldr	d0, [x3, x1, lsl #3]
               	str	d0, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x148              // =328
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	fmov	d8, #5.00000000
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	neg	x3, x0
               	tst	x0, #0x1
               	csel	x3, x0, x3, ne
               	scvtf	d0, x3
               	str	d0, [x2, x0, lsl #3]
               	str	d0, [x1, x0, lsl #3]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x3b14            // =15124
               	movk	x17, #0x13b1, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xd                // =13
               	msub	x4, x4, x5, x0
               	ldr	d0, [x3, x4, lsl #3]
               	str	d0, [x2, x0, lsl #3]
               	str	d0, [x1, x0, lsl #3]
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x3b14            // =15124
               	movk	x17, #0x13b1, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xd                // =13
               	msub	x1, x4, x5, x1
               	ldr	d0, [x3, x1, lsl #3]
               	str	d0, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x148              // =328
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	fmov	d8, #5.00000000
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	neg	x3, x0
               	tst	x0, #0x1
               	csel	x3, x0, x3, ne
               	scvtf	d0, x3
               	str	d0, [x2, x0, lsl #3]
               	str	d0, [x1, x0, lsl #3]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x3b14            // =15124
               	movk	x17, #0x13b1, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xd                // =13
               	msub	x4, x4, x5, x0
               	ldr	d0, [x3, x4, lsl #3]
               	str	d0, [x2, x0, lsl #3]
               	str	d0, [x1, x0, lsl #3]
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x3b14            // =15124
               	movk	x17, #0x13b1, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xd                // =13
               	msub	x1, x4, x5, x1
               	ldr	d0, [x3, x1, lsl #3]
               	str	d0, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x148              // =328
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	fmov	d8, #5.00000000
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	neg	x3, x0
               	tst	x0, #0x1
               	csel	x3, x0, x3, ne
               	scvtf	d0, x3
               	str	d0, [x2, x0, lsl #3]
               	str	d0, [x1, x0, lsl #3]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x3b14            // =15124
               	movk	x17, #0x13b1, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xd                // =13
               	msub	x4, x4, x5, x0
               	ldr	d0, [x3, x4, lsl #3]
               	str	d0, [x2, x0, lsl #3]
               	str	d0, [x1, x0, lsl #3]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x3b14            // =15124
               	movk	x17, #0x13b1, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xd                // =13
               	msub	x1, x4, x5, x1
               	ldr	d0, [x3, x1, lsl #3]
               	str	d0, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x148              // =328
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	fmov	d8, #5.00000000
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	neg	x3, x0
               	tst	x0, #0x1
               	csel	x3, x0, x3, ne
               	scvtf	d0, x3
               	str	d0, [x2, x0, lsl #3]
               	str	d0, [x1, x0, lsl #3]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x3b14            // =15124
               	movk	x17, #0x13b1, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xd                // =13
               	msub	x4, x4, x5, x0
               	ldr	d0, [x3, x4, lsl #3]
               	str	d0, [x2, x0, lsl #3]
               	str	d0, [x1, x0, lsl #3]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x3b14            // =15124
               	movk	x17, #0x13b1, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xd                // =13
               	msub	x1, x4, x5, x1
               	ldr	d0, [x3, x1, lsl #3]
               	str	d0, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x148              // =328
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	fmov	d8, #5.00000000
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	neg	x3, x0
               	tst	x0, #0x1
               	csel	x3, x0, x3, ne
               	scvtf	d0, x3
               	str	d0, [x2, x0, lsl #3]
               	str	d0, [x1, x0, lsl #3]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x3b14            // =15124
               	movk	x17, #0x13b1, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xd                // =13
               	msub	x4, x4, x5, x0
               	ldr	d0, [x3, x4, lsl #3]
               	str	d0, [x2, x0, lsl #3]
               	str	d0, [x1, x0, lsl #3]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x3b14            // =15124
               	movk	x17, #0x13b1, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xd                // =13
               	msub	x1, x4, x5, x1
               	ldr	d0, [x3, x1, lsl #3]
               	str	d0, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x148              // =328
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	fmov	s8, #5.00000000
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	neg	x3, x0
               	tst	x0, #0x1
               	csel	x3, x0, x3, ne
               	scvtf	s0, x3
               	str	s0, [x2, x0, lsl #2]
               	str	s0, [x1, x0, lsl #2]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x3b14            // =15124
               	movk	x17, #0x13b1, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xd                // =13
               	msub	x4, x4, x5, x0
               	ldr	d0, [x3, x4, lsl #3]
               	fcvt	s0, d0
               	str	s0, [x2, x0, lsl #2]
               	str	s0, [x1, x0, lsl #2]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x3b14            // =15124
               	movk	x17, #0x13b1, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xd                // =13
               	msub	x1, x4, x5, x1
               	ldr	d0, [x3, x1, lsl #3]
               	fcvt	s0, d0
               	str	s0, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0xa4               // =164
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	fmov	s8, #5.00000000
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	neg	x3, x0
               	tst	x0, #0x1
               	csel	x3, x0, x3, ne
               	scvtf	s0, x3
               	str	s0, [x2, x0, lsl #2]
               	str	s0, [x1, x0, lsl #2]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x3b14            // =15124
               	movk	x17, #0x13b1, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xd                // =13
               	msub	x4, x4, x5, x0
               	ldr	d0, [x3, x4, lsl #3]
               	fcvt	s0, d0
               	str	s0, [x2, x0, lsl #2]
               	str	s0, [x1, x0, lsl #2]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x3b14            // =15124
               	movk	x17, #0x13b1, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xd                // =13
               	msub	x1, x4, x5, x1
               	ldr	d0, [x3, x1, lsl #3]
               	fcvt	s0, d0
               	str	s0, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0xa4               // =164
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	neg	x3, x0
               	tst	x0, #0x1
               	csel	x3, x0, x3, ne
               	str	w3, [x2, x0, lsl #2]
               	str	w3, [x1, x0, lsl #2]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x1555, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xc                // =12
               	msub	x4, x4, x5, x0
               	ldr	x4, [x3, x4, lsl #3]
               	str	w4, [x2, x0, lsl #2]
               	str	w4, [x1, x0, lsl #2]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x1555, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xc                // =12
               	msub	x1, x4, x5, x1
               	ldr	x1, [x3, x1, lsl #3]
               	str	w1, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0xa4               // =164
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	neg	x3, x0
               	tst	x0, #0x1
               	csel	x3, x0, x3, ne
               	str	w3, [x2, x0, lsl #2]
               	str	w3, [x1, x0, lsl #2]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x1555, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xc                // =12
               	msub	x4, x4, x5, x0
               	ldr	x4, [x3, x4, lsl #3]
               	str	w4, [x2, x0, lsl #2]
               	str	w4, [x1, x0, lsl #2]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x1555, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xc                // =12
               	msub	x1, x4, x5, x1
               	ldr	x1, [x3, x1, lsl #3]
               	str	w1, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0xa4               // =164
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	neg	x3, x0
               	tst	x0, #0x1
               	csel	x3, x0, x3, ne
               	strh	w3, [x2, x0, lsl #1]
               	strh	w3, [x1, x0, lsl #1]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x1555, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xc                // =12
               	msub	x4, x4, x5, x0
               	ldr	x4, [x3, x4, lsl #3]
               	strh	w4, [x2, x0, lsl #1]
               	strh	w4, [x1, x0, lsl #1]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x1555, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xc                // =12
               	msub	x1, x4, x5, x1
               	ldr	x1, [x3, x1, lsl #3]
               	strh	w1, [x2, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x52               // =82
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	neg	x3, x0
               	tst	x0, #0x1
               	csel	x3, x0, x3, ne
               	and	x3, x3, #0xff
               	strb	w3, [x2, x0]
               	strb	w3, [x1, x0]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x1555, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xc                // =12
               	msub	x4, x4, x5, x0
               	ldr	x4, [x3, x4, lsl #3]
               	and	x4, x4, #0xff
               	strb	w4, [x2, x0]
               	strb	w4, [x1, x0]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x1555, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xc                // =12
               	msub	x1, x4, x5, x1
               	ldr	x1, [x3, x1, lsl #3]
               	strb	w1, [x2, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x29               // =41
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	neg	x3, x0
               	tst	x0, #0x1
               	csel	x3, x0, x3, ne
               	str	x3, [x2, x0, lsl #3]
               	str	x3, [x1, x0, lsl #3]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x1555, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xc                // =12
               	msub	x4, x4, x5, x0
               	ldr	x4, [x3, x4, lsl #3]
               	str	x4, [x2, x0, lsl #3]
               	str	x4, [x1, x0, lsl #3]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x1555, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xc                // =12
               	msub	x1, x4, x5, x1
               	ldr	x1, [x3, x1, lsl #3]
               	str	x1, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x148              // =328
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	fmov	s8, #5.00000000
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	neg	x3, x0
               	tst	x0, #0x1
               	csel	x3, x0, x3, ne
               	scvtf	s0, x3
               	str	s0, [x2, x0, lsl #2]
               	str	s0, [x1, x0, lsl #2]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x1555, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xc                // =12
               	msub	x1, x4, x5, x1
               	ldr	x1, [x3, x1, lsl #3]
               	str	w1, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0xa4               // =164
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	fmov	s8, #5.00000000
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	neg	x3, x0
               	tst	x0, #0x1
               	csel	x3, x0, x3, ne
               	scvtf	s0, x3
               	str	s0, [x2, x0, lsl #2]
               	str	s0, [x1, x0, lsl #2]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x1555, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xc                // =12
               	msub	x1, x4, x5, x1
               	ldr	x1, [x3, x1, lsl #3]
               	str	w1, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0xa4               // =164
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	fmov	d8, #5.00000000
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	neg	x3, x0
               	tst	x0, #0x1
               	csel	x3, x0, x3, ne
               	scvtf	d0, x3
               	str	d0, [x2, x0, lsl #3]
               	str	d0, [x1, x0, lsl #3]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x1555, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xc                // =12
               	msub	x1, x4, x5, x1
               	ldr	x1, [x3, x1, lsl #3]
               	str	x1, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x148              // =328
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	fmov	d8, #5.00000000
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	neg	x3, x0
               	tst	x0, #0x1
               	csel	x3, x0, x3, ne
               	scvtf	d0, x3
               	str	d0, [x2, x0, lsl #3]
               	str	d0, [x1, x0, lsl #3]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x1555, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xc                // =12
               	msub	x1, x4, x5, x1
               	ldr	x1, [x3, x1, lsl #3]
               	str	x1, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x148              // =328
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	neg	x1, x0
               	tst	x0, #0x1
               	csel	x1, x0, x1, ne
               	str	x1, [x3, x0, lsl #3]
               	str	x1, [x2, x0, lsl #3]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x1555, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xc                // =12
               	msub	x1, x4, x5, x1
               	ldr	x1, [x3, x1, lsl #3]
               	scvtf	d0, x1
               	str	d0, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x148              // =328
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	fmov	s8, #5.00000000
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	neg	x3, x0
               	tst	x0, #0x1
               	csel	x3, x0, x3, ne
               	scvtf	s0, x3
               	str	s0, [x2, x0, lsl #2]
               	str	s0, [x1, x0, lsl #2]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x1555, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xc                // =12
               	msub	x1, x4, x5, x1
               	ldr	x1, [x3, x1, lsl #3]
               	str	w1, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0xa4               // =164
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	neg	x1, x0
               	tst	x0, #0x1
               	csel	x1, x0, x1, ne
               	str	w1, [x3, x0, lsl #2]
               	str	w1, [x2, x0, lsl #2]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x1555, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xc                // =12
               	msub	x1, x4, x5, x1
               	ldr	d0, [x3, x1, lsl #3]
               	fcvt	s0, d0
               	str	s0, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0xa4               // =164
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	neg	x1, x0
               	tst	x0, #0x1
               	csel	x1, x0, x1, ne
               	str	w1, [x3, x0, lsl #2]
               	str	w1, [x2, x0, lsl #2]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x1555, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xc                // =12
               	msub	x1, x4, x5, x1
               	ldr	d0, [x3, x1, lsl #3]
               	fcvt	s0, d0
               	str	s0, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0xa4               // =164
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	fmov	d8, #5.00000000
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	neg	x3, x0
               	tst	x0, #0x1
               	csel	x3, x0, x3, ne
               	scvtf	d0, x3
               	str	d0, [x2, x0, lsl #3]
               	str	d0, [x1, x0, lsl #3]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x3b14            // =15124
               	movk	x17, #0x13b1, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xd                // =13
               	msub	x4, x4, x5, x0
               	ldr	d0, [x3, x4, lsl #3]
               	str	d0, [x2, x0, lsl #3]
               	str	d0, [x1, x0, lsl #3]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x3b14            // =15124
               	movk	x17, #0x13b1, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xd                // =13
               	msub	x1, x4, x5, x1
               	ldr	d0, [x3, x1, lsl #3]
               	str	d0, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x148              // =328
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	fmov	s8, #5.00000000
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	neg	x3, x0
               	tst	x0, #0x1
               	csel	x3, x0, x3, ne
               	scvtf	s0, x3
               	str	s0, [x2, x0, lsl #2]
               	str	s0, [x1, x0, lsl #2]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x3b14            // =15124
               	movk	x17, #0x13b1, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xd                // =13
               	msub	x4, x4, x5, x0
               	ldr	d0, [x3, x4, lsl #3]
               	fcvt	s0, d0
               	str	s0, [x2, x0, lsl #2]
               	str	s0, [x1, x0, lsl #2]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x3b14            // =15124
               	movk	x17, #0x13b1, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xd                // =13
               	msub	x1, x4, x5, x1
               	ldr	d0, [x3, x1, lsl #3]
               	fcvt	s0, d0
               	str	s0, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0xa4               // =164
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	fmov	d8, #5.00000000
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	neg	x3, x0
               	tst	x0, #0x1
               	csel	x3, x0, x3, ne
               	scvtf	d0, x3
               	str	d0, [x2, x0, lsl #3]
               	str	d0, [x1, x0, lsl #3]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x3b14            // =15124
               	movk	x17, #0x13b1, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xd                // =13
               	msub	x4, x4, x5, x0
               	ldr	d0, [x3, x4, lsl #3]
               	str	d0, [x2, x0, lsl #3]
               	str	d0, [x1, x0, lsl #3]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x3b14            // =15124
               	movk	x17, #0x13b1, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xd                // =13
               	msub	x1, x4, x5, x1
               	ldr	d0, [x3, x1, lsl #3]
               	str	d0, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x148              // =328
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	fmov	s8, #5.00000000
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	neg	x3, x0
               	tst	x0, #0x1
               	csel	x3, x0, x3, ne
               	scvtf	s0, x3
               	str	s0, [x2, x0, lsl #2]
               	str	s0, [x1, x0, lsl #2]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x3b14            // =15124
               	movk	x17, #0x13b1, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xd                // =13
               	msub	x4, x4, x5, x0
               	ldr	d0, [x3, x4, lsl #3]
               	fcvt	s0, d0
               	str	s0, [x2, x0, lsl #2]
               	str	s0, [x1, x0, lsl #2]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x3b14            // =15124
               	movk	x17, #0x13b1, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xd                // =13
               	msub	x1, x4, x5, x1
               	ldr	d0, [x3, x1, lsl #3]
               	fcvt	s0, d0
               	str	s0, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0xa4               // =164
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	fmov	d8, #5.00000000
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	neg	x3, x0
               	tst	x0, #0x1
               	csel	x3, x0, x3, ne
               	scvtf	d0, x3
               	str	d0, [x2, x0, lsl #3]
               	str	d0, [x1, x0, lsl #3]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x3b14            // =15124
               	movk	x17, #0x13b1, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xd                // =13
               	msub	x4, x4, x5, x0
               	ldr	d0, [x3, x4, lsl #3]
               	str	d0, [x2, x0, lsl #3]
               	str	d0, [x1, x0, lsl #3]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x3b14            // =15124
               	movk	x17, #0x13b1, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xd                // =13
               	msub	x1, x4, x5, x1
               	ldr	d0, [x3, x1, lsl #3]
               	str	d0, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x148              // =328
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	fmov	d8, #5.00000000
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	neg	x3, x0
               	tst	x0, #0x1
               	csel	x3, x0, x3, ne
               	scvtf	d0, x3
               	str	d0, [x2, x0, lsl #3]
               	str	d0, [x1, x0, lsl #3]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x3b14            // =15124
               	movk	x17, #0x13b1, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xd                // =13
               	msub	x4, x4, x5, x0
               	ldr	d0, [x3, x4, lsl #3]
               	str	d0, [x2, x0, lsl #3]
               	str	d0, [x1, x0, lsl #3]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x3b14            // =15124
               	movk	x17, #0x13b1, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xd                // =13
               	msub	x1, x4, x5, x1
               	ldr	d0, [x3, x1, lsl #3]
               	str	d0, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	fmov	d0, d8
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x148              // =328
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	neg	x3, x0
               	tst	x0, #0x1
               	csel	x3, x0, x3, ne
               	str	w3, [x2, x0, lsl #2]
               	str	w3, [x1, x0, lsl #2]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x1555, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xc                // =12
               	msub	x4, x4, x5, x0
               	ldr	x4, [x3, x4, lsl #3]
               	str	w4, [x2, x0, lsl #2]
               	str	w4, [x1, x0, lsl #2]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x1555, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xc                // =12
               	msub	x1, x4, x5, x1
               	ldr	x1, [x3, x1, lsl #3]
               	str	w1, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0xa4               // =164
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	neg	x3, x0
               	tst	x0, #0x1
               	csel	x3, x0, x3, ne
               	strh	w3, [x2, x0, lsl #1]
               	strh	w3, [x1, x0, lsl #1]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x1555, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xc                // =12
               	msub	x4, x4, x5, x0
               	ldr	x4, [x3, x4, lsl #3]
               	strh	w4, [x2, x0, lsl #1]
               	strh	w4, [x1, x0, lsl #1]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x1555, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xc                // =12
               	msub	x1, x4, x5, x1
               	ldr	x1, [x3, x1, lsl #3]
               	strh	w1, [x2, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x52               // =82
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	neg	x3, x0
               	tst	x0, #0x1
               	csel	x3, x0, x3, ne
               	strb	w3, [x2, x0]
               	strb	w3, [x1, x0]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x1555, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xc                // =12
               	msub	x4, x4, x5, x0
               	ldr	x4, [x3, x4, lsl #3]
               	strb	w4, [x2, x0]
               	strb	w4, [x1, x0]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x1555, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xc                // =12
               	msub	x1, x4, x5, x1
               	ldr	x1, [x3, x1, lsl #3]
               	strb	w1, [x2, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x29               // =41
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	neg	x3, x0
               	tst	x0, #0x1
               	csel	x3, x0, x3, ne
               	str	x3, [x2, x0, lsl #3]
               	str	x3, [x1, x0, lsl #3]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x1555, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xc                // =12
               	msub	x4, x4, x5, x0
               	ldr	x4, [x3, x4, lsl #3]
               	str	x4, [x2, x0, lsl #3]
               	str	x4, [x1, x0, lsl #3]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x1555, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xc                // =12
               	msub	x1, x4, x5, x1
               	ldr	x1, [x3, x1, lsl #3]
               	str	x1, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x148              // =328
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	neg	x3, x0
               	tst	x0, #0x1
               	csel	x3, x0, x3, ne
               	str	w3, [x2, x0, lsl #2]
               	str	w3, [x1, x0, lsl #2]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x1555, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xc                // =12
               	msub	x4, x4, x5, x0
               	ldr	x4, [x3, x4, lsl #3]
               	str	w4, [x2, x0, lsl #2]
               	str	w4, [x1, x0, lsl #2]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x1555, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xc                // =12
               	msub	x1, x4, x5, x1
               	ldr	x1, [x3, x1, lsl #3]
               	str	w1, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0xa4               // =164
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x21, #-0x1              // =-1
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	neg	x3, x0
               	tst	x0, #0x1
               	csel	x3, x0, x3, ne
               	str	w3, [x2, x0, lsl #2]
               	str	w3, [x1, x0, lsl #2]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x1555, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xc                // =12
               	msub	x4, x4, x5, x0
               	ldr	x4, [x3, x4, lsl #3]
               	str	w4, [x2, x0, lsl #2]
               	str	w4, [x1, x0, lsl #2]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x20
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x1555, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0xc                // =12
               	msub	x1, x4, x5, x1
               	ldr	x1, [x3, x1, lsl #3]
               	str	w1, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.le	<addr>
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0xa4               // =164
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xd
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.le	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x21
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
