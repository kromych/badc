
vectorize_extremes_and_counts.aarch64:	file format elf64-littleaarch64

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

<largest_i8>:
               	sxtw	x0, w0
               	sxtb	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x20
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff0
               	mov	x4, #0x0                // =0
               	movi	v0.16b, #0x80
               	ldr	q1, [x1, x4]
               	smax	v0.16b, v0.16b, v1.16b
               	add	x4, x4, #0x10
               	cmp	x4, x3
               	b.ne	<addr>
               	smaxv	b0, v0.16b
               	smov	x4, v0.b[0]
               	cmp	w4, w2
               	csel	x2, x4, x2, gt
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsb	x4, [x1, x3]
               	cmp	w4, w2
               	csel	x2, x4, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<largest_i8_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtb	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsb	x3, [x1, x3]
               	cmp	w3, w2
               	csel	x2, x3, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<smallest_i8>:
               	sxtw	x0, w0
               	sxtb	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x20
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff0
               	mov	x4, #0x0                // =0
               	movi	v0.16b, #0x7f
               	ldr	q1, [x1, x4]
               	smin	v0.16b, v0.16b, v1.16b
               	add	x4, x4, #0x10
               	cmp	x4, x3
               	b.ne	<addr>
               	sminv	b0, v0.16b
               	smov	x4, v0.b[0]
               	cmp	w4, w2
               	csel	x2, x4, x2, lt
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsb	x4, [x1, x3]
               	cmp	w4, w2
               	csel	x2, x4, x2, lt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<smallest_i8_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtb	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsb	x3, [x1, x3]
               	cmp	w3, w2
               	csel	x2, x3, x2, lt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<last_largest_i8>:
               	sxtw	x0, w0
               	sxtb	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x20
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff0
               	mov	x4, #0x0                // =0
               	movi	v0.16b, #0x80
               	ldr	q1, [x1, x4]
               	smax	v0.16b, v0.16b, v1.16b
               	add	x4, x4, #0x10
               	cmp	x4, x3
               	b.ne	<addr>
               	smaxv	b0, v0.16b
               	smov	x4, v0.b[0]
               	cmp	w2, w4
               	csel	x2, x4, x2, le
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsb	x4, [x1, x3]
               	cmp	w2, w4
               	csel	x2, x4, x2, le
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<last_largest_i8_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtb	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsb	x3, [x1, x3]
               	cmp	w2, w3
               	csel	x2, x3, x2, le
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<chosen_smallest_i8>:
               	sxtw	x0, w0
               	sxtb	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x20
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff0
               	mov	x4, #0x0                // =0
               	movi	v0.16b, #0x7f
               	ldr	q1, [x1, x4]
               	smin	v0.16b, v0.16b, v1.16b
               	add	x4, x4, #0x10
               	cmp	x4, x3
               	b.ne	<addr>
               	sminv	b0, v0.16b
               	smov	x4, v0.b[0]
               	cmp	w4, w2
               	csel	x2, x2, x4, ge
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsb	x4, [x1, x3]
               	cmp	w4, w2
               	csel	x2, x2, x4, ge
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<chosen_smallest_i8_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtb	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsb	x3, [x1, x3]
               	cmp	w3, w2
               	csel	x2, x2, x3, ge
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<largest_u8>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x20
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff0
               	mov	x4, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	ldr	q1, [x1, x4]
               	umax	v0.16b, v0.16b, v1.16b
               	add	x4, x4, #0x10
               	cmp	x4, x3
               	b.ne	<addr>
               	umaxv	b0, v0.16b
               	umov	w4, v0.b[0]
               	and	x5, x2, #0xff
               	cmp	w4, w5
               	csel	x2, x4, x2, gt
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrb	w4, [x1, x3]
               	and	x5, x2, #0xff
               	cmp	w4, w5
               	csel	x2, x4, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xff
               	ret

<largest_u8_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrb	w3, [x1, x3]
               	and	x4, x2, #0xff
               	cmp	w3, w4
               	csel	x2, x3, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xff
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<smallest_u8>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x20
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff0
               	mov	x4, #0x0                // =0
               	movi	v0.2d, #0xffffffffffffffff
               	ldr	q1, [x1, x4]
               	umin	v0.16b, v0.16b, v1.16b
               	add	x4, x4, #0x10
               	cmp	x4, x3
               	b.ne	<addr>
               	uminv	b0, v0.16b
               	umov	w4, v0.b[0]
               	and	x5, x2, #0xff
               	cmp	w4, w5
               	csel	x2, x4, x2, lt
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrb	w4, [x1, x3]
               	and	x5, x2, #0xff
               	cmp	w4, w5
               	csel	x2, x4, x2, lt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xff
               	ret

<smallest_u8_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrb	w3, [x1, x3]
               	and	x4, x2, #0xff
               	cmp	w3, w4
               	csel	x2, x3, x2, lt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xff
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<last_largest_u8>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x20
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff0
               	mov	x4, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	ldr	q1, [x1, x4]
               	umax	v0.16b, v0.16b, v1.16b
               	add	x4, x4, #0x10
               	cmp	x4, x3
               	b.ne	<addr>
               	umaxv	b0, v0.16b
               	umov	w4, v0.b[0]
               	and	x5, x2, #0xff
               	cmp	w5, w4
               	csel	x2, x4, x2, le
               	cmp	w3, w0
               	b.ge	<addr>
               	and	x5, x2, #0xff
               	ldrb	w4, [x1, x3]
               	cmp	w5, w4
               	csel	x2, x4, x2, le
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xff
               	ret

<last_largest_u8_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	and	x4, x2, #0xff
               	ldrb	w3, [x1, x3]
               	cmp	w4, w3
               	csel	x2, x3, x2, le
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xff
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<chosen_smallest_u8>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x20
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff0
               	mov	x4, #0x0                // =0
               	movi	v0.2d, #0xffffffffffffffff
               	ldr	q1, [x1, x4]
               	umin	v0.16b, v0.16b, v1.16b
               	add	x4, x4, #0x10
               	cmp	x4, x3
               	b.ne	<addr>
               	uminv	b0, v0.16b
               	umov	w4, v0.b[0]
               	and	x2, x2, #0xff
               	cmp	w4, w2
               	csel	x2, x2, x4, ge
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrb	w4, [x1, x3]
               	and	x2, x2, #0xff
               	cmp	w4, w2
               	csel	x2, x2, x4, ge
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xff
               	ret

<chosen_smallest_u8_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrb	w3, [x1, x3]
               	and	x2, x2, #0xff
               	cmp	w3, w2
               	csel	x2, x2, x3, ge
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xff
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<largest_i16>:
               	sxtw	x0, w0
               	sxth	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x10
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff8
               	lsl	x5, x3, #1
               	mov	x4, #0x0                // =0
               	movi	v0.8h, #0x80, lsl #8
               	ldr	q1, [x1, x4]
               	smax	v0.8h, v0.8h, v1.8h
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	smaxv	h0, v0.8h
               	smov	x4, v0.h[0]
               	cmp	w4, w2
               	csel	x2, x4, x2, gt
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsh	x4, [x1, x3, lsl #1]
               	cmp	w4, w2
               	csel	x2, x4, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<largest_i16_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxth	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsh	x3, [x1, x3, lsl #1]
               	cmp	w3, w2
               	csel	x2, x3, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<smallest_i16>:
               	sxtw	x0, w0
               	sxth	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x10
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff8
               	lsl	x5, x3, #1
               	mov	x4, #0x0                // =0
               	mvni	v0.8h, #0x80, lsl #8
               	ldr	q1, [x1, x4]
               	smin	v0.8h, v0.8h, v1.8h
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	sminv	h0, v0.8h
               	smov	x4, v0.h[0]
               	cmp	w4, w2
               	csel	x2, x4, x2, lt
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsh	x4, [x1, x3, lsl #1]
               	cmp	w4, w2
               	csel	x2, x4, x2, lt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<smallest_i16_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxth	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsh	x3, [x1, x3, lsl #1]
               	cmp	w3, w2
               	csel	x2, x3, x2, lt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<last_largest_i16>:
               	sxtw	x0, w0
               	sxth	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x10
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff8
               	lsl	x5, x3, #1
               	mov	x4, #0x0                // =0
               	movi	v0.8h, #0x80, lsl #8
               	ldr	q1, [x1, x4]
               	smax	v0.8h, v0.8h, v1.8h
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	smaxv	h0, v0.8h
               	smov	x4, v0.h[0]
               	cmp	w2, w4
               	csel	x2, x4, x2, le
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsh	x4, [x1, x3, lsl #1]
               	cmp	w2, w4
               	csel	x2, x4, x2, le
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<last_largest_i16_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxth	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsh	x3, [x1, x3, lsl #1]
               	cmp	w2, w3
               	csel	x2, x3, x2, le
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<chosen_smallest_i16>:
               	sxtw	x0, w0
               	sxth	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x10
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff8
               	lsl	x5, x3, #1
               	mov	x4, #0x0                // =0
               	mvni	v0.8h, #0x80, lsl #8
               	ldr	q1, [x1, x4]
               	smin	v0.8h, v0.8h, v1.8h
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	sminv	h0, v0.8h
               	smov	x4, v0.h[0]
               	cmp	w4, w2
               	csel	x2, x2, x4, ge
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsh	x4, [x1, x3, lsl #1]
               	cmp	w4, w2
               	csel	x2, x2, x4, ge
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<chosen_smallest_i16_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxth	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsh	x3, [x1, x3, lsl #1]
               	cmp	w3, w2
               	csel	x2, x2, x3, ge
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<largest_u16>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x10
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff8
               	lsl	x5, x3, #1
               	mov	x4, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	ldr	q1, [x1, x4]
               	umax	v0.8h, v0.8h, v1.8h
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	umaxv	h0, v0.8h
               	umov	w4, v0.h[0]
               	and	x5, x2, #0xffff
               	cmp	w4, w5
               	csel	x2, x4, x2, gt
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrh	w4, [x1, x3, lsl #1]
               	and	x5, x2, #0xffff
               	cmp	w4, w5
               	csel	x2, x4, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xffff
               	ret

<largest_u16_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrh	w3, [x1, x3, lsl #1]
               	and	x4, x2, #0xffff
               	cmp	w3, w4
               	csel	x2, x3, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xffff
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<smallest_u16>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x10
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff8
               	lsl	x5, x3, #1
               	mov	x4, #0x0                // =0
               	movi	v0.2d, #0xffffffffffffffff
               	ldr	q1, [x1, x4]
               	umin	v0.8h, v0.8h, v1.8h
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	uminv	h0, v0.8h
               	umov	w4, v0.h[0]
               	and	x5, x2, #0xffff
               	cmp	w4, w5
               	csel	x2, x4, x2, lt
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrh	w4, [x1, x3, lsl #1]
               	and	x5, x2, #0xffff
               	cmp	w4, w5
               	csel	x2, x4, x2, lt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xffff
               	ret

<smallest_u16_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrh	w3, [x1, x3, lsl #1]
               	and	x4, x2, #0xffff
               	cmp	w3, w4
               	csel	x2, x3, x2, lt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xffff
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<last_largest_u16>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x10
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff8
               	lsl	x5, x3, #1
               	mov	x4, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	ldr	q1, [x1, x4]
               	umax	v0.8h, v0.8h, v1.8h
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	umaxv	h0, v0.8h
               	umov	w4, v0.h[0]
               	and	x5, x2, #0xffff
               	cmp	w5, w4
               	csel	x2, x4, x2, le
               	cmp	w3, w0
               	b.ge	<addr>
               	and	x5, x2, #0xffff
               	ldrh	w4, [x1, x3, lsl #1]
               	cmp	w5, w4
               	csel	x2, x4, x2, le
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xffff
               	ret

<last_largest_u16_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	and	x4, x2, #0xffff
               	ldrh	w3, [x1, x3, lsl #1]
               	cmp	w4, w3
               	csel	x2, x3, x2, le
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xffff
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<chosen_smallest_u16>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x10
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff8
               	lsl	x5, x3, #1
               	mov	x4, #0x0                // =0
               	movi	v0.2d, #0xffffffffffffffff
               	ldr	q1, [x1, x4]
               	umin	v0.8h, v0.8h, v1.8h
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	uminv	h0, v0.8h
               	umov	w4, v0.h[0]
               	and	x2, x2, #0xffff
               	cmp	w4, w2
               	csel	x2, x2, x4, ge
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrh	w4, [x1, x3, lsl #1]
               	and	x2, x2, #0xffff
               	cmp	w4, w2
               	csel	x2, x2, x4, ge
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xffff
               	ret

<chosen_smallest_u16_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrh	w3, [x1, x3, lsl #1]
               	and	x2, x2, #0xffff
               	cmp	w3, w2
               	csel	x2, x2, x3, ge
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xffff
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<largest_i32>:
               	sxtw	x0, w0
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	movi	v0.4s, #0x80, lsl #24
               	ldr	q1, [x1, x4]
               	smax	v0.4s, v0.4s, v1.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	smaxv	s0, v0.4s
               	smov	x4, v0.s[0]
               	cmp	w4, w2
               	csel	x2, x4, x2, gt
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsw	x4, [x1, x3, lsl #2]
               	cmp	w4, w2
               	csel	x2, x4, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<largest_i32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsw	x3, [x1, x3, lsl #2]
               	cmp	w3, w2
               	csel	x2, x3, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<smallest_i32>:
               	sxtw	x0, w0
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	mvni	v0.4s, #0x80, lsl #24
               	ldr	q1, [x1, x4]
               	smin	v0.4s, v0.4s, v1.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	sminv	s0, v0.4s
               	smov	x4, v0.s[0]
               	cmp	w4, w2
               	csel	x2, x4, x2, lt
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsw	x4, [x1, x3, lsl #2]
               	cmp	w4, w2
               	csel	x2, x4, x2, lt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<smallest_i32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsw	x3, [x1, x3, lsl #2]
               	cmp	w3, w2
               	csel	x2, x3, x2, lt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<last_largest_i32>:
               	sxtw	x0, w0
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	movi	v0.4s, #0x80, lsl #24
               	ldr	q1, [x1, x4]
               	smax	v0.4s, v0.4s, v1.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	smaxv	s0, v0.4s
               	smov	x4, v0.s[0]
               	cmp	w2, w4
               	csel	x2, x4, x2, le
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsw	x4, [x1, x3, lsl #2]
               	cmp	w2, w4
               	csel	x2, x4, x2, le
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<last_largest_i32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsw	x3, [x1, x3, lsl #2]
               	cmp	w2, w3
               	csel	x2, x3, x2, le
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<chosen_smallest_i32>:
               	sxtw	x0, w0
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	mvni	v0.4s, #0x80, lsl #24
               	ldr	q1, [x1, x4]
               	smin	v0.4s, v0.4s, v1.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	sminv	s0, v0.4s
               	smov	x4, v0.s[0]
               	cmp	w4, w2
               	csel	x2, x2, x4, ge
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsw	x4, [x1, x3, lsl #2]
               	cmp	w4, w2
               	csel	x2, x2, x4, ge
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<chosen_smallest_i32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsw	x3, [x1, x3, lsl #2]
               	cmp	w3, w2
               	csel	x2, x2, x3, ge
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<largest_u32>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	ldr	q1, [x1, x4]
               	umax	v0.4s, v0.4s, v1.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	umaxv	s0, v0.4s
               	mov	w4, v0.s[0]
               	cmp	w4, w2
               	csel	x2, x4, x2, hi
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	w4, [x1, x3, lsl #2]
               	cmp	w4, w2
               	csel	x2, x4, x2, hi
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<largest_u32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	w3, [x1, x3, lsl #2]
               	cmp	w3, w2
               	csel	x2, x3, x2, hi
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<smallest_u32>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	movi	v0.2d, #0xffffffffffffffff
               	ldr	q1, [x1, x4]
               	umin	v0.4s, v0.4s, v1.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	uminv	s0, v0.4s
               	mov	w4, v0.s[0]
               	cmp	w4, w2
               	csel	x2, x4, x2, lo
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	w4, [x1, x3, lsl #2]
               	cmp	w4, w2
               	csel	x2, x4, x2, lo
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<smallest_u32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	w3, [x1, x3, lsl #2]
               	cmp	w3, w2
               	csel	x2, x3, x2, lo
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<last_largest_u32>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	ldr	q1, [x1, x4]
               	umax	v0.4s, v0.4s, v1.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	umaxv	s0, v0.4s
               	mov	w4, v0.s[0]
               	cmp	w2, w4
               	csel	x2, x4, x2, ls
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	w4, [x1, x3, lsl #2]
               	cmp	w2, w4
               	csel	x2, x4, x2, ls
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<last_largest_u32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	w3, [x1, x3, lsl #2]
               	cmp	w2, w3
               	csel	x2, x3, x2, ls
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<chosen_smallest_u32>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	movi	v0.2d, #0xffffffffffffffff
               	ldr	q1, [x1, x4]
               	umin	v0.4s, v0.4s, v1.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	uminv	s0, v0.4s
               	mov	w4, v0.s[0]
               	cmp	w4, w2
               	csel	x2, x2, x4, hs
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	w4, [x1, x3, lsl #2]
               	cmp	w4, w2
               	csel	x2, x2, x4, hs
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<chosen_smallest_u32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	w3, [x1, x3, lsl #2]
               	cmp	w3, w2
               	csel	x2, x2, x3, hs
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<largest_i64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	mov	x16, #-0x8000000000000000 // =-9223372036854775808
               	dup	v0.2d, x16
               	ldr	q1, [x1, x4]
               	cmgt	v2.2d, v0.2d, v1.2d
               	mov	v16.16b, v2.16b
               	bsl	v16.16b, v0.16b, v1.16b
               	mov	v0.16b, v16.16b
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	cmgt	v2.2d, v0.2d, v1.2d
               	bsl	v2.16b, v0.16b, v1.16b
               	mov	x4, v2.d[0]
               	cmp	x4, x2
               	csel	x2, x4, x2, gt
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	x4, [x1, x3, lsl #3]
               	cmp	x4, x2
               	csel	x2, x4, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<largest_i64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	x3, [x1, x3, lsl #3]
               	cmp	x3, x2
               	csel	x2, x3, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<smallest_i64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	mov	x16, #0x7fffffffffffffff // =9223372036854775807
               	dup	v0.2d, x16
               	ldr	q1, [x1, x4]
               	cmgt	v2.2d, v0.2d, v1.2d
               	mov	v16.16b, v2.16b
               	bsl	v16.16b, v1.16b, v0.16b
               	mov	v0.16b, v16.16b
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	cmgt	v2.2d, v0.2d, v1.2d
               	bsl	v2.16b, v1.16b, v0.16b
               	mov	x4, v2.d[0]
               	cmp	x4, x2
               	csel	x2, x4, x2, lt
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	x4, [x1, x3, lsl #3]
               	cmp	x4, x2
               	csel	x2, x4, x2, lt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<smallest_i64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	x3, [x1, x3, lsl #3]
               	cmp	x3, x2
               	csel	x2, x3, x2, lt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<last_largest_i64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	mov	x16, #-0x8000000000000000 // =-9223372036854775808
               	dup	v0.2d, x16
               	ldr	q1, [x1, x4]
               	cmgt	v2.2d, v0.2d, v1.2d
               	mov	v16.16b, v2.16b
               	bsl	v16.16b, v0.16b, v1.16b
               	mov	v0.16b, v16.16b
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	cmgt	v2.2d, v0.2d, v1.2d
               	bsl	v2.16b, v0.16b, v1.16b
               	mov	x4, v2.d[0]
               	cmp	x2, x4
               	csel	x2, x4, x2, le
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	x4, [x1, x3, lsl #3]
               	cmp	x2, x4
               	csel	x2, x4, x2, le
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<last_largest_i64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	x3, [x1, x3, lsl #3]
               	cmp	x2, x3
               	csel	x2, x3, x2, le
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<chosen_smallest_i64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	mov	x16, #0x7fffffffffffffff // =9223372036854775807
               	dup	v0.2d, x16
               	ldr	q1, [x1, x4]
               	cmgt	v2.2d, v0.2d, v1.2d
               	mov	v16.16b, v2.16b
               	bsl	v16.16b, v1.16b, v0.16b
               	mov	v0.16b, v16.16b
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	cmgt	v2.2d, v0.2d, v1.2d
               	bsl	v2.16b, v1.16b, v0.16b
               	mov	x4, v2.d[0]
               	cmp	x4, x2
               	csel	x2, x2, x4, ge
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	x4, [x1, x3, lsl #3]
               	cmp	x4, x2
               	csel	x2, x2, x4, ge
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<chosen_smallest_i64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	x3, [x1, x3, lsl #3]
               	cmp	x3, x2
               	csel	x2, x2, x3, ge
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<largest_u64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	ldr	q1, [x1, x4]
               	cmhi	v2.2d, v0.2d, v1.2d
               	mov	v16.16b, v2.16b
               	bsl	v16.16b, v0.16b, v1.16b
               	mov	v0.16b, v16.16b
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	cmhi	v2.2d, v0.2d, v1.2d
               	bsl	v2.16b, v0.16b, v1.16b
               	mov	x4, v2.d[0]
               	cmp	x4, x2
               	csel	x2, x4, x2, hi
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	x4, [x1, x3, lsl #3]
               	cmp	x4, x2
               	csel	x2, x4, x2, hi
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<largest_u64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	x3, [x1, x3, lsl #3]
               	cmp	x3, x2
               	csel	x2, x3, x2, hi
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<smallest_u64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	movi	v0.2d, #0xffffffffffffffff
               	ldr	q1, [x1, x4]
               	cmhi	v2.2d, v0.2d, v1.2d
               	mov	v16.16b, v2.16b
               	bsl	v16.16b, v1.16b, v0.16b
               	mov	v0.16b, v16.16b
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	cmhi	v2.2d, v0.2d, v1.2d
               	bsl	v2.16b, v1.16b, v0.16b
               	mov	x4, v2.d[0]
               	cmp	x4, x2
               	csel	x2, x4, x2, lo
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	x4, [x1, x3, lsl #3]
               	cmp	x4, x2
               	csel	x2, x4, x2, lo
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<smallest_u64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	x3, [x1, x3, lsl #3]
               	cmp	x3, x2
               	csel	x2, x3, x2, lo
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<last_largest_u64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	ldr	q1, [x1, x4]
               	cmhi	v2.2d, v0.2d, v1.2d
               	mov	v16.16b, v2.16b
               	bsl	v16.16b, v0.16b, v1.16b
               	mov	v0.16b, v16.16b
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	cmhi	v2.2d, v0.2d, v1.2d
               	bsl	v2.16b, v0.16b, v1.16b
               	mov	x4, v2.d[0]
               	cmp	x2, x4
               	csel	x2, x4, x2, ls
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	x4, [x1, x3, lsl #3]
               	cmp	x2, x4
               	csel	x2, x4, x2, ls
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<last_largest_u64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	x3, [x1, x3, lsl #3]
               	cmp	x2, x3
               	csel	x2, x3, x2, ls
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<chosen_smallest_u64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	movi	v0.2d, #0xffffffffffffffff
               	ldr	q1, [x1, x4]
               	cmhi	v2.2d, v0.2d, v1.2d
               	mov	v16.16b, v2.16b
               	bsl	v16.16b, v1.16b, v0.16b
               	mov	v0.16b, v16.16b
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	cmhi	v2.2d, v0.2d, v1.2d
               	bsl	v2.16b, v1.16b, v0.16b
               	mov	x4, v2.d[0]
               	cmp	x4, x2
               	csel	x2, x2, x4, hs
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	x4, [x1, x3, lsl #3]
               	cmp	x4, x2
               	csel	x2, x2, x4, hs
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<chosen_smallest_u64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	x3, [x1, x3, lsl #3]
               	cmp	x3, x2
               	csel	x2, x2, x3, hs
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<largest_i32_of_i16>:
               	sxtw	x0, w0
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x10
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff8
               	lsl	x5, x3, #1
               	mov	x4, #0x0                // =0
               	movi	v0.8h, #0x80, lsl #8
               	ldr	q1, [x1, x4]
               	smax	v0.8h, v0.8h, v1.8h
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	smaxv	h0, v0.8h
               	smov	x4, v0.h[0]
               	cmp	w4, w2
               	csel	x2, x4, x2, gt
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsh	x4, [x1, x3, lsl #1]
               	cmp	w4, w2
               	csel	x2, x4, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<largest_i32_of_i16_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsh	x3, [x1, x3, lsl #1]
               	cmp	w3, w2
               	csel	x2, x3, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<smallest_i32_of_u8>:
               	sxtw	x0, w0
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x20
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff0
               	mov	x4, #0x0                // =0
               	movi	v0.2d, #0xffffffffffffffff
               	ldr	q1, [x1, x4]
               	umin	v0.16b, v0.16b, v1.16b
               	add	x4, x4, #0x10
               	cmp	x4, x3
               	b.ne	<addr>
               	uminv	b0, v0.16b
               	umov	w4, v0.b[0]
               	cmp	w4, w2
               	csel	x2, x4, x2, lt
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrb	w4, [x1, x3]
               	cmp	w4, w2
               	csel	x2, x4, x2, lt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<smallest_i32_of_u8_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrb	w3, [x1, x3]
               	cmp	w3, w2
               	csel	x2, x3, x2, lt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<largest_i64_of_i32>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	movi	v0.4s, #0x80, lsl #24
               	ldr	q1, [x1, x4]
               	smax	v0.4s, v0.4s, v1.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	smaxv	s0, v0.4s
               	smov	x4, v0.s[0]
               	cmp	x4, x2
               	csel	x2, x4, x2, gt
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsw	x4, [x1, x3, lsl #2]
               	cmp	x4, x2
               	csel	x2, x4, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<largest_i64_of_i32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsw	x3, [x1, x3, lsl #2]
               	cmp	x3, x2
               	csel	x2, x3, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_i8>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x20
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff0
               	mov	x4, #0x0                // =0
               	movi	v1.16b, #0x3
               	movi	v2.16b, #0x1
               	movi	v0.2d, #0000000000000000
               	ldr	q3, [x1, x4]
               	cmgt	v3.16b, v3.16b, v1.16b
               	and	v3.16b, v3.16b, v2.16b
               	uaddlp	v3.8h, v3.16b
               	uaddlp	v3.4s, v3.8h
               	uadalp	v0.2d, v3.4s
               	add	x4, x4, #0x10
               	cmp	x4, x3
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsb	x4, [x1, x3]
               	cmp	w4, #0x3
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<above_i8_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsb	x3, [x1, x3]
               	cmp	w3, #0x3
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<upto_i8>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x20
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff0
               	mov	x4, #0x0                // =0
               	movi	v1.16b, #0x3
               	movi	v2.16b, #0x1
               	movi	v0.2d, #0000000000000000
               	ldr	q3, [x1, x4]
               	cmge	v3.16b, v1.16b, v3.16b
               	and	v3.16b, v3.16b, v2.16b
               	uaddlp	v3.8h, v3.16b
               	uaddlp	v3.4s, v3.8h
               	uadalp	v0.2d, v3.4s
               	add	x4, x4, #0x10
               	cmp	x4, x3
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsb	x5, [x1, x3]
               	cmp	w5, #0x3
               	cinc	x2, x2, le
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<upto_i8_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsb	x3, [x1, x3]
               	cmp	w3, #0x3
               	cinc	x2, x2, le
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_int_i8>:
               	sxtw	x0, w0
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x20
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff0
               	mov	x4, #0x0                // =0
               	movi	v1.16b, #0x3
               	movi	v2.16b, #0x1
               	movi	v0.2d, #0000000000000000
               	ldr	q3, [x1, x4]
               	cmgt	v3.16b, v3.16b, v1.16b
               	and	v3.16b, v3.16b, v2.16b
               	uaddlp	v3.8h, v3.16b
               	uaddlp	v3.4s, v3.8h
               	uadalp	v0.2d, v3.4s
               	add	x4, x4, #0x10
               	cmp	x4, x3
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsb	x4, [x1, x3]
               	cmp	w4, #0x3
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<above_int_i8_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsb	x3, [x1, x3]
               	cmp	w3, #0x3
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<upto_int_i8>:
               	sxtw	x0, w0
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x20
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff0
               	mov	x4, #0x0                // =0
               	movi	v1.16b, #0x3
               	movi	v2.16b, #0x1
               	movi	v0.2d, #0000000000000000
               	ldr	q3, [x1, x4]
               	cmge	v3.16b, v1.16b, v3.16b
               	and	v3.16b, v3.16b, v2.16b
               	uaddlp	v3.8h, v3.16b
               	uaddlp	v3.4s, v3.8h
               	uadalp	v0.2d, v3.4s
               	add	x4, x4, #0x10
               	cmp	x4, x3
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsb	x4, [x1, x3]
               	cmp	w4, #0x3
               	cinc	x2, x2, le
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<upto_int_i8_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsb	x3, [x1, x3]
               	cmp	w3, #0x3
               	cinc	x2, x2, le
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_long_i8>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x20
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff0
               	mov	x4, #0x0                // =0
               	movi	v1.16b, #0x3
               	movi	v2.16b, #0x1
               	movi	v0.2d, #0000000000000000
               	ldr	q3, [x1, x4]
               	cmgt	v3.16b, v3.16b, v1.16b
               	and	v3.16b, v3.16b, v2.16b
               	uaddlp	v3.8h, v3.16b
               	uaddlp	v3.4s, v3.8h
               	uadalp	v0.2d, v3.4s
               	add	x4, x4, #0x10
               	cmp	x4, x3
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsb	x4, [x1, x3]
               	cmp	w4, #0x3
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<above_long_i8_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsb	x3, [x1, x3]
               	cmp	w3, #0x3
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<upto_long_i8>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x20
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff0
               	mov	x4, #0x0                // =0
               	movi	v1.16b, #0x3
               	movi	v2.16b, #0x1
               	movi	v0.2d, #0000000000000000
               	ldr	q3, [x1, x4]
               	cmge	v3.16b, v1.16b, v3.16b
               	and	v3.16b, v3.16b, v2.16b
               	uaddlp	v3.8h, v3.16b
               	uaddlp	v3.4s, v3.8h
               	uadalp	v0.2d, v3.4s
               	add	x4, x4, #0x10
               	cmp	x4, x3
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsb	x5, [x1, x3]
               	cmp	w5, #0x3
               	cinc	x2, x2, le
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<upto_long_i8_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsb	x3, [x1, x3]
               	cmp	w3, #0x3
               	cinc	x2, x2, le
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_short_i8>:
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	and	x4, x2, #0xffff
               	add	x4, x4, #0x1
               	ldrsb	x5, [x1, x3]
               	cmp	w5, #0x3
               	csel	x2, x4, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xffff
               	ret

<above_short_i8_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	and	x4, x2, #0xffff
               	add	x4, x4, #0x1
               	ldrsb	x3, [x1, x3]
               	cmp	w3, #0x3
               	csel	x2, x4, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xffff
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_char_i8>:
               	sxtb	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	sxtb	x2, w2
               	ldrsb	x4, [x1, x3]
               	cmp	w4, #0x3
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	sxtb	x0, w2
               	ret

<above_char_i8_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtb	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	sxtb	x2, w2
               	ldrsb	x3, [x1, x3]
               	cmp	w3, #0x3
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	sxtb	x0, w2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_u8>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x20
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff0
               	mov	x4, #0x0                // =0
               	movi	v1.16b, #0x3
               	movi	v2.16b, #0x1
               	movi	v0.2d, #0000000000000000
               	ldr	q3, [x1, x4]
               	cmhi	v3.16b, v3.16b, v1.16b
               	and	v3.16b, v3.16b, v2.16b
               	uaddlp	v3.8h, v3.16b
               	uaddlp	v3.4s, v3.8h
               	uadalp	v0.2d, v3.4s
               	add	x4, x4, #0x10
               	cmp	x4, x3
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrb	w4, [x1, x3]
               	cmp	w4, #0x3
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<above_u8_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrb	w3, [x1, x3]
               	cmp	w3, #0x3
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<upto_u8>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x20
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff0
               	mov	x4, #0x0                // =0
               	movi	v1.16b, #0x3
               	movi	v2.16b, #0x1
               	movi	v0.2d, #0000000000000000
               	ldr	q3, [x1, x4]
               	cmhs	v3.16b, v1.16b, v3.16b
               	and	v3.16b, v3.16b, v2.16b
               	uaddlp	v3.8h, v3.16b
               	uaddlp	v3.4s, v3.8h
               	uadalp	v0.2d, v3.4s
               	add	x4, x4, #0x10
               	cmp	x4, x3
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrb	w5, [x1, x3]
               	cmp	w5, #0x3
               	cinc	x2, x2, le
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<upto_u8_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrb	w3, [x1, x3]
               	cmp	w3, #0x3
               	cinc	x2, x2, le
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_int_u8>:
               	sxtw	x0, w0
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x20
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff0
               	mov	x4, #0x0                // =0
               	movi	v1.16b, #0x3
               	movi	v2.16b, #0x1
               	movi	v0.2d, #0000000000000000
               	ldr	q3, [x1, x4]
               	cmhi	v3.16b, v3.16b, v1.16b
               	and	v3.16b, v3.16b, v2.16b
               	uaddlp	v3.8h, v3.16b
               	uaddlp	v3.4s, v3.8h
               	uadalp	v0.2d, v3.4s
               	add	x4, x4, #0x10
               	cmp	x4, x3
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrb	w4, [x1, x3]
               	cmp	w4, #0x3
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<above_int_u8_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrb	w3, [x1, x3]
               	cmp	w3, #0x3
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<upto_int_u8>:
               	sxtw	x0, w0
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x20
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff0
               	mov	x4, #0x0                // =0
               	movi	v1.16b, #0x3
               	movi	v2.16b, #0x1
               	movi	v0.2d, #0000000000000000
               	ldr	q3, [x1, x4]
               	cmhs	v3.16b, v1.16b, v3.16b
               	and	v3.16b, v3.16b, v2.16b
               	uaddlp	v3.8h, v3.16b
               	uaddlp	v3.4s, v3.8h
               	uadalp	v0.2d, v3.4s
               	add	x4, x4, #0x10
               	cmp	x4, x3
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrb	w4, [x1, x3]
               	cmp	w4, #0x3
               	cinc	x2, x2, le
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<upto_int_u8_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrb	w3, [x1, x3]
               	cmp	w3, #0x3
               	cinc	x2, x2, le
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_long_u8>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x20
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff0
               	mov	x4, #0x0                // =0
               	movi	v1.16b, #0x3
               	movi	v2.16b, #0x1
               	movi	v0.2d, #0000000000000000
               	ldr	q3, [x1, x4]
               	cmhi	v3.16b, v3.16b, v1.16b
               	and	v3.16b, v3.16b, v2.16b
               	uaddlp	v3.8h, v3.16b
               	uaddlp	v3.4s, v3.8h
               	uadalp	v0.2d, v3.4s
               	add	x4, x4, #0x10
               	cmp	x4, x3
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrb	w4, [x1, x3]
               	cmp	w4, #0x3
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<above_long_u8_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrb	w3, [x1, x3]
               	cmp	w3, #0x3
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<upto_long_u8>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x20
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffff0
               	mov	x4, #0x0                // =0
               	movi	v1.16b, #0x3
               	movi	v2.16b, #0x1
               	movi	v0.2d, #0000000000000000
               	ldr	q3, [x1, x4]
               	cmhs	v3.16b, v1.16b, v3.16b
               	and	v3.16b, v3.16b, v2.16b
               	uaddlp	v3.8h, v3.16b
               	uaddlp	v3.4s, v3.8h
               	uadalp	v0.2d, v3.4s
               	add	x4, x4, #0x10
               	cmp	x4, x3
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrb	w5, [x1, x3]
               	cmp	w5, #0x3
               	cinc	x2, x2, le
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<upto_long_u8_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrb	w3, [x1, x3]
               	cmp	w3, #0x3
               	cinc	x2, x2, le
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_short_u8>:
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	and	x4, x2, #0xffff
               	add	x4, x4, #0x1
               	ldrb	w5, [x1, x3]
               	cmp	w5, #0x3
               	csel	x2, x4, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xffff
               	ret

<above_short_u8_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	and	x4, x2, #0xffff
               	add	x4, x4, #0x1
               	ldrb	w3, [x1, x3]
               	cmp	w3, #0x3
               	csel	x2, x4, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xffff
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_char_u8>:
               	sxtb	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	sxtb	x2, w2
               	ldrb	w4, [x1, x3]
               	cmp	w4, #0x3
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	sxtb	x0, w2
               	ret

<above_char_u8_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtb	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	sxtb	x2, w2
               	ldrb	w3, [x1, x3]
               	cmp	w3, #0x3
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	sxtb	x0, w2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_i16>:
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsh	x4, [x1, x3, lsl #1]
               	cmp	w4, #0x3
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<above_i16_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsh	x3, [x1, x3, lsl #1]
               	cmp	w3, #0x3
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<upto_i16>:
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsh	x5, [x1, x3, lsl #1]
               	cmp	w5, #0x3
               	cinc	x2, x2, le
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<upto_i16_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsh	x3, [x1, x3, lsl #1]
               	cmp	w3, #0x3
               	cinc	x2, x2, le
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_int_i16>:
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsh	x4, [x1, x3, lsl #1]
               	cmp	w4, #0x3
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<above_int_i16_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsh	x3, [x1, x3, lsl #1]
               	cmp	w3, #0x3
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<upto_int_i16>:
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsh	x4, [x1, x3, lsl #1]
               	cmp	w4, #0x3
               	cinc	x2, x2, le
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<upto_int_i16_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsh	x3, [x1, x3, lsl #1]
               	cmp	w3, #0x3
               	cinc	x2, x2, le
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_long_i16>:
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsh	x4, [x1, x3, lsl #1]
               	cmp	w4, #0x3
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<above_long_i16_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsh	x3, [x1, x3, lsl #1]
               	cmp	w3, #0x3
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<upto_long_i16>:
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsh	x5, [x1, x3, lsl #1]
               	cmp	w5, #0x3
               	cinc	x2, x2, le
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<upto_long_i16_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsh	x3, [x1, x3, lsl #1]
               	cmp	w3, #0x3
               	cinc	x2, x2, le
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_short_i16>:
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	and	x4, x2, #0xffff
               	add	x4, x4, #0x1
               	ldrsh	x5, [x1, x3, lsl #1]
               	cmp	w5, #0x3
               	csel	x2, x4, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xffff
               	ret

<above_short_i16_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	and	x4, x2, #0xffff
               	add	x4, x4, #0x1
               	ldrsh	x3, [x1, x3, lsl #1]
               	cmp	w3, #0x3
               	csel	x2, x4, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xffff
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_char_i16>:
               	sxtb	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	sxtb	x2, w2
               	ldrsh	x4, [x1, x3, lsl #1]
               	cmp	w4, #0x3
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	sxtb	x0, w2
               	ret

<above_char_i16_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtb	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	sxtb	x2, w2
               	ldrsh	x3, [x1, x3, lsl #1]
               	cmp	w3, #0x3
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	sxtb	x0, w2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_u16>:
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrh	w4, [x1, x3, lsl #1]
               	cmp	w4, #0x3
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<above_u16_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrh	w3, [x1, x3, lsl #1]
               	cmp	w3, #0x3
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<upto_u16>:
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrh	w5, [x1, x3, lsl #1]
               	cmp	w5, #0x3
               	cinc	x2, x2, le
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<upto_u16_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrh	w3, [x1, x3, lsl #1]
               	cmp	w3, #0x3
               	cinc	x2, x2, le
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_int_u16>:
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrh	w4, [x1, x3, lsl #1]
               	cmp	w4, #0x3
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<above_int_u16_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrh	w3, [x1, x3, lsl #1]
               	cmp	w3, #0x3
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<upto_int_u16>:
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrh	w4, [x1, x3, lsl #1]
               	cmp	w4, #0x3
               	cinc	x2, x2, le
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<upto_int_u16_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrh	w3, [x1, x3, lsl #1]
               	cmp	w3, #0x3
               	cinc	x2, x2, le
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_long_u16>:
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrh	w4, [x1, x3, lsl #1]
               	cmp	w4, #0x3
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<above_long_u16_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrh	w3, [x1, x3, lsl #1]
               	cmp	w3, #0x3
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<upto_long_u16>:
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrh	w5, [x1, x3, lsl #1]
               	cmp	w5, #0x3
               	cinc	x2, x2, le
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<upto_long_u16_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrh	w3, [x1, x3, lsl #1]
               	cmp	w3, #0x3
               	cinc	x2, x2, le
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_short_u16>:
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	and	x4, x2, #0xffff
               	add	x4, x4, #0x1
               	ldrh	w5, [x1, x3, lsl #1]
               	cmp	w5, #0x3
               	csel	x2, x4, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xffff
               	ret

<above_short_u16_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	and	x4, x2, #0xffff
               	add	x4, x4, #0x1
               	ldrh	w3, [x1, x3, lsl #1]
               	cmp	w3, #0x3
               	csel	x2, x4, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xffff
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_char_u16>:
               	sxtb	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	sxtb	x2, w2
               	ldrh	w4, [x1, x3, lsl #1]
               	cmp	w4, #0x3
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	sxtb	x0, w2
               	ret

<above_char_u16_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtb	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	sxtb	x2, w2
               	ldrh	w3, [x1, x3, lsl #1]
               	cmp	w3, #0x3
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	sxtb	x0, w2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_i32>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	movi	v1.4s, #0x3
               	movi	v0.2d, #0000000000000000
               	ldr	q2, [x1, x4]
               	cmgt	v2.4s, v2.4s, v1.4s
               	sub	v0.4s, v0.4s, v2.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	addv	s0, v0.4s
               	mov	w4, v0.s[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsw	x4, [x1, x3, lsl #2]
               	cmp	w4, #0x3
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<above_i32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsw	x3, [x1, x3, lsl #2]
               	cmp	w3, #0x3
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<upto_i32>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	movi	v1.4s, #0x3
               	movi	v0.2d, #0000000000000000
               	ldr	q2, [x1, x4]
               	cmge	v2.4s, v1.4s, v2.4s
               	sub	v0.4s, v0.4s, v2.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	addv	s0, v0.4s
               	mov	w4, v0.s[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsw	x5, [x1, x3, lsl #2]
               	cmp	w5, #0x3
               	cinc	x2, x2, le
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<upto_i32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsw	x3, [x1, x3, lsl #2]
               	cmp	w3, #0x3
               	cinc	x2, x2, le
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_int_i32>:
               	sxtw	x0, w0
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	movi	v1.4s, #0x3
               	movi	v0.2d, #0000000000000000
               	ldr	q2, [x1, x4]
               	cmgt	v2.4s, v2.4s, v1.4s
               	sub	v0.4s, v0.4s, v2.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	addv	s0, v0.4s
               	mov	w4, v0.s[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsw	x4, [x1, x3, lsl #2]
               	cmp	w4, #0x3
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<above_int_i32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsw	x3, [x1, x3, lsl #2]
               	cmp	w3, #0x3
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<upto_int_i32>:
               	sxtw	x0, w0
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	movi	v1.4s, #0x3
               	movi	v0.2d, #0000000000000000
               	ldr	q2, [x1, x4]
               	cmge	v2.4s, v1.4s, v2.4s
               	sub	v0.4s, v0.4s, v2.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	addv	s0, v0.4s
               	mov	w4, v0.s[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsw	x4, [x1, x3, lsl #2]
               	cmp	w4, #0x3
               	cinc	x2, x2, le
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<upto_int_i32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsw	x3, [x1, x3, lsl #2]
               	cmp	w3, #0x3
               	cinc	x2, x2, le
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_long_i32>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	movi	v1.4s, #0x3
               	movi	v0.2d, #0000000000000000
               	ldr	q2, [x1, x4]
               	cmgt	v2.4s, v2.4s, v1.4s
               	sub	v0.4s, v0.4s, v2.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	addv	s0, v0.4s
               	mov	w4, v0.s[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsw	x4, [x1, x3, lsl #2]
               	cmp	w4, #0x3
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<above_long_i32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsw	x3, [x1, x3, lsl #2]
               	cmp	w3, #0x3
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<upto_long_i32>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	movi	v1.4s, #0x3
               	movi	v0.2d, #0000000000000000
               	ldr	q2, [x1, x4]
               	cmge	v2.4s, v1.4s, v2.4s
               	sub	v0.4s, v0.4s, v2.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	addv	s0, v0.4s
               	mov	w4, v0.s[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsw	x5, [x1, x3, lsl #2]
               	cmp	w5, #0x3
               	cinc	x2, x2, le
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<upto_long_i32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsw	x3, [x1, x3, lsl #2]
               	cmp	w3, #0x3
               	cinc	x2, x2, le
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_short_i32>:
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	and	x4, x2, #0xffff
               	add	x4, x4, #0x1
               	ldrsw	x5, [x1, x3, lsl #2]
               	cmp	w5, #0x3
               	csel	x2, x4, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xffff
               	ret

<above_short_i32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	and	x4, x2, #0xffff
               	add	x4, x4, #0x1
               	ldrsw	x3, [x1, x3, lsl #2]
               	cmp	w3, #0x3
               	csel	x2, x4, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xffff
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_char_i32>:
               	sxtb	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	sxtb	x2, w2
               	ldrsw	x4, [x1, x3, lsl #2]
               	cmp	w4, #0x3
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	sxtb	x0, w2
               	ret

<above_char_i32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtb	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	sxtb	x2, w2
               	ldrsw	x3, [x1, x3, lsl #2]
               	cmp	w3, #0x3
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	sxtb	x0, w2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_u32>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	movi	v1.4s, #0x3
               	movi	v0.2d, #0000000000000000
               	ldr	q2, [x1, x4]
               	cmhi	v2.4s, v2.4s, v1.4s
               	sub	v0.4s, v0.4s, v2.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	addv	s0, v0.4s
               	mov	w4, v0.s[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	w4, [x1, x3, lsl #2]
               	cmp	w4, #0x3
               	cinc	x2, x2, hi
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<above_u32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	w3, [x1, x3, lsl #2]
               	cmp	w3, #0x3
               	cinc	x2, x2, hi
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<upto_u32>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	movi	v1.4s, #0x3
               	movi	v0.2d, #0000000000000000
               	ldr	q2, [x1, x4]
               	cmhs	v2.4s, v1.4s, v2.4s
               	sub	v0.4s, v0.4s, v2.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	addv	s0, v0.4s
               	mov	w4, v0.s[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	w5, [x1, x3, lsl #2]
               	cmp	w5, #0x3
               	cinc	x2, x2, ls
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<upto_u32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	w3, [x1, x3, lsl #2]
               	cmp	w3, #0x3
               	cinc	x2, x2, ls
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_int_u32>:
               	sxtw	x0, w0
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	movi	v1.4s, #0x3
               	movi	v0.2d, #0000000000000000
               	ldr	q2, [x1, x4]
               	cmhi	v2.4s, v2.4s, v1.4s
               	sub	v0.4s, v0.4s, v2.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	addv	s0, v0.4s
               	mov	w4, v0.s[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	w4, [x1, x3, lsl #2]
               	cmp	w4, #0x3
               	cinc	x2, x2, hi
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<above_int_u32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	w3, [x1, x3, lsl #2]
               	cmp	w3, #0x3
               	cinc	x2, x2, hi
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<upto_int_u32>:
               	sxtw	x0, w0
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	movi	v1.4s, #0x3
               	movi	v0.2d, #0000000000000000
               	ldr	q2, [x1, x4]
               	cmhs	v2.4s, v1.4s, v2.4s
               	sub	v0.4s, v0.4s, v2.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	addv	s0, v0.4s
               	mov	w4, v0.s[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	w4, [x1, x3, lsl #2]
               	cmp	w4, #0x3
               	cinc	x2, x2, ls
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<upto_int_u32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	w3, [x1, x3, lsl #2]
               	cmp	w3, #0x3
               	cinc	x2, x2, ls
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_long_u32>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	movi	v1.4s, #0x3
               	movi	v0.2d, #0000000000000000
               	ldr	q2, [x1, x4]
               	cmhi	v2.4s, v2.4s, v1.4s
               	sub	v0.4s, v0.4s, v2.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	addv	s0, v0.4s
               	mov	w4, v0.s[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	w4, [x1, x3, lsl #2]
               	cmp	w4, #0x3
               	cinc	x2, x2, hi
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<above_long_u32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	w3, [x1, x3, lsl #2]
               	cmp	w3, #0x3
               	cinc	x2, x2, hi
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<upto_long_u32>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	movi	v1.4s, #0x3
               	movi	v0.2d, #0000000000000000
               	ldr	q2, [x1, x4]
               	cmhs	v2.4s, v1.4s, v2.4s
               	sub	v0.4s, v0.4s, v2.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	addv	s0, v0.4s
               	mov	w4, v0.s[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	w5, [x1, x3, lsl #2]
               	cmp	w5, #0x3
               	cinc	x2, x2, ls
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<upto_long_u32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	w3, [x1, x3, lsl #2]
               	cmp	w3, #0x3
               	cinc	x2, x2, ls
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_short_u32>:
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	and	x4, x2, #0xffff
               	add	x4, x4, #0x1
               	ldr	w5, [x1, x3, lsl #2]
               	cmp	w5, #0x3
               	csel	x2, x4, x2, hi
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xffff
               	ret

<above_short_u32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	and	x4, x2, #0xffff
               	add	x4, x4, #0x1
               	ldr	w3, [x1, x3, lsl #2]
               	cmp	w3, #0x3
               	csel	x2, x4, x2, hi
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xffff
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_char_u32>:
               	sxtb	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	sxtb	x2, w2
               	ldr	w4, [x1, x3, lsl #2]
               	cmp	w4, #0x3
               	cinc	x2, x2, hi
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	sxtb	x0, w2
               	ret

<above_char_u32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtb	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	sxtb	x2, w2
               	ldr	w3, [x1, x3, lsl #2]
               	cmp	w3, #0x3
               	cinc	x2, x2, hi
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	sxtb	x0, w2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_i64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	mov	x16, #0x3               // =3
               	dup	v1.2d, x16
               	movi	v0.2d, #0000000000000000
               	ldr	q2, [x1, x4]
               	cmgt	v2.2d, v2.2d, v1.2d
               	sub	v0.2d, v0.2d, v2.2d
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	x4, [x1, x3, lsl #3]
               	cmp	x4, #0x3
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<above_i64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	x3, [x1, x3, lsl #3]
               	cmp	x3, #0x3
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<upto_i64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	mov	x16, #0x3               // =3
               	dup	v1.2d, x16
               	movi	v0.2d, #0000000000000000
               	ldr	q2, [x1, x4]
               	cmge	v2.2d, v1.2d, v2.2d
               	sub	v0.2d, v0.2d, v2.2d
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	x5, [x1, x3, lsl #3]
               	cmp	x5, #0x3
               	cinc	x2, x2, le
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<upto_i64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	x3, [x1, x3, lsl #3]
               	cmp	x3, #0x3
               	cinc	x2, x2, le
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_int_i64>:
               	sxtw	x0, w0
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	mov	x16, #0x3               // =3
               	dup	v1.2d, x16
               	movi	v0.2d, #0000000000000000
               	ldr	q2, [x1, x4]
               	cmgt	v2.2d, v2.2d, v1.2d
               	sub	v0.2d, v0.2d, v2.2d
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	x4, [x1, x3, lsl #3]
               	cmp	x4, #0x3
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<above_int_i64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	x3, [x1, x3, lsl #3]
               	cmp	x3, #0x3
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<upto_int_i64>:
               	sxtw	x0, w0
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	mov	x16, #0x3               // =3
               	dup	v1.2d, x16
               	movi	v0.2d, #0000000000000000
               	ldr	q2, [x1, x4]
               	cmge	v2.2d, v1.2d, v2.2d
               	sub	v0.2d, v0.2d, v2.2d
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	x4, [x1, x3, lsl #3]
               	cmp	x4, #0x3
               	cinc	x2, x2, le
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<upto_int_i64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	x3, [x1, x3, lsl #3]
               	cmp	x3, #0x3
               	cinc	x2, x2, le
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_long_i64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	mov	x16, #0x3               // =3
               	dup	v1.2d, x16
               	movi	v0.2d, #0000000000000000
               	ldr	q2, [x1, x4]
               	cmgt	v2.2d, v2.2d, v1.2d
               	sub	v0.2d, v0.2d, v2.2d
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	x4, [x1, x3, lsl #3]
               	cmp	x4, #0x3
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<above_long_i64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	x3, [x1, x3, lsl #3]
               	cmp	x3, #0x3
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<upto_long_i64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	mov	x16, #0x3               // =3
               	dup	v1.2d, x16
               	movi	v0.2d, #0000000000000000
               	ldr	q2, [x1, x4]
               	cmge	v2.2d, v1.2d, v2.2d
               	sub	v0.2d, v0.2d, v2.2d
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	x5, [x1, x3, lsl #3]
               	cmp	x5, #0x3
               	cinc	x2, x2, le
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<upto_long_i64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	x3, [x1, x3, lsl #3]
               	cmp	x3, #0x3
               	cinc	x2, x2, le
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_short_i64>:
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	and	x4, x2, #0xffff
               	add	x4, x4, #0x1
               	ldr	x5, [x1, x3, lsl #3]
               	cmp	x5, #0x3
               	csel	x2, x4, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xffff
               	ret

<above_short_i64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	and	x4, x2, #0xffff
               	add	x4, x4, #0x1
               	ldr	x3, [x1, x3, lsl #3]
               	cmp	x3, #0x3
               	csel	x2, x4, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xffff
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_char_i64>:
               	sxtb	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	sxtb	x2, w2
               	ldr	x4, [x1, x3, lsl #3]
               	cmp	x4, #0x3
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	sxtb	x0, w2
               	ret

<above_char_i64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtb	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	sxtb	x2, w2
               	ldr	x3, [x1, x3, lsl #3]
               	cmp	x3, #0x3
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	sxtb	x0, w2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_u64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	mov	x16, #0x3               // =3
               	dup	v1.2d, x16
               	movi	v0.2d, #0000000000000000
               	ldr	q2, [x1, x4]
               	cmhi	v2.2d, v2.2d, v1.2d
               	sub	v0.2d, v0.2d, v2.2d
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	x4, [x1, x3, lsl #3]
               	cmp	x4, #0x3
               	cinc	x2, x2, hi
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<above_u64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	x3, [x1, x3, lsl #3]
               	cmp	x3, #0x3
               	cinc	x2, x2, hi
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<upto_u64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	mov	x16, #0x3               // =3
               	dup	v1.2d, x16
               	movi	v0.2d, #0000000000000000
               	ldr	q2, [x1, x4]
               	cmhs	v2.2d, v1.2d, v2.2d
               	sub	v0.2d, v0.2d, v2.2d
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	x5, [x1, x3, lsl #3]
               	cmp	x5, #0x3
               	cinc	x2, x2, ls
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<upto_u64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	x3, [x1, x3, lsl #3]
               	cmp	x3, #0x3
               	cinc	x2, x2, ls
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_int_u64>:
               	sxtw	x0, w0
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	mov	x16, #0x3               // =3
               	dup	v1.2d, x16
               	movi	v0.2d, #0000000000000000
               	ldr	q2, [x1, x4]
               	cmhi	v2.2d, v2.2d, v1.2d
               	sub	v0.2d, v0.2d, v2.2d
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	x4, [x1, x3, lsl #3]
               	cmp	x4, #0x3
               	cinc	x2, x2, hi
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<above_int_u64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	x3, [x1, x3, lsl #3]
               	cmp	x3, #0x3
               	cinc	x2, x2, hi
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<upto_int_u64>:
               	sxtw	x0, w0
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	mov	x16, #0x3               // =3
               	dup	v1.2d, x16
               	movi	v0.2d, #0000000000000000
               	ldr	q2, [x1, x4]
               	cmhs	v2.2d, v1.2d, v2.2d
               	sub	v0.2d, v0.2d, v2.2d
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	x4, [x1, x3, lsl #3]
               	cmp	x4, #0x3
               	cinc	x2, x2, ls
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<upto_int_u64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	x3, [x1, x3, lsl #3]
               	cmp	x3, #0x3
               	cinc	x2, x2, ls
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_long_u64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	mov	x16, #0x3               // =3
               	dup	v1.2d, x16
               	movi	v0.2d, #0000000000000000
               	ldr	q2, [x1, x4]
               	cmhi	v2.2d, v2.2d, v1.2d
               	sub	v0.2d, v0.2d, v2.2d
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	x4, [x1, x3, lsl #3]
               	cmp	x4, #0x3
               	cinc	x2, x2, hi
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<above_long_u64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	x3, [x1, x3, lsl #3]
               	cmp	x3, #0x3
               	cinc	x2, x2, hi
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<upto_long_u64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	mov	x16, #0x3               // =3
               	dup	v1.2d, x16
               	movi	v0.2d, #0000000000000000
               	ldr	q2, [x1, x4]
               	cmhs	v2.2d, v1.2d, v2.2d
               	sub	v0.2d, v0.2d, v2.2d
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	x5, [x1, x3, lsl #3]
               	cmp	x5, #0x3
               	cinc	x2, x2, ls
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<upto_long_u64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	x3, [x1, x3, lsl #3]
               	cmp	x3, #0x3
               	cinc	x2, x2, ls
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_short_u64>:
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	and	x4, x2, #0xffff
               	add	x4, x4, #0x1
               	ldr	x5, [x1, x3, lsl #3]
               	cmp	x5, #0x3
               	csel	x2, x4, x2, hi
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xffff
               	ret

<above_short_u64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	and	x4, x2, #0xffff
               	add	x4, x4, #0x1
               	ldr	x3, [x1, x3, lsl #3]
               	cmp	x3, #0x3
               	csel	x2, x4, x2, hi
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xffff
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_char_u64>:
               	sxtb	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	sxtb	x2, w2
               	ldr	x4, [x1, x3, lsl #3]
               	cmp	x4, #0x3
               	cinc	x2, x2, hi
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	sxtb	x0, w2
               	ret

<above_char_u64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtb	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	sxtb	x2, w2
               	ldr	x3, [x1, x3, lsl #3]
               	cmp	x3, #0x3
               	cinc	x2, x2, hi
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	sxtb	x0, w2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_f32>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	fmov	s1, #3.00000000
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	fmov	s0, #3.00000000
               	dup	v2.4s, v0.s[0]
               	movi	v0.2d, #0000000000000000
               	ldr	q3, [x1, x4]
               	fcmgt	v3.4s, v3.4s, v2.4s
               	sub	v0.4s, v0.4s, v3.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	addv	s0, v0.4s
               	mov	w4, v0.s[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	s0, [x1, x3, lsl #2]
               	fcmpe	s0, s1
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<above_f32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	fmov	s0, #3.00000000
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	s1, [x1, x3, lsl #2]
               	fcmpe	s1, s0
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<upto_f32>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	fmov	s1, #3.00000000
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	fmov	s0, #3.00000000
               	dup	v2.4s, v0.s[0]
               	movi	v0.2d, #0000000000000000
               	ldr	q3, [x1, x4]
               	fcmge	v3.4s, v2.4s, v3.4s
               	sub	v0.4s, v0.4s, v3.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	addv	s0, v0.4s
               	mov	w4, v0.s[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	s0, [x1, x3, lsl #2]
               	fcmpe	s0, s1
               	cinc	x2, x2, ls
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<upto_f32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	fmov	s0, #3.00000000
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	s1, [x1, x3, lsl #2]
               	fcmpe	s1, s0
               	cinc	x2, x2, ls
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_int_f32>:
               	sxtw	x0, w0
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	fmov	s1, #3.00000000
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	fmov	s0, #3.00000000
               	dup	v2.4s, v0.s[0]
               	movi	v0.2d, #0000000000000000
               	ldr	q3, [x1, x4]
               	fcmgt	v3.4s, v3.4s, v2.4s
               	sub	v0.4s, v0.4s, v3.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	addv	s0, v0.4s
               	mov	w4, v0.s[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	s0, [x1, x3, lsl #2]
               	fcmpe	s0, s1
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<above_int_f32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	fmov	s0, #3.00000000
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	s1, [x1, x3, lsl #2]
               	fcmpe	s1, s0
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<upto_int_f32>:
               	sxtw	x0, w0
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	fmov	s1, #3.00000000
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	fmov	s0, #3.00000000
               	dup	v2.4s, v0.s[0]
               	movi	v3.2d, #0xffffffffffffffff
               	movi	v0.2d, #0000000000000000
               	ldr	q4, [x1, x4]
               	fcmgt	v4.4s, v4.4s, v2.4s
               	eor	v4.16b, v4.16b, v3.16b
               	sub	v0.4s, v0.4s, v4.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	addv	s0, v0.4s
               	mov	w4, v0.s[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	s0, [x1, x3, lsl #2]
               	fcmpe	s0, s1
               	cinc	x2, x2, le
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<upto_int_f32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	fmov	s0, #3.00000000
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	s1, [x1, x3, lsl #2]
               	fcmpe	s1, s0
               	cinc	x2, x2, le
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_long_f32>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	fmov	s1, #3.00000000
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	fmov	s0, #3.00000000
               	dup	v2.4s, v0.s[0]
               	movi	v0.2d, #0000000000000000
               	ldr	q3, [x1, x4]
               	fcmgt	v3.4s, v3.4s, v2.4s
               	sub	v0.4s, v0.4s, v3.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	addv	s0, v0.4s
               	mov	w4, v0.s[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	s0, [x1, x3, lsl #2]
               	fcmpe	s0, s1
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<above_long_f32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	fmov	s0, #3.00000000
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	s1, [x1, x3, lsl #2]
               	fcmpe	s1, s0
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<upto_long_f32>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	fmov	s1, #3.00000000
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	fmov	s0, #3.00000000
               	dup	v2.4s, v0.s[0]
               	movi	v0.2d, #0000000000000000
               	ldr	q3, [x1, x4]
               	fcmge	v3.4s, v2.4s, v3.4s
               	sub	v0.4s, v0.4s, v3.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	addv	s0, v0.4s
               	mov	w4, v0.s[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	s0, [x1, x3, lsl #2]
               	fcmpe	s0, s1
               	cinc	x2, x2, ls
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<upto_long_f32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	fmov	s0, #3.00000000
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	s1, [x1, x3, lsl #2]
               	fcmpe	s1, s0
               	cinc	x2, x2, ls
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_short_f32>:
               	mov	x3, #0x0                // =0
               	fmov	s0, #3.00000000
               	cmp	w3, w0
               	b.ge	<addr>
               	and	x4, x2, #0xffff
               	add	x4, x4, #0x1
               	ldr	s1, [x1, x3, lsl #2]
               	fcmpe	s1, s0
               	csel	x2, x4, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xffff
               	ret

<above_short_f32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	fmov	s0, #3.00000000
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	and	x4, x2, #0xffff
               	add	x4, x4, #0x1
               	ldr	s1, [x1, x3, lsl #2]
               	fcmpe	s1, s0
               	csel	x2, x4, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xffff
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_char_f32>:
               	sxtb	x2, w2
               	mov	x3, #0x0                // =0
               	fmov	s0, #3.00000000
               	cmp	w3, w0
               	b.ge	<addr>
               	sxtb	x2, w2
               	ldr	s1, [x1, x3, lsl #2]
               	fcmpe	s1, s0
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	sxtb	x0, w2
               	ret

<above_char_f32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtb	x2, w2
               	fmov	s0, #3.00000000
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	sxtb	x2, w2
               	ldr	s1, [x1, x3, lsl #2]
               	fcmpe	s1, s0
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	sxtb	x0, w2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_f64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	fmov	d1, #3.00000000
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	fmov	d0, #3.00000000
               	dup	v2.2d, v0.d[0]
               	movi	v0.2d, #0000000000000000
               	ldr	q3, [x1, x4]
               	fcmgt	v3.2d, v3.2d, v2.2d
               	sub	v0.2d, v0.2d, v3.2d
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	ext	v2.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v2.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	d0, [x1, x3, lsl #3]
               	fcmpe	d0, d1
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<above_f64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	fmov	d0, #3.00000000
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	d1, [x1, x3, lsl #3]
               	fcmpe	d1, d0
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<upto_f64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	fmov	d1, #3.00000000
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	fmov	d0, #3.00000000
               	dup	v2.2d, v0.d[0]
               	movi	v0.2d, #0000000000000000
               	ldr	q3, [x1, x4]
               	fcmge	v3.2d, v2.2d, v3.2d
               	sub	v0.2d, v0.2d, v3.2d
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	ext	v2.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v2.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	d0, [x1, x3, lsl #3]
               	fcmpe	d0, d1
               	cinc	x2, x2, ls
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<upto_f64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	fmov	d0, #3.00000000
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	d1, [x1, x3, lsl #3]
               	fcmpe	d1, d0
               	cinc	x2, x2, ls
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_int_f64>:
               	sxtw	x0, w0
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	fmov	d1, #3.00000000
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	fmov	d0, #3.00000000
               	dup	v2.2d, v0.d[0]
               	movi	v0.2d, #0000000000000000
               	ldr	q3, [x1, x4]
               	fcmgt	v3.2d, v3.2d, v2.2d
               	sub	v0.2d, v0.2d, v3.2d
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	ext	v2.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v2.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	d0, [x1, x3, lsl #3]
               	fcmpe	d0, d1
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<above_int_f64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	fmov	d0, #3.00000000
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	d1, [x1, x3, lsl #3]
               	fcmpe	d1, d0
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<upto_int_f64>:
               	sxtw	x0, w0
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	fmov	d1, #3.00000000
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	fmov	d0, #3.00000000
               	dup	v2.2d, v0.d[0]
               	movi	v3.2d, #0xffffffffffffffff
               	movi	v0.2d, #0000000000000000
               	ldr	q4, [x1, x4]
               	fcmgt	v4.2d, v4.2d, v2.2d
               	eor	v4.16b, v4.16b, v3.16b
               	sub	v0.2d, v0.2d, v4.2d
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	ext	v2.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v2.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	d0, [x1, x3, lsl #3]
               	fcmpe	d0, d1
               	cinc	x2, x2, le
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<upto_int_f64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	fmov	d0, #3.00000000
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	d1, [x1, x3, lsl #3]
               	fcmpe	d1, d0
               	cinc	x2, x2, le
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_long_f64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	fmov	d1, #3.00000000
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	fmov	d0, #3.00000000
               	dup	v2.2d, v0.d[0]
               	movi	v0.2d, #0000000000000000
               	ldr	q3, [x1, x4]
               	fcmgt	v3.2d, v3.2d, v2.2d
               	sub	v0.2d, v0.2d, v3.2d
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	ext	v2.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v2.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	d0, [x1, x3, lsl #3]
               	fcmpe	d0, d1
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<above_long_f64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	fmov	d0, #3.00000000
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	d1, [x1, x3, lsl #3]
               	fcmpe	d1, d0
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<upto_long_f64>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	fmov	d1, #3.00000000
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	fmov	d0, #3.00000000
               	dup	v2.2d, v0.d[0]
               	movi	v0.2d, #0000000000000000
               	ldr	q3, [x1, x4]
               	fcmge	v3.2d, v2.2d, v3.2d
               	sub	v0.2d, v0.2d, v3.2d
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	ext	v2.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v2.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	d0, [x1, x3, lsl #3]
               	fcmpe	d0, d1
               	cinc	x2, x2, ls
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<upto_long_f64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	fmov	d0, #3.00000000
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	d1, [x1, x3, lsl #3]
               	fcmpe	d1, d0
               	cinc	x2, x2, ls
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_short_f64>:
               	mov	x3, #0x0                // =0
               	fmov	d0, #3.00000000
               	cmp	w3, w0
               	b.ge	<addr>
               	and	x4, x2, #0xffff
               	add	x4, x4, #0x1
               	ldr	d1, [x1, x3, lsl #3]
               	fcmpe	d1, d0
               	csel	x2, x4, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xffff
               	ret

<above_short_f64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	fmov	d0, #3.00000000
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	and	x4, x2, #0xffff
               	add	x4, x4, #0x1
               	ldr	d1, [x1, x3, lsl #3]
               	fcmpe	d1, d0
               	csel	x2, x4, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	and	x0, x2, #0xffff
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_char_f64>:
               	sxtb	x2, w2
               	mov	x3, #0x0                // =0
               	fmov	d0, #3.00000000
               	cmp	w3, w0
               	b.ge	<addr>
               	sxtb	x2, w2
               	ldr	d1, [x1, x3, lsl #3]
               	fcmpe	d1, d0
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	sxtb	x0, w2
               	ret

<above_char_f64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtb	x2, w2
               	fmov	d0, #3.00000000
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	sxtb	x2, w2
               	ldr	d1, [x1, x3, lsl #3]
               	fcmpe	d1, d0
               	cinc	x2, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	sxtb	x0, w2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<zeros_f32>:
               	sxtw	x0, w0
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	fmov	s2, #1.00000000
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	fmov	s0, #1.00000000
               	dup	v3.4s, v0.s[0]
               	movi	v4.2d, #0xffffffffffffffff
               	movi	v0.2d, #0000000000000000
               	ldr	q1, [x1, x4]
               	fdiv	v1.4s, v1.4s, v1.4s
               	fcmge	v1.4s, v1.4s, v3.4s
               	eor	v1.16b, v1.16b, v4.16b
               	sub	v0.4s, v0.4s, v1.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	addv	s0, v0.4s
               	mov	w4, v0.s[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	s0, [x1, x3, lsl #2]
               	fdiv	s0, s0, s0
               	fcmpe	s0, s2
               	cinc	x2, x2, lt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<zeros_f32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	fmov	s1, #1.00000000
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	s0, [x1, x3, lsl #2]
               	fdiv	s0, s0, s0
               	fcmpe	s0, s1
               	cinc	x2, x2, lt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<zeros_f64>:
               	sxtw	x0, w0
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	fmov	d2, #1.00000000
               	cmp	w0, #0x4
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffe
               	lsl	x5, x3, #3
               	mov	x4, #0x0                // =0
               	fmov	d0, #1.00000000
               	dup	v3.2d, v0.d[0]
               	movi	v4.2d, #0xffffffffffffffff
               	movi	v0.2d, #0000000000000000
               	ldr	q1, [x1, x4]
               	fdiv	v1.2d, v1.2d, v1.2d
               	fcmge	v1.2d, v1.2d, v3.2d
               	eor	v1.16b, v1.16b, v4.16b
               	sub	v0.2d, v0.2d, v1.2d
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	d0, [x1, x3, lsl #3]
               	fdiv	d0, d0, d0
               	fcmpe	d0, d2
               	cinc	x2, x2, lt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<zeros_f64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	fmov	d1, #1.00000000
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldr	d0, [x1, x3, lsl #3]
               	fdiv	d0, d0, d0
               	fcmpe	d0, d1
               	cinc	x2, x2, lt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<nonzeros_i32>:
               	sxtw	x0, w0
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	movi	v1.2d, #0000000000000000
               	movi	v2.2d, #0xffffffffffffffff
               	mov	v0.16b, v1.16b
               	ldr	q3, [x1, x4]
               	cmeq	v3.4s, v3.4s, v1.4s
               	eor	v3.16b, v3.16b, v2.16b
               	sub	v0.4s, v0.4s, v3.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	addv	s0, v0.4s
               	mov	w4, v0.s[0]
               	add	x2, x2, x4
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsw	x4, [x1, x3, lsl #2]
               	cmp	x4, #0x0
               	cinc	x2, x2, ne
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<nonzeros_i32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsw	x3, [x1, x3, lsl #2]
               	cmp	x3, #0x0
               	cinc	x2, x2, ne
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<pairs_i32>:
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	sub	x4, x0, #0x1
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsw	x5, [x1, x3, lsl #2]
               	sub	x6, x4, x3
               	ldrsw	x6, [x1, w6, sxtw #2]
               	cmp	w5, w6
               	cinc	x2, x2, lt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<pairs_i32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	sub	x4, x0, #0x1
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsw	x5, [x1, x3, lsl #2]
               	sub	x3, x4, x3
               	ldrsw	x3, [x1, w3, sxtw #2]
               	cmp	w5, w3
               	cinc	x2, x2, lt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<twos_i32>:
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	add	x4, x2, #0x2
               	ldrsw	x5, [x1, x3, lsl #2]
               	cmp	w5, #0x3
               	csel	x2, x4, x2, gt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<twos_i32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	add	x4, x2, #0x2
               	ldrsw	x3, [x1, x3, lsl #2]
               	cmp	w3, #0x3
               	csel	x2, x4, x2, gt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<below_start_i32>:
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsw	x5, [x1, x3, lsl #2]
               	cmp	w5, w2
               	cinc	x2, x2, lt
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<below_start_i32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsw	x3, [x1, x3, lsl #2]
               	cmp	w3, w2
               	cinc	x2, x2, lt
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<wide_count>:
               	mov	x3, #0x0                // =0
               	cmp	x3, x0
               	b.hs	<addr>
               	ldrsw	x4, [x1, x3, lsl #2]
               	cmp	w4, #0x3
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	x3, x0
               	b.lo	<addr>
               	mov	x0, x2
               	ret

<low_count>:
               	mov	x3, #0x0                // =0
               	cmp	x0, #0x8
               	b.lo	<addr>
               	and	x3, x0, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	movi	v1.4s, #0x3
               	movi	v0.2d, #0000000000000000
               	ldr	q2, [x1, x4]
               	cmgt	v2.4s, v2.4s, v1.4s
               	sub	v0.4s, v0.4s, v2.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	addv	s0, v0.4s
               	mov	w4, v0.s[0]
               	add	x2, x2, x4
               	cmp	x3, x0
               	b.hs	<addr>
               	ldrsw	x4, [x1, x3, lsl #2]
               	cmp	w4, #0x3
               	cinc	x2, x2, gt
               	add	x3, x3, #0x1
               	cmp	x3, x0
               	b.lo	<addr>
               	mov	x0, x2
               	ret

<last_unequal_i32>:
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsw	x4, [x1, x3, lsl #2]
               	cmp	w4, w2
               	csel	x2, x4, x2, ne
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<last_unequal_i32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x2, w2
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsw	x3, [x1, x3, lsl #2]
               	cmp	w3, w2
               	csel	x2, x3, x2, ne
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<half_largest_i32>:
               	mov	x3, #0x0                // =0
               	b	<addr>
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsw	x4, [x1, x3, lsl #2]
               	cmp	w4, w2
               	b.le	<addr>
               	add	x2, x4, x4, lsr #63
               	asr	x2, x2, #1
               	b	<addr>
               	mov	x0, x2
               	ret

<half_largest_i32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsw	x3, [x1, x3, lsl #2]
               	cmp	w3, w2
               	b.le	<addr>
               	add	x2, x3, x3, lsr #63
               	asr	x2, x2, #1
               	b	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<range_i32>:
               	sxtw	x0, w0
               	ldrsw	x3, [x1]
               	mov	x2, #0x1                // =1
               	cmp	w0, #0x1
               	cset	x5, gt
               	sub	x4, x0, #0x1
               	cmp	x4, #0x8
               	cset	x6, hs
               	and	x5, x5, x6
               	cbz	x5, <addr>
               	and	x2, x4, #0xfffffffffffffffc
               	lsl	x5, x2, #2
               	add	x6, x1, #0x4
               	add	x2, x2, #0x1
               	mov	x4, #0x0                // =0
               	movi	v0.4s, #0x80, lsl #24
               	mvni	v1.4s, #0x80, lsl #24
               	ldr	q2, [x6, x4]
               	smax	v0.4s, v0.4s, v2.4s
               	smin	v1.4s, v1.4s, v2.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	smaxv	s0, v0.4s
               	smov	x4, v0.s[0]
               	cmp	w4, w3
               	csel	x5, x4, x3, gt
               	sminv	s0, v1.4s
               	smov	x4, v0.s[0]
               	cmp	w4, w3
               	csel	x4, x4, x3, lt
               	mov	x3, x5
               	cmp	w2, w0
               	b.ge	<addr>
               	ldrsw	x5, [x1, x2, lsl #2]
               	cmp	w5, w4
               	csel	x4, x5, x4, lt
               	cmp	w5, w3
               	csel	x3, x5, x3, gt
               	add	x2, x2, #0x1
               	cmp	w2, w0
               	b.lt	<addr>
               	sub	x0, x3, x4
               	ret
               	mov	x4, x3
               	b	<addr>

<highs_i32>:
               	mov	x5, x0
               	mov	x0, #-0x3e8             // =-1000
               	mov	x3, #0x0                // =0
               	cmp	w3, w5
               	b.ge	<addr>
               	ldrsw	x4, [x1, x3, lsl #2]
               	cmp	w4, w0
               	csel	x0, x4, x0, gt
               	str	w0, [x2, x3, lsl #2]
               	add	x3, x3, #0x1
               	cmp	w3, w5
               	b.lt	<addr>
               	ret

<where_i32>:
               	mov	x6, x0
               	mov	x3, #-0x3e8             // =-1000
               	mov	x0, #-0x1               // =-1
               	mov	x2, #0x0                // =0
               	cmp	w2, w6
               	b.ge	<addr>
               	ldrsw	x4, [x1, x2, lsl #2]
               	cmp	w4, w3
               	csel	x0, x2, x0, gt
               	csel	x3, x4, x3, gt
               	add	x2, x2, #0x1
               	cmp	w2, w6
               	b.lt	<addr>
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x380
               	stp	x20, x21, [sp]
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	mov	x23, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strb	w1, [x4, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x330
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x22, [x0, x21, lsl #3]
               	sxtb	x25, w22
               	mov	x0, x23
               	mov	x2, x22
               	add	x1, sp, #0x330
               	bl	<addr>
               	sxtb	x24, w0
               	mov	x0, x23
               	mov	x2, x22
               	add	x1, sp, #0x330
               	bl	<addr>
               	sxtb	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x23, x23, #0x1
               	cmp	w23, #0x46
               	b.le	<addr>
               	mov	x23, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strb	w1, [x4, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x330
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x22, [x0, x21, lsl #3]
               	sxtb	x25, w22
               	mov	x0, x23
               	mov	x2, x22
               	add	x1, sp, #0x330
               	bl	<addr>
               	sxtb	x24, w0
               	mov	x0, x23
               	mov	x2, x22
               	add	x1, sp, #0x330
               	bl	<addr>
               	sxtb	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x23, x23, #0x1
               	cmp	w23, #0x46
               	b.le	<addr>
               	mov	x23, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strb	w1, [x4, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x330
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x22, [x0, x21, lsl #3]
               	sxtb	x25, w22
               	mov	x0, x23
               	mov	x2, x22
               	add	x1, sp, #0x330
               	bl	<addr>
               	sxtb	x24, w0
               	mov	x0, x23
               	mov	x2, x22
               	add	x1, sp, #0x330
               	bl	<addr>
               	sxtb	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x23, x23, #0x1
               	cmp	w23, #0x46
               	b.le	<addr>
               	mov	x23, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strb	w1, [x4, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x330
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x22, [x0, x21, lsl #3]
               	sxtb	x25, w22
               	mov	x0, x23
               	mov	x2, x22
               	add	x1, sp, #0x330
               	bl	<addr>
               	sxtb	x24, w0
               	mov	x0, x23
               	mov	x2, x22
               	add	x1, sp, #0x330
               	bl	<addr>
               	sxtb	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x23, x23, #0x1
               	cmp	w23, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strb	w1, [x4, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x330
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	and	x23, x0, #0xff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	and	x24, x0, #0xff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	and	x4, x0, #0xff
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strb	w1, [x4, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x330
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	and	x23, x0, #0xff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	and	x24, x0, #0xff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	and	x4, x0, #0xff
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strb	w1, [x4, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x330
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	and	x23, x0, #0xff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	and	x24, x0, #0xff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	and	x4, x0, #0xff
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strb	w1, [x4, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x330
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	and	x23, x0, #0xff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	and	x24, x0, #0xff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	and	x4, x0, #0xff
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strh	w1, [x4, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x2e8
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	sxth	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	sxth	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	sxth	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strh	w1, [x4, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x2e8
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	sxth	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	sxth	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	sxth	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strh	w1, [x4, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x2e8
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	sxth	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	sxth	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	sxth	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strh	w1, [x4, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x2e8
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	sxth	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	sxth	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	sxth	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strh	w1, [x4, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x2e8
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	and	x23, x0, #0xffff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	and	x24, x0, #0xffff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	and	x4, x0, #0xffff
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strh	w1, [x4, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x2e8
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	and	x23, x0, #0xffff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	and	x24, x0, #0xffff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	and	x4, x0, #0xffff
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strh	w1, [x4, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x2e8
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	and	x23, x0, #0xffff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	and	x24, x0, #0xffff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	and	x4, x0, #0xffff
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strh	w1, [x4, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x2e8
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	and	x23, x0, #0xffff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	and	x24, x0, #0xffff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	and	x4, x0, #0xffff
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	sxtw	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	sxtw	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	sxtw	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	sxtw	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	cmp	w24, w0
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	cmp	w24, w0
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	cmp	w24, w0
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	cmp	w24, w0
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	x1, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x4, x0
               	cmp	x24, x4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	x1, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x4, x0
               	cmp	x24, x4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	x1, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x4, x0
               	cmp	x24, x4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	x1, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x4, x0
               	cmp	x24, x4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	x1, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x4, x0
               	cmp	x24, x4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	x1, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x4, x0
               	cmp	x24, x4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	x1, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x4, x0
               	cmp	x24, x4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	x1, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x4, x0
               	cmp	x24, x4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strb	w1, [x4, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x330
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	cmp	w24, w0
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strb	w1, [x4, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x330
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	cmp	w24, w0
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strb	w1, [x4, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x330
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	add	x0, x0, x0, lsr #63
               	asr	x23, x0, #1
               	sxtw	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strb	w1, [x4, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x330
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	add	x0, x0, x0, lsr #63
               	asr	x23, x0, #1
               	sxtw	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strb	w1, [x4, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x330
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	mov	x4, x0
               	cmp	x24, x4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strb	w1, [x4, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x330
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	mov	x4, x0
               	cmp	x24, x4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strb	w1, [x4, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x330
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	and	x23, x0, #0xffff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	and	x24, x0, #0xffff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	and	x4, x0, #0xffff
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strb	w1, [x4, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x330
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	sxtb	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	sxtb	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	sxtb	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strb	w1, [x4, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x330
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	cmp	w24, w0
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strb	w1, [x4, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x330
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	cmp	w24, w0
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strb	w1, [x4, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x330
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	add	x0, x0, x0, lsr #63
               	asr	x23, x0, #1
               	sxtw	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strb	w1, [x4, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x330
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	add	x0, x0, x0, lsr #63
               	asr	x23, x0, #1
               	sxtw	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strb	w1, [x4, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x330
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	mov	x4, x0
               	cmp	x24, x4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strb	w1, [x4, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x330
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	mov	x4, x0
               	cmp	x24, x4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strb	w1, [x4, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x330
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	and	x23, x0, #0xffff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	and	x24, x0, #0xffff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	and	x4, x0, #0xffff
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strb	w1, [x4, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x330
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	sxtb	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	sxtb	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	sxtb	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strh	w1, [x4, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x2e8
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	cmp	w24, w0
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strh	w1, [x4, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x2e8
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	cmp	w24, w0
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strh	w1, [x4, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x2e8
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	add	x0, x0, x0, lsr #63
               	asr	x23, x0, #1
               	sxtw	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strh	w1, [x4, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x2e8
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	add	x0, x0, x0, lsr #63
               	asr	x23, x0, #1
               	sxtw	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strh	w1, [x4, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x2e8
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	mov	x4, x0
               	cmp	x24, x4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strh	w1, [x4, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x2e8
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	mov	x4, x0
               	cmp	x24, x4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strh	w1, [x4, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x2e8
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	and	x23, x0, #0xffff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	and	x24, x0, #0xffff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	and	x4, x0, #0xffff
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strh	w1, [x4, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x2e8
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	sxtb	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	sxtb	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	sxtb	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strh	w1, [x4, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x2e8
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	cmp	w24, w0
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strh	w1, [x4, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x2e8
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	cmp	w24, w0
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strh	w1, [x4, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x2e8
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	add	x0, x0, x0, lsr #63
               	asr	x23, x0, #1
               	sxtw	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strh	w1, [x4, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x2e8
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	add	x0, x0, x0, lsr #63
               	asr	x23, x0, #1
               	sxtw	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strh	w1, [x4, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x2e8
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	mov	x4, x0
               	cmp	x24, x4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strh	w1, [x4, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x2e8
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	mov	x4, x0
               	cmp	x24, x4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strh	w1, [x4, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x2e8
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	and	x23, x0, #0xffff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	and	x24, x0, #0xffff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	and	x4, x0, #0xffff
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strh	w1, [x4, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x2e8
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	sxtb	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	sxtb	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	sxtb	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	cmp	w24, w0
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	cmp	w24, w0
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	add	x0, x0, x0, lsr #63
               	asr	x23, x0, #1
               	sxtw	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	add	x0, x0, x0, lsr #63
               	asr	x23, x0, #1
               	sxtw	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	mov	x4, x0
               	cmp	x24, x4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	mov	x4, x0
               	cmp	x24, x4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	and	x23, x0, #0xffff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	and	x24, x0, #0xffff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	and	x4, x0, #0xffff
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	sxtb	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtb	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtb	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	cmp	w24, w0
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	cmp	w24, w0
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	add	x0, x0, x0, lsr #63
               	asr	x23, x0, #1
               	sxtw	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	add	x0, x0, x0, lsr #63
               	asr	x23, x0, #1
               	sxtw	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	mov	x4, x0
               	cmp	x24, x4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	mov	x4, x0
               	cmp	x24, x4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	and	x23, x0, #0xffff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	and	x24, x0, #0xffff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	and	x4, x0, #0xffff
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	sxtb	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtb	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtb	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	x1, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	cmp	w24, w0
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	x1, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	cmp	w24, w0
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	x1, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	add	x0, x0, x0, lsr #63
               	asr	x23, x0, #1
               	sxtw	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	x1, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	add	x0, x0, x0, lsr #63
               	asr	x23, x0, #1
               	sxtw	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	x1, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x4, x0
               	cmp	x24, x4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	x1, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x4, x0
               	cmp	x24, x4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	x1, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	and	x23, x0, #0xffff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	and	x24, x0, #0xffff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	and	x4, x0, #0xffff
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	x1, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	sxtb	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	sxtb	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	sxtb	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	x1, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	cmp	w24, w0
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	x1, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	cmp	w24, w0
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	x1, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	add	x0, x0, x0, lsr #63
               	asr	x23, x0, #1
               	sxtw	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	x1, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	add	x0, x0, x0, lsr #63
               	asr	x23, x0, #1
               	sxtw	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	x1, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x4, x0
               	cmp	x24, x4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	x1, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x4, x0
               	cmp	x24, x4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	x1, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	and	x23, x0, #0xffff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	and	x24, x0, #0xffff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	and	x4, x0, #0xffff
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	x1, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	sxtb	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	sxtb	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	sxtb	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	scvtf	s0, x1
               	str	s0, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	cmp	w24, w0
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	scvtf	s0, x1
               	str	s0, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	cmp	w24, w0
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	scvtf	s0, x1
               	str	s0, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	add	x0, x0, x0, lsr #63
               	asr	x23, x0, #1
               	sxtw	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	scvtf	s0, x1
               	str	s0, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	add	x0, x0, x0, lsr #63
               	asr	x23, x0, #1
               	sxtw	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	scvtf	s0, x1
               	str	s0, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	mov	x4, x0
               	cmp	x24, x4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	scvtf	s0, x1
               	str	s0, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	mov	x4, x0
               	cmp	x24, x4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	scvtf	s0, x1
               	str	s0, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	and	x23, x0, #0xffff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	and	x24, x0, #0xffff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	and	x4, x0, #0xffff
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	scvtf	s0, x1
               	str	s0, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	sxtb	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtb	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtb	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	scvtf	d0, x1
               	str	d0, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	cmp	w24, w0
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	scvtf	d0, x1
               	str	d0, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	cmp	w24, w0
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	scvtf	d0, x1
               	str	d0, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	add	x0, x0, x0, lsr #63
               	asr	x23, x0, #1
               	sxtw	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	scvtf	d0, x1
               	str	d0, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	add	x0, x0, x0, lsr #63
               	asr	x23, x0, #1
               	sxtw	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	scvtf	d0, x1
               	str	d0, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x4, x0
               	cmp	x24, x4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	scvtf	d0, x1
               	str	d0, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	mov	x4, x0
               	cmp	x24, x4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	scvtf	d0, x1
               	str	d0, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, x21, lsl #3]
               	and	x23, x0, #0xffff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	and	x24, x0, #0xffff
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	and	x4, x0, #0xffff
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	scvtf	d0, x1
               	str	d0, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	sxtb	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	sxtb	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x148
               	bl	<addr>
               	sxtb	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x23, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x7f2d            // =32557
               	movk	x21, #0x4c95, lsl #16
               	movk	x21, #0xf42d, lsl #32
               	movk	x21, #0x5851, lsl #48
               	mov	x22, #0x0               // =0
               	tst	x22, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	scvtf	s0, x1
               	str	s0, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mul	x3, x3, x21
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mul	x3, x3, x21
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mul	x3, x3, x21
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	mov	x0, x23
               	mov	x2, x22
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x23
               	mov	x2, x22
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0xc
               	b.lt	<addr>
               	add	x23, x23, #0x1
               	cmp	w23, #0x46
               	b.le	<addr>
               	mov	x23, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x7f2d            // =32557
               	movk	x21, #0x4c95, lsl #16
               	movk	x21, #0xf42d, lsl #32
               	movk	x21, #0x5851, lsl #48
               	mov	x22, #0x0               // =0
               	tst	x22, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	scvtf	d0, x1
               	str	d0, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x148
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mul	x3, x3, x21
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mul	x3, x3, x21
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mul	x3, x3, x21
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	mov	x0, x23
               	mov	x2, x22
               	add	x1, sp, #0x148
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x23
               	mov	x2, x22
               	add	x1, sp, #0x148
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0xc
               	b.lt	<addr>
               	add	x23, x23, #0x1
               	cmp	w23, #0x46
               	b.le	<addr>
               	mov	x23, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x7f2d            // =32557
               	movk	x21, #0x4c95, lsl #16
               	movk	x21, #0xf42d, lsl #32
               	movk	x21, #0x5851, lsl #48
               	mov	x22, #0x0               // =0
               	tst	x22, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mul	x3, x3, x21
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mul	x3, x3, x21
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mul	x3, x3, x21
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	mov	x0, x23
               	mov	x2, x22
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x23
               	mov	x2, x22
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0xc
               	b.lt	<addr>
               	add	x23, x23, #0x1
               	cmp	w23, #0x46
               	b.le	<addr>
               	mov	x23, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x7f2d            // =32557
               	movk	x21, #0x4c95, lsl #16
               	movk	x21, #0xf42d, lsl #32
               	movk	x21, #0x5851, lsl #48
               	mov	x22, #0x0               // =0
               	tst	x22, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mul	x3, x3, x21
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mul	x3, x3, x21
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mul	x3, x3, x21
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	mov	x0, x23
               	mov	x2, x22
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x23
               	mov	x2, x22
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0xc
               	b.lt	<addr>
               	add	x23, x23, #0x1
               	cmp	w23, #0x46
               	b.le	<addr>
               	mov	x23, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x7f2d            // =32557
               	movk	x21, #0x4c95, lsl #16
               	movk	x21, #0xf42d, lsl #32
               	movk	x21, #0x5851, lsl #48
               	mov	x22, #0x0               // =0
               	tst	x22, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mul	x3, x3, x21
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mul	x3, x3, x21
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mul	x3, x3, x21
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	mov	x0, x23
               	mov	x2, x22
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x23
               	mov	x2, x22
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0xc
               	b.lt	<addr>
               	add	x23, x23, #0x1
               	cmp	w23, #0x46
               	b.le	<addr>
               	mov	x23, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x7f2d            // =32557
               	movk	x21, #0x4c95, lsl #16
               	movk	x21, #0xf42d, lsl #32
               	movk	x21, #0x5851, lsl #48
               	mov	x22, #0x0               // =0
               	tst	x22, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mul	x3, x3, x21
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mul	x3, x3, x21
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mul	x3, x3, x21
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	mov	x0, x23
               	mov	x2, x22
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x23
               	mov	x2, x22
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0xc
               	b.lt	<addr>
               	add	x23, x23, #0x1
               	cmp	w23, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strh	w1, [x4, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x2e8
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	sxtw	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x2e8
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strb	w1, [x4, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x330
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	sxtw	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x330
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	mov	x4, x0
               	cmp	x24, x4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	sxtw	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #-0x1              // =-1
               	mov	x20, #0x814f            // =33103
               	movk	x20, #0xf767, lsl #16
               	movk	x20, #0x7b7e, lsl #32
               	movk	x20, #0x1405, lsl #48
               	mov	x21, #0x0               // =0
               	tst	x21, #0x1
               	mov	x16, #0xc8              // =200
               	csel	x2, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.ge	<addr>
               	add	x4, sp, #0x260
               	cbz	x2, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	lsr	x1, x3, #21
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	sub	x1, x1, #0x64
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	lsr	x5, x3, #21
               	lsl	x5, x5, #20
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	add	x3, x3, x20
               	str	x3, [x1, #0x10]
               	eor	x1, x5, x3, lsr #21
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x23, [x0, x21, lsl #3]
               	sxtw	x25, w23
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x22
               	mov	x2, x23
               	add	x1, sp, #0x260
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w24, w4
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0xc
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x0, #0x0                // =0
               	mov	x2, #0x25               // =37
               	mov	x3, #0x65               // =101
               	mov	x4, #0xdf0d             // =57101
               	movk	x4, #0x288, lsl #16
               	add	x5, sp, #0x30
               	mul	x1, x0, x2
               	add	x1, x1, #0xb
               	mul	x6, x1, x4
               	lsr	x6, x6, #32
               	msub	x1, x6, x3, x1
               	sub	x1, x1, #0x32
               	str	w1, [x5, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x46
               	b.lt	<addr>
               	mov	x21, #0x1               // =1
               	mov	x22, #0x0               // =0
               	ldrsw	x20, [sp, #0x30]
               	add	x24, sp, #0x260
               	mov	x0, x21
               	mov	x2, x24
               	add	x1, sp, #0x30
               	bl	<addr>
               	str	wzr, [sp, #0x378]
               	mov	x23, x20
               	b	<addr>
               	ldrsw	x1, [sp, #0x378]
               	add	x0, sp, #0x30
               	ldrsw	x0, [x0, x1, lsl #2]
               	cmp	w0, w23
               	csel	x23, x0, x23, lt
               	cmp	w0, w20
               	csel	x22, x1, x22, gt
               	csel	x20, x0, x20, gt
               	ldrsw	x0, [x24, x1, lsl #2]
               	cmp	w0, w20
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x378]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0x378]
               	ldrsw	x0, [sp, #0x378]
               	cmp	w0, w21
               	b.lt	<addr>
               	mov	x0, x21
               	add	x1, sp, #0x30
               	bl	<addr>
               	sub	x1, x20, x23
               	cmp	w0, w1
               	b.ne	<addr>
               	mov	x0, x21
               	add	x1, sp, #0x30
               	bl	<addr>
               	cmp	w0, w22
               	b.ne	<addr>
               	mov	x0, x21
               	add	x1, sp, #0x30
               	mov	x2, #0xfffffffe         // =4294967294
               	bl	<addr>
               	mov	x20, x0
               	mov	x0, x21
               	add	x1, sp, #0x30
               	mov	x2, #0xfffffffe         // =4294967294
               	bl	<addr>
               	cmp	x0, x20
               	b.ne	<addr>
               	mov	x0, x21
               	add	x1, sp, #0x30
               	mov	x2, #0xfffffffe         // =4294967294
               	bl	<addr>
               	cmp	w0, w20
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x46
               	b.le	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x6                // =6
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x5                // =5
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x4                // =4
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3                // =3
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2                // =2
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x23
               	mov	x3, x24
               	mov	x2, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x23
               	mov	x3, x24
               	mov	x2, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x23
               	mov	x3, x24
               	mov	x2, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x23
               	mov	x3, x24
               	mov	x2, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x23
               	mov	x3, x24
               	mov	x2, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x23
               	mov	x3, x24
               	mov	x2, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	w2, w23
               	mov	w3, w24
               	mov	w4, w0
               	mov	x1, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	w2, w23
               	mov	w3, w24
               	mov	w4, w0
               	mov	x1, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	w2, w23
               	mov	w3, w24
               	mov	w4, w0
               	mov	x1, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	w2, w23
               	mov	w3, w24
               	mov	w4, w0
               	mov	x1, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	w2, w23
               	mov	w3, w24
               	mov	w4, w0
               	mov	x1, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	w2, w23
               	mov	w3, w24
               	mov	w4, w0
               	mov	x1, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	w2, w23
               	mov	w3, w24
               	mov	w4, w0
               	mov	x1, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	w2, w23
               	mov	w3, w24
               	mov	w4, w0
               	mov	x1, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	w2, w23
               	mov	w3, w24
               	mov	w4, w0
               	mov	x1, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	w2, w23
               	mov	w3, w24
               	mov	w4, w0
               	mov	x1, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	w2, w23
               	mov	w3, w24
               	mov	w4, w0
               	mov	x1, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	w2, w23
               	mov	w3, w24
               	mov	w4, w0
               	mov	x1, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	w2, w23
               	mov	w3, w24
               	mov	w4, w0
               	mov	x1, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	w2, w23
               	mov	w3, w24
               	mov	w4, w0
               	mov	x1, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	w2, w23
               	mov	w3, w24
               	mov	w4, w0
               	mov	x1, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	w2, w23
               	mov	w3, w24
               	mov	w4, w0
               	mov	x1, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	w2, w23
               	mov	w3, w24
               	mov	w4, w0
               	mov	x1, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	w2, w23
               	mov	w3, w24
               	mov	w4, w0
               	mov	x1, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	w2, w23
               	mov	w3, w24
               	mov	w4, w0
               	mov	x1, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	w2, w23
               	mov	w3, w24
               	mov	w4, w0
               	mov	x1, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	w2, w23
               	mov	w3, w24
               	mov	w4, w0
               	mov	x1, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	w2, w23
               	mov	w3, w24
               	mov	w4, w0
               	mov	x1, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	w2, w23
               	mov	w3, w24
               	mov	w4, w0
               	mov	x1, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	w2, w23
               	mov	w3, w24
               	mov	w4, w0
               	mov	x1, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x22
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x23
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x23
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x23
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x23
               	mov	x3, x24
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x380
               	ldp	x29, x30, [sp], #0x10
               	ret
