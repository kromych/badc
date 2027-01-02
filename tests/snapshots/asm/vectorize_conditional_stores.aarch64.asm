
vectorize_conditional_stores.aarch64:	file format elf64-littleaarch64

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

<raise_f64>:
               	mov	x3, #0x0                // =0
               	b	<addr>
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	d0, [x2, x3, lsl #3]
               	ldr	d1, [x1, x3, lsl #3]
               	fcmpe	d0, d1
               	b.le	<addr>
               	str	d0, [x1, x3, lsl #3]
               	b	<addr>
               	ret

<raise_f64_ref>:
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
               	ldr	d0, [x2, x3, lsl #3]
               	ldr	d1, [x1, x3, lsl #3]
               	fcmpe	d0, d1
               	b.le	<addr>
               	str	d0, [x1, x3, lsl #3]
               	b	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<raise_f32>:
               	mov	x3, #0x0                // =0
               	b	<addr>
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	s0, [x2, x3, lsl #2]
               	ldr	s1, [x1, x3, lsl #2]
               	fcmpe	s0, s1
               	b.le	<addr>
               	str	s0, [x1, x3, lsl #2]
               	b	<addr>
               	ret

<raise_f32_ref>:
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
               	ldr	s0, [x2, x3, lsl #2]
               	ldr	s1, [x1, x3, lsl #2]
               	fcmpe	s0, s1
               	b.le	<addr>
               	str	s0, [x1, x3, lsl #2]
               	b	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<raise_i32>:
               	mov	x3, #0x0                // =0
               	b	<addr>
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsw	x4, [x2, x3, lsl #2]
               	ldrsw	x5, [x1, x3, lsl #2]
               	cmp	w4, w5
               	b.le	<addr>
               	str	w4, [x1, x3, lsl #2]
               	b	<addr>
               	ret

<raise_i32_ref>:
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
               	ldrsw	x4, [x2, x3, lsl #2]
               	ldrsw	x5, [x1, x3, lsl #2]
               	cmp	w4, w5
               	b.le	<addr>
               	str	w4, [x1, x3, lsl #2]
               	b	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<raise_u32>:
               	mov	x3, #0x0                // =0
               	b	<addr>
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	w4, [x2, x3, lsl #2]
               	ldr	w5, [x1, x3, lsl #2]
               	cmp	w4, w5
               	b.ls	<addr>
               	str	w4, [x1, x3, lsl #2]
               	b	<addr>
               	ret

<raise_u32_ref>:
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
               	ldr	w4, [x2, x3, lsl #2]
               	ldr	w5, [x1, x3, lsl #2]
               	cmp	w4, w5
               	b.ls	<addr>
               	str	w4, [x1, x3, lsl #2]
               	b	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<raise_i64>:
               	mov	x3, #0x0                // =0
               	b	<addr>
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	x4, [x2, x3, lsl #3]
               	ldr	x5, [x1, x3, lsl #3]
               	cmp	x4, x5
               	b.le	<addr>
               	str	x4, [x1, x3, lsl #3]
               	b	<addr>
               	ret

<raise_i64_ref>:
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
               	ldr	x4, [x2, x3, lsl #3]
               	ldr	x5, [x1, x3, lsl #3]
               	cmp	x4, x5
               	b.le	<addr>
               	str	x4, [x1, x3, lsl #3]
               	b	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<raise_u64>:
               	mov	x3, #0x0                // =0
               	b	<addr>
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	x4, [x2, x3, lsl #3]
               	ldr	x5, [x1, x3, lsl #3]
               	cmp	x4, x5
               	b.ls	<addr>
               	str	x4, [x1, x3, lsl #3]
               	b	<addr>
               	ret

<raise_u64_ref>:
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
               	ldr	x4, [x2, x3, lsl #3]
               	ldr	x5, [x1, x3, lsl #3]
               	cmp	x4, x5
               	b.ls	<addr>
               	str	x4, [x1, x3, lsl #3]
               	b	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<raise_i16>:
               	sxth	x3, w3
               	mov	x3, #0x0                // =0
               	b	<addr>
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsh	x4, [x2, x3, lsl #1]
               	ldrsh	x5, [x1, x3, lsl #1]
               	cmp	w4, w5
               	b.le	<addr>
               	strh	w4, [x1, x3, lsl #1]
               	b	<addr>
               	ret

<raise_i16_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxth	x3, w3
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0x8]
               	ldrsw	x3, [sp, #0x8]
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsw	x3, [sp, #0x8]
               	ldrsh	x4, [x2, x3, lsl #1]
               	ldrsh	x5, [x1, x3, lsl #1]
               	cmp	w4, w5
               	b.le	<addr>
               	strh	w4, [x1, x3, lsl #1]
               	b	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<unordered_f64>:
               	mov	x3, #0x0                // =0
               	b	<addr>
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	d0, [x2, x3, lsl #3]
               	ldr	d1, [x1, x3, lsl #3]
               	fcmpe	d0, d1
               	b.ls	<addr>
               	str	d0, [x1, x3, lsl #3]
               	b	<addr>
               	ret

<unordered_f64_ref>:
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
               	ldr	d0, [x2, x3, lsl #3]
               	ldr	d1, [x1, x3, lsl #3]
               	fcmpe	d0, d1
               	b.ls	<addr>
               	str	d0, [x1, x3, lsl #3]
               	b	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<unordered_f32>:
               	mov	x3, #0x0                // =0
               	b	<addr>
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	s1, [x2, x3, lsl #2]
               	ldr	s2, [x1, x3, lsl #2]
               	fcmpe	s1, s2
               	b.ge	<addr>
               	str	s0, [x1, x3, lsl #2]
               	b	<addr>
               	ret

<unordered_f32_ref>:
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
               	ldr	s1, [x2, x3, lsl #2]
               	ldr	s2, [x1, x3, lsl #2]
               	fcmpe	s1, s2
               	b.ge	<addr>
               	str	s0, [x1, x3, lsl #2]
               	b	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<unequal_f64>:
               	mov	x3, #0x0                // =0
               	b	<addr>
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	d1, [x2, x3, lsl #3]
               	fcmp	d1, d0
               	b.eq	<addr>
               	str	d1, [x1, x3, lsl #3]
               	b	<addr>
               	ret

<unequal_f64_ref>:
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
               	ldr	d1, [x2, x3, lsl #3]
               	fcmp	d1, d0
               	b.eq	<addr>
               	str	d1, [x1, x3, lsl #3]
               	b	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<clamp_i32>:
               	mov	x2, #0x0                // =0
               	b	<addr>
               	add	x2, x2, #0x1
               	cmp	w2, w0
               	b.ge	<addr>
               	ldrsw	x4, [x1, x2, lsl #2]
               	cmp	w4, w3
               	b.le	<addr>
               	str	w3, [x1, x2, lsl #2]
               	b	<addr>
               	ret

<clamp_i32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsw	x2, [sp, #0x8]
               	add	x2, x2, #0x1
               	str	w2, [sp, #0x8]
               	ldrsw	x2, [sp, #0x8]
               	cmp	w2, w0
               	b.ge	<addr>
               	ldrsw	x2, [sp, #0x8]
               	ldrsw	x4, [x1, x2, lsl #2]
               	cmp	w4, w3
               	b.le	<addr>
               	str	w3, [x1, x2, lsl #2]
               	b	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<both_f64>:
               	mov	x3, #0x0                // =0
               	b	<addr>
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	d1, [x2, x3, lsl #3]
               	ldr	d2, [x1, x3, lsl #3]
               	fcmpe	d1, d2
               	b.pl	<addr>
               	str	d1, [x1, x3, lsl #3]
               	str	d0, [x2, x3, lsl #3]
               	b	<addr>
               	ret

<both_f64_ref>:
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
               	ldr	d1, [x2, x3, lsl #3]
               	ldr	d2, [x1, x3, lsl #3]
               	fcmpe	d1, d2
               	b.pl	<addr>
               	str	d1, [x1, x3, lsl #3]
               	str	d0, [x2, x3, lsl #3]
               	b	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<either_f32>:
               	mov	x3, #0x0                // =0
               	b	<addr>
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	s1, [x2, x3, lsl #2]
               	ldr	s2, [x1, x3, lsl #2]
               	fcmpe	s1, s2
               	b.pl	<addr>
               	str	s1, [x1, x3, lsl #2]
               	b	<addr>
               	str	s0, [x2, x3, lsl #2]
               	b	<addr>
               	ret

<either_f32_ref>:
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
               	ldr	s1, [x2, x3, lsl #2]
               	ldr	s2, [x1, x3, lsl #2]
               	fcmpe	s1, s2
               	b.pl	<addr>
               	str	s1, [x1, x3, lsl #2]
               	b	<addr>
               	str	s0, [x2, x3, lsl #2]
               	b	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<arms_i32>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x4, x0, #0xfffffffffffffffc
               	lsl	x6, x4, #2
               	add	x5, x1, x6
               	add	x7, x2, x6
               	cmp	x5, x2
               	cset	x5, ls
               	cmp	x7, x1
               	cset	x7, ls
               	orr	x5, x5, x7
               	cbz	x5, <addr>
               	mov	x3, #0x0                // =0
               	movi	v2.4s, #0x1
               	add	x5, x1, x3
               	ldr	q0, [x5]
               	ldr	q1, [x2, x3]
               	sub	v3.4s, v0.4s, v2.4s
               	cmge	v0.4s, v0.4s, v1.4s
               	bsl	v0.16b, v3.16b, v1.16b
               	str	q0, [x5]
               	add	x3, x3, #0x10
               	cmp	x3, x6
               	b.ne	<addr>
               	mov	x3, x4
               	b	<addr>
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsw	x4, [x1, x3, lsl #2]
               	ldrsw	x5, [x2, x3, lsl #2]
               	cmp	w5, w4
               	b.le	<addr>
               	str	w5, [x1, x3, lsl #2]
               	b	<addr>
               	sub	x4, x4, #0x1
               	str	w4, [x1, x3, lsl #2]
               	b	<addr>
               	ret

<arms_i32_ref>:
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
               	ldrsw	x4, [x1, x3, lsl #2]
               	ldrsw	x5, [x2, x3, lsl #2]
               	cmp	w5, w4
               	b.le	<addr>
               	str	w5, [x1, x3, lsl #2]
               	b	<addr>
               	sub	x4, x4, #0x1
               	str	w4, [x1, x3, lsl #2]
               	b	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<arms_u8>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x20
               	b.lt	<addr>
               	and	x4, x0, #0xfffffffffffffff0
               	add	x5, x1, x4
               	add	x6, x2, x4
               	cmp	x5, x2
               	cset	x5, ls
               	cmp	x6, x1
               	cset	x6, ls
               	orr	x5, x5, x6
               	cbz	x5, <addr>
               	mov	x3, #0x0                // =0
               	movi	v1.16b, #0x2
               	movi	v2.16b, #0x1
               	add	x5, x1, x3
               	ldr	q0, [x5]
               	ldr	q3, [x2, x3]
               	cmhs	v0.16b, v0.16b, v3.16b
               	bsl	v0.16b, v1.16b, v2.16b
               	str	q0, [x5]
               	add	x3, x3, #0x10
               	cmp	x3, x4
               	b.ne	<addr>
               	mov	x3, x4
               	b	<addr>
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrb	w4, [x1, x3]
               	ldrb	w5, [x2, x3]
               	cmp	w5, w4
               	b.le	<addr>
               	mov	x4, #0x1                // =1
               	strb	w4, [x1, x3]
               	b	<addr>
               	mov	x4, #0x2                // =2
               	strb	w4, [x1, x3]
               	b	<addr>
               	ret

<arms_u8_ref>:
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
               	ldrb	w4, [x1, x3]
               	ldrb	w5, [x2, x3]
               	cmp	w5, w4
               	b.le	<addr>
               	mov	x4, #0x1                // =1
               	strb	w4, [x1, x3]
               	b	<addr>
               	mov	x4, #0x2                // =2
               	strb	w4, [x1, x3]
               	b	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<reset_f32>:
               	sxtw	x0, w0
               	mov	x3, #0x0                // =0
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x4, x0, #0xfffffffffffffffc
               	lsl	x5, x4, #2
               	add	x6, x1, x5
               	add	x7, x2, x5
               	cmp	x6, x2
               	cset	x6, ls
               	cmp	x7, x1
               	cset	x7, ls
               	orr	x6, x6, x7
               	cbz	x6, <addr>
               	mov	x3, #0x0                // =0
               	movi	v3.2d, #0000000000000000
               	dup	v4.4s, v0.s[0]
               	ldr	q1, [x2, x3]
               	fcmgt	v2.4s, v1.4s, v4.4s
               	add	x6, x1, x3
               	bsl	v2.16b, v1.16b, v3.16b
               	str	q2, [x6]
               	add	x3, x3, #0x10
               	cmp	x3, x5
               	b.ne	<addr>
               	mov	x3, x4
               	b	<addr>
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.ge	<addr>
               	ldr	s1, [x2, x3, lsl #2]
               	str	wzr, [x1, x3, lsl #2]
               	fcmpe	s1, s0
               	b.le	<addr>
               	str	s1, [x1, x3, lsl #2]
               	b	<addr>
               	ret

<reset_f32_ref>:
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
               	ldr	s1, [x2, x3, lsl #2]
               	str	wzr, [x1, x3, lsl #2]
               	fcmpe	s1, s0
               	b.le	<addr>
               	str	s1, [x1, x3, lsl #2]
               	b	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<reset_i16>:
               	sxtw	x0, w0
               	sxth	x3, w3
               	mov	x4, #0x0                // =0
               	cmp	w0, #0x10
               	b.lt	<addr>
               	and	x5, x0, #0xfffffffffffffff8
               	lsl	x8, x5, #1
               	add	x6, x1, x8
               	add	x7, x2, x8
               	cmp	x6, x2
               	cset	x6, ls
               	cmp	x7, x1
               	cset	x7, ls
               	orr	x6, x6, x7
               	cbz	x6, <addr>
               	mov	x4, #0x0                // =0
               	dup	v2.8h, w3
               	movi	v3.8h, #0x9
               	add	x6, x2, x4
               	ldr	q0, [x6]
               	cmgt	v1.8h, v0.8h, v3.8h
               	add	x7, x1, x4
               	bsl	v1.16b, v0.16b, v2.16b
               	str	q1, [x7]
               	ldr	q0, [x7]
               	str	q0, [x6]
               	add	x4, x4, #0x10
               	cmp	x4, x8
               	b.ne	<addr>
               	mov	x4, x5
               	b	<addr>
               	ldrsh	x5, [x1, x4, lsl #1]
               	strh	w5, [x2, x4, lsl #1]
               	add	x4, x4, #0x1
               	cmp	w4, w0
               	b.ge	<addr>
               	ldrsh	x5, [x2, x4, lsl #1]
               	strh	w3, [x1, x4, lsl #1]
               	cmp	w5, #0x9
               	b.le	<addr>
               	strh	w5, [x1, x4, lsl #1]
               	b	<addr>
               	ret

<reset_i16_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxth	x3, w3
               	str	wzr, [sp, #0x8]
               	b	<addr>
               	ldrsh	x5, [x1, x4, lsl #1]
               	strh	w5, [x2, x4, lsl #1]
               	ldrsw	x4, [sp, #0x8]
               	add	x4, x4, #0x1
               	str	w4, [sp, #0x8]
               	ldrsw	x4, [sp, #0x8]
               	cmp	w4, w0
               	b.ge	<addr>
               	ldrsw	x4, [sp, #0x8]
               	ldrsh	x5, [x2, x4, lsl #1]
               	strh	w3, [x1, x4, lsl #1]
               	cmp	w5, #0x9
               	b.le	<addr>
               	strh	w5, [x1, x4, lsl #1]
               	b	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<guarded_i32>:
               	mov	x3, #0x0                // =0
               	b	<addr>
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.ge	<addr>
               	ldrsw	x4, [x1, x3, lsl #2]
               	cmp	w4, #0x0
               	b.le	<addr>
               	ldrsw	x4, [x2, x3, lsl #2]
               	str	w4, [x1, x3, lsl #2]
               	b	<addr>
               	ret

<guarded_i32_ref>:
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
               	ldrsw	x4, [x1, x3, lsl #2]
               	cmp	w4, #0x0
               	b.le	<addr>
               	ldrsw	x4, [x2, x3, lsl #2]
               	str	w4, [x1, x3, lsl #2]
               	b	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<best_u32>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xa0
               	mov	x8, x0
               	mov	x3, sp
               	stp	xzr, xzr, [x3]
               	stp	xzr, xzr, [x3, #0x10]
               	stp	xzr, xzr, [x3, #0x20]
               	stp	xzr, xzr, [x3, #0x30]
               	stp	xzr, xzr, [x3, #0x40]
               	stp	xzr, xzr, [x3, #0x50]
               	stp	xzr, xzr, [x3, #0x60]
               	stp	xzr, xzr, [x3, #0x70]
               	stp	xzr, xzr, [x3, #0x80]
               	stp	xzr, xzr, [x3, #0x90]
               	mov	x7, #0x0                // =0
               	add	x9, x3, #0xa0
               	mov	x0, x7
               	cmp	w0, w8
               	b.ge	<addr>
               	mov	x2, #0x0                // =0
               	mov	x5, #0x28               // =40
               	add	x6, x1, x0, lsl #2
               	add	x4, x6, #0xa0
               	cmp	x9, x6
               	cset	x10, ls
               	cmp	x4, x3
               	cset	x4, ls
               	orr	x4, x10, x4
               	cbz	x4, <addr>
               	mov	x2, #0x0                // =0
               	ldr	q0, [x6, x2]
               	add	x4, x3, x2
               	ldr	q1, [x4]
               	cmhi	v2.4s, v0.4s, v1.4s
               	bsl	v2.16b, v0.16b, v1.16b
               	str	q2, [x4]
               	add	x2, x2, #0x10
               	cmp	x2, #0xa0
               	b.ne	<addr>
               	mov	x2, x5
               	b	<addr>
               	add	x2, x2, #0x1
               	cmp	w2, #0x28
               	b.ge	<addr>
               	add	x4, x0, x2
               	ldr	w4, [x1, w4, sxtw #2]
               	ldr	w5, [x3, x2, lsl #2]
               	cmp	w4, w5
               	b.ls	<addr>
               	str	w4, [x3, x2, lsl #2]
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, w8
               	b.lt	<addr>
               	mov	x1, #0x0                // =0
               	mov	x0, sp
               	add	x2, x7, x7, lsl #1
               	ldr	w3, [x0, x1, lsl #2]
               	add	x2, x2, x3
               	add	x3, x1, #0x1
               	add	x2, x2, x2, lsl #1
               	ldr	w3, [x0, x3, lsl #2]
               	add	x2, x2, x3
               	add	x3, x1, #0x2
               	add	x2, x2, x2, lsl #1
               	ldr	w3, [x0, x3, lsl #2]
               	add	x2, x2, x3
               	add	x3, x1, #0x3
               	add	x2, x2, x2, lsl #1
               	ldr	w3, [x0, x3, lsl #2]
               	add	x7, x2, x3
               	add	x1, x1, #0x4
               	cmp	w1, #0x28
               	b.lt	<addr>
               	mov	x0, x7
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret

<best_u32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xb0
               	mov	x6, x0
               	mov	x2, sp
               	stp	xzr, xzr, [x2]
               	stp	xzr, xzr, [x2, #0x10]
               	stp	xzr, xzr, [x2, #0x20]
               	stp	xzr, xzr, [x2, #0x30]
               	stp	xzr, xzr, [x2, #0x40]
               	stp	xzr, xzr, [x2, #0x50]
               	stp	xzr, xzr, [x2, #0x60]
               	stp	xzr, xzr, [x2, #0x70]
               	stp	xzr, xzr, [x2, #0x80]
               	stp	xzr, xzr, [x2, #0x90]
               	mov	x5, #0x0                // =0
               	mov	x0, x5
               	cmp	w0, w6
               	b.ge	<addr>
               	str	wzr, [sp, #0xa0]
               	b	<addr>
               	ldrsw	x3, [sp, #0xa0]
               	add	x3, x3, #0x1
               	str	w3, [sp, #0xa0]
               	ldrsw	x3, [sp, #0xa0]
               	cmp	w3, #0x28
               	b.ge	<addr>
               	ldrsw	x3, [sp, #0xa0]
               	add	x3, x0, x3
               	ldr	w3, [x1, w3, sxtw #2]
               	ldrsw	x4, [sp, #0xa0]
               	ldr	w4, [x2, x4, lsl #2]
               	cmp	w3, w4
               	b.ls	<addr>
               	ldrsw	x3, [sp, #0xa0]
               	ldrsw	x4, [sp, #0xa0]
               	add	x4, x0, x4
               	ldr	w4, [x1, w4, sxtw #2]
               	str	w4, [x2, x3, lsl #2]
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, w6
               	b.lt	<addr>
               	mov	x0, sp
               	str	wzr, [sp, #0xa8]
               	b	<addr>
               	add	x1, x5, x5, lsl #1
               	ldrsw	x2, [sp, #0xa8]
               	ldr	w2, [x0, x2, lsl #2]
               	add	x5, x1, x2
               	ldrsw	x1, [sp, #0xa8]
               	add	x1, x1, #0x1
               	str	w1, [sp, #0xa8]
               	ldrsw	x1, [sp, #0xa8]
               	cmp	w1, #0x28
               	b.lt	<addr>
               	mov	x0, x5
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret

<best_u8>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x30
               	add	x3, sp, #0x8
               	stp	xzr, xzr, [x3]
               	stp	xzr, xzr, [x3, #0x10]
               	str	xzr, [x3, #0x20]
               	mov	x8, #0x0                // =0
               	add	x9, x3, #0x20
               	mov	x5, x8
               	cmp	w5, w0
               	b.ge	<addr>
               	mov	x2, #0x0                // =0
               	mov	x6, #0x20               // =32
               	add	x7, x1, x5
               	add	x4, x7, #0x20
               	cmp	x9, x7
               	cset	x10, ls
               	cmp	x4, x3
               	cset	x4, ls
               	orr	x4, x10, x4
               	cbz	x4, <addr>
               	mov	x2, #0x0                // =0
               	ldr	q0, [x7, x2]
               	add	x4, x3, x2
               	ldr	q1, [x4]
               	cmhi	v2.16b, v0.16b, v1.16b
               	bsl	v2.16b, v0.16b, v1.16b
               	str	q2, [x4]
               	add	x2, x2, #0x10
               	cmp	x2, #0x20
               	b.ne	<addr>
               	mov	x2, x6
               	b	<addr>
               	add	x2, x2, #0x1
               	cmp	w2, #0x28
               	b.ge	<addr>
               	add	x4, x5, x2
               	ldrb	w4, [x1, w4, sxtw]
               	ldrb	w6, [x3, x2]
               	cmp	w4, w6
               	b.le	<addr>
               	strb	w4, [x3, x2]
               	b	<addr>
               	add	x5, x5, #0x1
               	cmp	w5, w0
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	x1, sp, #0x8
               	and	x2, x8, #0xff
               	add	x2, x2, x2, lsl #1
               	ldrb	w3, [x1, x0]
               	add	x2, x2, x3
               	add	x3, x0, #0x1
               	and	x2, x2, #0xff
               	add	x2, x2, x2, lsl #1
               	ldrb	w3, [x1, x3]
               	add	x2, x2, x3
               	add	x3, x0, #0x2
               	and	x2, x2, #0xff
               	add	x2, x2, x2, lsl #1
               	ldrb	w3, [x1, x3]
               	add	x2, x2, x3
               	add	x3, x0, #0x3
               	and	x2, x2, #0xff
               	add	x2, x2, x2, lsl #1
               	ldrb	w3, [x1, x3]
               	add	x8, x2, x3
               	add	x0, x0, #0x4
               	cmp	w0, #0x28
               	b.lt	<addr>
               	and	x0, x8, #0xff
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret

<best_u8_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	add	x3, sp, #0x8
               	stp	xzr, xzr, [x3]
               	stp	xzr, xzr, [x3, #0x10]
               	str	xzr, [x3, #0x20]
               	mov	x6, #0x0                // =0
               	mov	x2, x6
               	cmp	w2, w0
               	b.ge	<addr>
               	str	wzr, [sp, #0x30]
               	b	<addr>
               	ldrsw	x4, [sp, #0x30]
               	add	x4, x4, #0x1
               	str	w4, [sp, #0x30]
               	ldrsw	x4, [sp, #0x30]
               	cmp	w4, #0x28
               	b.ge	<addr>
               	ldrsw	x4, [sp, #0x30]
               	add	x4, x2, x4
               	ldrb	w4, [x1, w4, sxtw]
               	ldrsw	x5, [sp, #0x30]
               	ldrb	w5, [x3, x5]
               	cmp	w4, w5
               	b.le	<addr>
               	ldrsw	x4, [sp, #0x30]
               	ldrsw	x5, [sp, #0x30]
               	add	x5, x2, x5
               	ldrb	w5, [x1, w5, sxtw]
               	strb	w5, [x3, x4]
               	b	<addr>
               	add	x2, x2, #0x1
               	cmp	w2, w0
               	b.lt	<addr>
               	add	x0, sp, #0x8
               	str	wzr, [sp, #0x38]
               	b	<addr>
               	and	x1, x6, #0xff
               	add	x1, x1, x1, lsl #1
               	ldrsw	x2, [sp, #0x38]
               	ldrb	w2, [x0, x2]
               	add	x6, x1, x2
               	ldrsw	x1, [sp, #0x38]
               	add	x1, x1, #0x1
               	str	w1, [sp, #0x38]
               	ldrsw	x1, [sp, #0x38]
               	cmp	w1, #0x28
               	b.lt	<addr>
               	and	x0, x6, #0xff
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret

<show>:
               	adrp	x1, <page>
               	str	x0, [x1, #0x20]
               	ret

<best_shown>:
               	stp	x20, x21, [sp, #-0xd0]!
               	str	x22, [sp, #0x10]
               	stp	x29, x30, [sp, #0xc0]
               	add	x29, sp, #0xc0
               	mov	x22, x0
               	mov	x21, x1
               	add	x20, sp, #0x20
               	stp	xzr, xzr, [x20]
               	stp	xzr, xzr, [x20, #0x10]
               	stp	xzr, xzr, [x20, #0x20]
               	stp	xzr, xzr, [x20, #0x30]
               	stp	xzr, xzr, [x20, #0x40]
               	stp	xzr, xzr, [x20, #0x50]
               	stp	xzr, xzr, [x20, #0x60]
               	stp	xzr, xzr, [x20, #0x70]
               	stp	xzr, xzr, [x20, #0x80]
               	stp	xzr, xzr, [x20, #0x90]
               	mov	x0, x20
               	bl	<addr>
               	mov	x4, #0x0                // =0
               	cmp	w4, w22
               	b.ge	<addr>
               	mov	x2, #0x0                // =0
               	b	<addr>
               	add	x2, x2, #0x1
               	cmp	w2, #0x28
               	b.ge	<addr>
               	add	x1, x4, x2
               	ldrsw	x3, [x21, w1, sxtw #2]
               	ldrsw	x1, [x20, x2, lsl #2]
               	cmp	w3, w1
               	b.le	<addr>
               	str	w3, [x20, x2, lsl #2]
               	b	<addr>
               	add	x4, x4, #0x1
               	cmp	w4, w22
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	ldrsw	x0, [sp, #0x20]
               	ldrsw	x1, [sp, #0xbc]
               	add	x0, x0, x1
               	ldp	x29, x30, [sp, #0xc0]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xd0
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x320
               	stp	d8, d9, [sp]
               	stp	x20, x21, [sp, #0x10]
               	stp	x22, x23, [sp, #0x20]
               	stp	x24, x25, [sp, #0x30]
               	stp	x26, x27, [sp, #0x40]
               	mov	x24, #-0x1              // =-1
               	adrp	x21, <page>
               	add	x21, x21, <lo12>
               	adrp	x22, <page>
               	add	x22, x22, <lo12>
               	mov	x16, #0x7fc00000        // =2143289344
               	fmov	s0, w16
               	fcvt	d8, s0
               	add	x26, x21, #0x50
               	add	x27, x22, #0x50
               	mov	x20, #-0x9              // =-9
               	add	x23, x24, x24, lsl #1
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	d0, [x22, x0, lsl #3]
               	str	d0, [x21, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0xf0
               	b.ge	<addr>
               	add	x1, x0, x23
               	add	x1, x1, x20
               	mov	x17, #0xa2e9            // =41705
               	movk	x17, #0x2e8b, lsl #16
               	mul	x2, x1, x17
               	asr	x2, x2, #33
               	add	x2, x2, x2, lsr #63
               	mov	x3, #0xb                // =11
               	msub	x2, x2, x3, x1
               	cmp	w2, #0x3
               	b.ne	<addr>
               	fmov	d0, d8
               	b	<addr>
               	mov	x17, #0xec4f            // =60495
               	movk	x17, #0x4ec4, lsl #16
               	mul	x2, x1, x17
               	asr	x2, x2, #34
               	add	x2, x2, x2, lsr #63
               	mov	x3, #0xd                // =13
               	msub	x2, x2, x3, x1
               	cmp	w2, #0x5
               	b.ne	<addr>
               	lsr	x2, x1, #63
               	add	x1, x1, x2
               	and	x1, x1, #0x1
               	sub	x1, x1, x2
               	mov	x16, #0x7f800000        // =2139095040
               	fmov	s0, w16
               	mov	x16, #0xff800000        // =4286578688
               	fmov	s1, w16
               	cmp	x1, #0x0
               	fcsel	s0, s0, s1, ne
               	fcvt	d0, s0
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	lsl	x17, x1, #3
               	sub	x1, x17, x1
               	mov	w1, w1
               	mov	x17, #0x8889            // =34953
               	movk	x17, #0x8888, lsl #16
               	mul	x3, x1, x17
               	lsr	x3, x3, #35
               	mov	x4, #0xf                // =15
               	msub	x1, x3, x4, x1
               	ldr	d0, [x2, x1, lsl #3]
               	b	<addr>
               	add	x0, x20, #0xa
               	cmp	w20, #0xa
               	mov	x16, #0xa0              // =160
               	csel	x0, x16, x0, eq
               	lsl	x25, x0, #3
               	add	x2, x21, x25
               	fmov	d9, #5.00000000
               	fmov	d0, d9
               	mov	x0, x24
               	mov	x1, x26
               	bl	<addr>
               	add	x2, x22, x25
               	fmov	d0, d9
               	mov	x0, x24
               	mov	x1, x27
               	bl	<addr>
               	mov	x0, x21
               	mov	x1, x22
               	mov	x2, #0x780              // =1920
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xa
               	b.le	<addr>
               	add	x24, x24, #0x1
               	cmp	w24, #0x28
               	b.le	<addr>
               	mov	x24, #-0x1              // =-1
               	adrp	x21, <page>
               	add	x21, x21, <lo12>
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	mov	x16, #0x7fc00000        // =2143289344
               	fmov	s0, w16
               	fcvt	d8, s0
               	add	x26, x21, #0x28
               	add	x27, x22, #0x28
               	mov	x20, #-0x9              // =-9
               	add	x23, x24, x24, lsl #1
               	mov	x0, #0x0                // =0
               	b	<addr>
               	fcvt	s0, d0
               	str	s0, [x22, x0, lsl #2]
               	str	s0, [x21, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0xf0
               	b.ge	<addr>
               	add	x1, x0, x23
               	add	x1, x1, x20
               	mov	x17, #0xa2e9            // =41705
               	movk	x17, #0x2e8b, lsl #16
               	mul	x2, x1, x17
               	asr	x2, x2, #33
               	add	x2, x2, x2, lsr #63
               	mov	x3, #0xb                // =11
               	msub	x2, x2, x3, x1
               	cmp	w2, #0x3
               	b.ne	<addr>
               	fmov	d0, d8
               	b	<addr>
               	mov	x17, #0xec4f            // =60495
               	movk	x17, #0x4ec4, lsl #16
               	mul	x2, x1, x17
               	asr	x2, x2, #34
               	add	x2, x2, x2, lsr #63
               	mov	x3, #0xd                // =13
               	msub	x2, x2, x3, x1
               	cmp	w2, #0x5
               	b.ne	<addr>
               	lsr	x2, x1, #63
               	add	x1, x1, x2
               	and	x1, x1, #0x1
               	sub	x1, x1, x2
               	mov	x16, #0x7f800000        // =2139095040
               	fmov	s0, w16
               	mov	x16, #0xff800000        // =4286578688
               	fmov	s1, w16
               	cmp	x1, #0x0
               	fcsel	s0, s0, s1, ne
               	fcvt	d0, s0
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	lsl	x17, x1, #3
               	sub	x1, x17, x1
               	mov	w1, w1
               	mov	x17, #0x8889            // =34953
               	movk	x17, #0x8888, lsl #16
               	mul	x3, x1, x17
               	lsr	x3, x3, #35
               	mov	x4, #0xf                // =15
               	msub	x1, x3, x4, x1
               	ldr	d0, [x2, x1, lsl #3]
               	b	<addr>
               	add	x0, x20, #0xa
               	cmp	w20, #0xa
               	mov	x16, #0xa0              // =160
               	csel	x0, x16, x0, eq
               	lsl	x25, x0, #2
               	add	x2, x21, x25
               	fmov	s9, #5.00000000
               	fmov	d0, d9
               	mov	x0, x24
               	mov	x1, x26
               	bl	<addr>
               	add	x2, x22, x25
               	fmov	d0, d9
               	mov	x0, x24
               	mov	x1, x27
               	bl	<addr>
               	mov	x0, x21
               	mov	x1, x22
               	mov	x2, #0x3c0              // =960
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xa
               	b.le	<addr>
               	add	x24, x24, #0x1
               	cmp	w24, #0x28
               	b.le	<addr>
               	mov	x24, #-0x1              // =-1
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	add	x26, x21, #0x28
               	add	x27, x22, #0x28
               	mov	x20, #-0x9              // =-9
               	add	x23, x24, x24, lsl #1
               	mov	x0, #0x0                // =0
               	add	x1, x0, x23
               	add	x1, x1, x20
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	lsl	x17, x1, #3
               	sub	x1, x17, x1
               	mov	w1, w1
               	mov	x17, #0x8889            // =34953
               	movk	x17, #0x8888, lsl #16
               	mul	x3, x1, x17
               	lsr	x3, x3, #35
               	mov	x4, #0xf                // =15
               	msub	x1, x3, x4, x1
               	ldr	d0, [x2, x1, lsl #3]
               	fcvtzs	x1, d0
               	str	w1, [x22, x0, lsl #2]
               	str	w1, [x21, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0xf0
               	b.lt	<addr>
               	add	x0, x20, #0xa
               	cmp	w20, #0xa
               	mov	x16, #0xa0              // =160
               	csel	x0, x16, x0, eq
               	lsl	x25, x0, #2
               	add	x2, x21, x25
               	mov	x0, x24
               	mov	x1, x26
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	add	x2, x22, x25
               	mov	x0, x24
               	mov	x1, x27
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	mov	x0, x21
               	mov	x1, x22
               	mov	x2, #0x3c0              // =960
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xa
               	b.le	<addr>
               	add	x24, x24, #0x1
               	cmp	w24, #0x28
               	b.le	<addr>
               	mov	x24, #-0x1              // =-1
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	add	x26, x21, #0x28
               	add	x27, x22, #0x28
               	mov	x20, #-0x9              // =-9
               	add	x23, x24, x24, lsl #1
               	mov	x0, #0x0                // =0
               	add	x1, x0, x23
               	add	x1, x1, x20
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	lsl	x17, x1, #3
               	sub	x1, x17, x1
               	mov	w1, w1
               	mov	x17, #0x8889            // =34953
               	movk	x17, #0x8888, lsl #16
               	mul	x3, x1, x17
               	lsr	x3, x3, #35
               	mov	x4, #0xf                // =15
               	msub	x1, x3, x4, x1
               	ldr	d0, [x2, x1, lsl #3]
               	fcvtzs	x1, d0
               	str	w1, [x22, x0, lsl #2]
               	str	w1, [x21, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0xf0
               	b.lt	<addr>
               	add	x0, x20, #0xa
               	cmp	w20, #0xa
               	mov	x16, #0xa0              // =160
               	csel	x0, x16, x0, eq
               	lsl	x25, x0, #2
               	add	x2, x21, x25
               	mov	x0, x24
               	mov	x1, x26
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	add	x2, x22, x25
               	mov	x0, x24
               	mov	x1, x27
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	mov	x0, x21
               	mov	x1, x22
               	mov	x2, #0x3c0              // =960
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xa
               	b.le	<addr>
               	add	x24, x24, #0x1
               	cmp	w24, #0x28
               	b.le	<addr>
               	mov	x24, #-0x1              // =-1
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	add	x26, x21, #0x50
               	add	x27, x22, #0x50
               	mov	x20, #-0x9              // =-9
               	add	x23, x24, x24, lsl #1
               	mov	x0, #0x0                // =0
               	add	x1, x0, x23
               	add	x1, x1, x20
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	lsl	x17, x1, #3
               	sub	x1, x17, x1
               	mov	w1, w1
               	mov	x17, #0x8889            // =34953
               	movk	x17, #0x8888, lsl #16
               	mul	x3, x1, x17
               	lsr	x3, x3, #35
               	mov	x4, #0xf                // =15
               	msub	x1, x3, x4, x1
               	ldr	d0, [x2, x1, lsl #3]
               	fcvtzs	x1, d0
               	str	x1, [x22, x0, lsl #3]
               	str	x1, [x21, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0xf0
               	b.lt	<addr>
               	add	x0, x20, #0xa
               	cmp	w20, #0xa
               	mov	x16, #0xa0              // =160
               	csel	x0, x16, x0, eq
               	lsl	x25, x0, #3
               	add	x2, x21, x25
               	mov	x0, x24
               	mov	x1, x26
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	add	x2, x22, x25
               	mov	x0, x24
               	mov	x1, x27
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	mov	x0, x21
               	mov	x1, x22
               	mov	x2, #0x780              // =1920
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xa
               	b.le	<addr>
               	add	x24, x24, #0x1
               	cmp	w24, #0x28
               	b.le	<addr>
               	mov	x24, #-0x1              // =-1
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	add	x26, x21, #0x50
               	add	x27, x22, #0x50
               	mov	x20, #-0x9              // =-9
               	add	x23, x24, x24, lsl #1
               	mov	x0, #0x0                // =0
               	add	x1, x0, x23
               	add	x1, x1, x20
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	lsl	x17, x1, #3
               	sub	x1, x17, x1
               	mov	w1, w1
               	mov	x17, #0x8889            // =34953
               	movk	x17, #0x8888, lsl #16
               	mul	x3, x1, x17
               	lsr	x3, x3, #35
               	mov	x4, #0xf                // =15
               	msub	x1, x3, x4, x1
               	ldr	d0, [x2, x1, lsl #3]
               	fcvtzu	x1, d0
               	str	x1, [x22, x0, lsl #3]
               	str	x1, [x21, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0xf0
               	b.lt	<addr>
               	add	x0, x20, #0xa
               	cmp	w20, #0xa
               	mov	x16, #0xa0              // =160
               	csel	x0, x16, x0, eq
               	lsl	x25, x0, #3
               	add	x2, x21, x25
               	mov	x0, x24
               	mov	x1, x26
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	add	x2, x22, x25
               	mov	x0, x24
               	mov	x1, x27
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	mov	x0, x21
               	mov	x1, x22
               	mov	x2, #0x780              // =1920
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xa
               	b.le	<addr>
               	add	x24, x24, #0x1
               	cmp	w24, #0x28
               	b.le	<addr>
               	mov	x24, #-0x1              // =-1
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	add	x26, x21, #0x14
               	add	x27, x22, #0x14
               	mov	x20, #-0x9              // =-9
               	add	x23, x24, x24, lsl #1
               	mov	x0, #0x0                // =0
               	add	x1, x0, x23
               	add	x1, x1, x20
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	lsl	x17, x1, #3
               	sub	x1, x17, x1
               	mov	w1, w1
               	mov	x17, #0x8889            // =34953
               	movk	x17, #0x8888, lsl #16
               	mul	x3, x1, x17
               	lsr	x3, x3, #35
               	mov	x4, #0xf                // =15
               	msub	x1, x3, x4, x1
               	ldr	d0, [x2, x1, lsl #3]
               	fcvtzs	x1, d0
               	strh	w1, [x22, x0, lsl #1]
               	strh	w1, [x21, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0xf0
               	b.lt	<addr>
               	add	x0, x20, #0xa
               	cmp	w20, #0xa
               	mov	x16, #0xa0              // =160
               	csel	x0, x16, x0, eq
               	lsl	x25, x0, #1
               	add	x2, x21, x25
               	mov	x0, x24
               	mov	x1, x26
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	add	x2, x22, x25
               	mov	x0, x24
               	mov	x1, x27
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	mov	x0, x21
               	mov	x1, x22
               	mov	x2, #0x1e0              // =480
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xa
               	b.le	<addr>
               	add	x24, x24, #0x1
               	cmp	w24, #0x28
               	b.le	<addr>
               	mov	x24, #-0x1              // =-1
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	mov	x16, #0x7fc00000        // =2143289344
               	fmov	s0, w16
               	fcvt	d8, s0
               	add	x26, x21, #0x50
               	add	x27, x22, #0x50
               	mov	x20, #-0x9              // =-9
               	add	x23, x24, x24, lsl #1
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	d0, [x22, x0, lsl #3]
               	str	d0, [x21, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0xf0
               	b.ge	<addr>
               	add	x1, x0, x23
               	add	x1, x1, x20
               	mov	x17, #0xa2e9            // =41705
               	movk	x17, #0x2e8b, lsl #16
               	mul	x2, x1, x17
               	asr	x2, x2, #33
               	add	x2, x2, x2, lsr #63
               	mov	x3, #0xb                // =11
               	msub	x2, x2, x3, x1
               	cmp	w2, #0x3
               	b.ne	<addr>
               	fmov	d0, d8
               	b	<addr>
               	mov	x17, #0xec4f            // =60495
               	movk	x17, #0x4ec4, lsl #16
               	mul	x2, x1, x17
               	asr	x2, x2, #34
               	add	x2, x2, x2, lsr #63
               	mov	x3, #0xd                // =13
               	msub	x2, x2, x3, x1
               	cmp	w2, #0x5
               	b.ne	<addr>
               	lsr	x2, x1, #63
               	add	x1, x1, x2
               	and	x1, x1, #0x1
               	sub	x1, x1, x2
               	mov	x16, #0x7f800000        // =2139095040
               	fmov	s0, w16
               	mov	x16, #0xff800000        // =4286578688
               	fmov	s1, w16
               	cmp	x1, #0x0
               	fcsel	s0, s0, s1, ne
               	fcvt	d0, s0
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	lsl	x17, x1, #3
               	sub	x1, x17, x1
               	mov	w1, w1
               	mov	x17, #0x8889            // =34953
               	movk	x17, #0x8888, lsl #16
               	mul	x3, x1, x17
               	lsr	x3, x3, #35
               	mov	x4, #0xf                // =15
               	msub	x1, x3, x4, x1
               	ldr	d0, [x2, x1, lsl #3]
               	b	<addr>
               	add	x0, x20, #0xa
               	cmp	w20, #0xa
               	mov	x16, #0xa0              // =160
               	csel	x0, x16, x0, eq
               	lsl	x25, x0, #3
               	add	x2, x21, x25
               	fmov	d9, #5.00000000
               	fmov	d0, d9
               	mov	x0, x24
               	mov	x1, x26
               	bl	<addr>
               	add	x2, x22, x25
               	fmov	d0, d9
               	mov	x0, x24
               	mov	x1, x27
               	bl	<addr>
               	mov	x0, x21
               	mov	x1, x22
               	mov	x2, #0x780              // =1920
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xa
               	b.le	<addr>
               	add	x24, x24, #0x1
               	cmp	w24, #0x28
               	b.le	<addr>
               	mov	x24, #-0x1              // =-1
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	mov	x16, #0x7fc00000        // =2143289344
               	fmov	s0, w16
               	fcvt	d8, s0
               	add	x26, x21, #0x28
               	add	x27, x22, #0x28
               	mov	x20, #-0x9              // =-9
               	add	x23, x24, x24, lsl #1
               	mov	x0, #0x0                // =0
               	b	<addr>
               	fcvt	s0, d0
               	str	s0, [x22, x0, lsl #2]
               	str	s0, [x21, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0xf0
               	b.ge	<addr>
               	add	x1, x0, x23
               	add	x1, x1, x20
               	mov	x17, #0xa2e9            // =41705
               	movk	x17, #0x2e8b, lsl #16
               	mul	x2, x1, x17
               	asr	x2, x2, #33
               	add	x2, x2, x2, lsr #63
               	mov	x3, #0xb                // =11
               	msub	x2, x2, x3, x1
               	cmp	w2, #0x3
               	b.ne	<addr>
               	fmov	d0, d8
               	b	<addr>
               	mov	x17, #0xec4f            // =60495
               	movk	x17, #0x4ec4, lsl #16
               	mul	x2, x1, x17
               	asr	x2, x2, #34
               	add	x2, x2, x2, lsr #63
               	mov	x3, #0xd                // =13
               	msub	x2, x2, x3, x1
               	cmp	w2, #0x5
               	b.ne	<addr>
               	lsr	x2, x1, #63
               	add	x1, x1, x2
               	and	x1, x1, #0x1
               	sub	x1, x1, x2
               	mov	x16, #0x7f800000        // =2139095040
               	fmov	s0, w16
               	mov	x16, #0xff800000        // =4286578688
               	fmov	s1, w16
               	cmp	x1, #0x0
               	fcsel	s0, s0, s1, ne
               	fcvt	d0, s0
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	lsl	x17, x1, #3
               	sub	x1, x17, x1
               	mov	w1, w1
               	mov	x17, #0x8889            // =34953
               	movk	x17, #0x8888, lsl #16
               	mul	x3, x1, x17
               	lsr	x3, x3, #35
               	mov	x4, #0xf                // =15
               	msub	x1, x3, x4, x1
               	ldr	d0, [x2, x1, lsl #3]
               	b	<addr>
               	add	x0, x20, #0xa
               	cmp	w20, #0xa
               	mov	x16, #0xa0              // =160
               	csel	x0, x16, x0, eq
               	lsl	x25, x0, #2
               	add	x2, x21, x25
               	fmov	s9, #5.00000000
               	fmov	d0, d9
               	mov	x0, x24
               	mov	x1, x26
               	bl	<addr>
               	add	x2, x22, x25
               	fmov	d0, d9
               	mov	x0, x24
               	mov	x1, x27
               	bl	<addr>
               	mov	x0, x21
               	mov	x1, x22
               	mov	x2, #0x3c0              // =960
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xa
               	b.le	<addr>
               	add	x24, x24, #0x1
               	cmp	w24, #0x28
               	b.le	<addr>
               	mov	x24, #-0x1              // =-1
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	mov	x16, #0x7fc00000        // =2143289344
               	fmov	s0, w16
               	fcvt	d8, s0
               	add	x26, x21, #0x50
               	add	x27, x22, #0x50
               	mov	x20, #-0x9              // =-9
               	add	x23, x24, x24, lsl #1
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	d0, [x22, x0, lsl #3]
               	str	d0, [x21, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0xf0
               	b.ge	<addr>
               	add	x1, x0, x23
               	add	x1, x1, x20
               	mov	x17, #0xa2e9            // =41705
               	movk	x17, #0x2e8b, lsl #16
               	mul	x2, x1, x17
               	asr	x2, x2, #33
               	add	x2, x2, x2, lsr #63
               	mov	x3, #0xb                // =11
               	msub	x2, x2, x3, x1
               	cmp	w2, #0x3
               	b.ne	<addr>
               	fmov	d0, d8
               	b	<addr>
               	mov	x17, #0xec4f            // =60495
               	movk	x17, #0x4ec4, lsl #16
               	mul	x2, x1, x17
               	asr	x2, x2, #34
               	add	x2, x2, x2, lsr #63
               	mov	x3, #0xd                // =13
               	msub	x2, x2, x3, x1
               	cmp	w2, #0x5
               	b.ne	<addr>
               	lsr	x2, x1, #63
               	add	x1, x1, x2
               	and	x1, x1, #0x1
               	sub	x1, x1, x2
               	mov	x16, #0x7f800000        // =2139095040
               	fmov	s0, w16
               	mov	x16, #0xff800000        // =4286578688
               	fmov	s1, w16
               	cmp	x1, #0x0
               	fcsel	s0, s0, s1, ne
               	fcvt	d0, s0
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	lsl	x17, x1, #3
               	sub	x1, x17, x1
               	mov	w1, w1
               	mov	x17, #0x8889            // =34953
               	movk	x17, #0x8888, lsl #16
               	mul	x3, x1, x17
               	lsr	x3, x3, #35
               	mov	x4, #0xf                // =15
               	msub	x1, x3, x4, x1
               	ldr	d0, [x2, x1, lsl #3]
               	b	<addr>
               	add	x0, x20, #0xa
               	cmp	w20, #0xa
               	mov	x16, #0xa0              // =160
               	csel	x0, x16, x0, eq
               	lsl	x25, x0, #3
               	add	x2, x21, x25
               	fmov	d9, #5.00000000
               	fmov	d0, d9
               	mov	x0, x24
               	mov	x1, x26
               	bl	<addr>
               	add	x2, x22, x25
               	fmov	d0, d9
               	mov	x0, x24
               	mov	x1, x27
               	bl	<addr>
               	mov	x0, x21
               	mov	x1, x22
               	mov	x2, #0x780              // =1920
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xa
               	b.le	<addr>
               	add	x24, x24, #0x1
               	cmp	w24, #0x28
               	b.le	<addr>
               	mov	x24, #-0x1              // =-1
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	add	x26, x21, #0x28
               	add	x27, x22, #0x28
               	mov	x20, #-0x9              // =-9
               	add	x23, x24, x24, lsl #1
               	mov	x0, #0x0                // =0
               	add	x1, x0, x23
               	add	x1, x1, x20
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	lsl	x17, x1, #3
               	sub	x1, x17, x1
               	mov	w1, w1
               	mov	x17, #0x8889            // =34953
               	movk	x17, #0x8888, lsl #16
               	mul	x3, x1, x17
               	lsr	x3, x3, #35
               	mov	x4, #0xf                // =15
               	msub	x1, x3, x4, x1
               	ldr	d0, [x2, x1, lsl #3]
               	fcvtzs	x1, d0
               	str	w1, [x22, x0, lsl #2]
               	str	w1, [x21, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0xf0
               	b.lt	<addr>
               	add	x0, x20, #0xa
               	cmp	w20, #0xa
               	mov	x16, #0xa0              // =160
               	csel	x0, x16, x0, eq
               	lsl	x25, x0, #2
               	add	x2, x21, x25
               	mov	x0, x24
               	mov	x1, x26
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	add	x2, x22, x25
               	mov	x0, x24
               	mov	x1, x27
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	mov	x0, x21
               	mov	x1, x22
               	mov	x2, #0x3c0              // =960
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xa
               	b.le	<addr>
               	add	x24, x24, #0x1
               	cmp	w24, #0x28
               	b.le	<addr>
               	mov	x24, #-0x1              // =-1
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	mov	x16, #0x7fc00000        // =2143289344
               	fmov	s0, w16
               	fcvt	d8, s0
               	add	x26, x21, #0x50
               	add	x27, x22, #0x50
               	mov	x20, #-0x9              // =-9
               	add	x23, x24, x24, lsl #1
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	d0, [x22, x0, lsl #3]
               	str	d0, [x21, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0xf0
               	b.ge	<addr>
               	add	x1, x0, x23
               	add	x1, x1, x20
               	mov	x17, #0xa2e9            // =41705
               	movk	x17, #0x2e8b, lsl #16
               	mul	x2, x1, x17
               	asr	x2, x2, #33
               	add	x2, x2, x2, lsr #63
               	mov	x3, #0xb                // =11
               	msub	x2, x2, x3, x1
               	cmp	w2, #0x3
               	b.ne	<addr>
               	fmov	d0, d8
               	b	<addr>
               	mov	x17, #0xec4f            // =60495
               	movk	x17, #0x4ec4, lsl #16
               	mul	x2, x1, x17
               	asr	x2, x2, #34
               	add	x2, x2, x2, lsr #63
               	mov	x3, #0xd                // =13
               	msub	x2, x2, x3, x1
               	cmp	w2, #0x5
               	b.ne	<addr>
               	lsr	x2, x1, #63
               	add	x1, x1, x2
               	and	x1, x1, #0x1
               	sub	x1, x1, x2
               	mov	x16, #0x7f800000        // =2139095040
               	fmov	s0, w16
               	mov	x16, #0xff800000        // =4286578688
               	fmov	s1, w16
               	cmp	x1, #0x0
               	fcsel	s0, s0, s1, ne
               	fcvt	d0, s0
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	lsl	x17, x1, #3
               	sub	x1, x17, x1
               	mov	w1, w1
               	mov	x17, #0x8889            // =34953
               	movk	x17, #0x8888, lsl #16
               	mul	x3, x1, x17
               	lsr	x3, x3, #35
               	mov	x4, #0xf                // =15
               	msub	x1, x3, x4, x1
               	ldr	d0, [x2, x1, lsl #3]
               	b	<addr>
               	add	x0, x20, #0xa
               	cmp	w20, #0xa
               	mov	x16, #0xa0              // =160
               	csel	x0, x16, x0, eq
               	lsl	x25, x0, #3
               	add	x2, x21, x25
               	fmov	d9, #5.00000000
               	fmov	d0, d9
               	mov	x0, x24
               	mov	x1, x26
               	bl	<addr>
               	add	x2, x22, x25
               	fmov	d0, d9
               	mov	x0, x24
               	mov	x1, x27
               	bl	<addr>
               	mov	x0, x21
               	mov	x1, x22
               	mov	x2, #0x780              // =1920
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xa
               	b.le	<addr>
               	add	x24, x24, #0x1
               	cmp	w24, #0x28
               	b.le	<addr>
               	mov	x24, #-0x1              // =-1
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	mov	x16, #0x7fc00000        // =2143289344
               	fmov	s0, w16
               	fcvt	d8, s0
               	add	x26, x21, #0x28
               	add	x27, x22, #0x28
               	mov	x20, #-0x9              // =-9
               	add	x23, x24, x24, lsl #1
               	mov	x0, #0x0                // =0
               	b	<addr>
               	fcvt	s0, d0
               	str	s0, [x22, x0, lsl #2]
               	str	s0, [x21, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0xf0
               	b.ge	<addr>
               	add	x1, x0, x23
               	add	x1, x1, x20
               	mov	x17, #0xa2e9            // =41705
               	movk	x17, #0x2e8b, lsl #16
               	mul	x2, x1, x17
               	asr	x2, x2, #33
               	add	x2, x2, x2, lsr #63
               	mov	x3, #0xb                // =11
               	msub	x2, x2, x3, x1
               	cmp	w2, #0x3
               	b.ne	<addr>
               	fmov	d0, d8
               	b	<addr>
               	mov	x17, #0xec4f            // =60495
               	movk	x17, #0x4ec4, lsl #16
               	mul	x2, x1, x17
               	asr	x2, x2, #34
               	add	x2, x2, x2, lsr #63
               	mov	x3, #0xd                // =13
               	msub	x2, x2, x3, x1
               	cmp	w2, #0x5
               	b.ne	<addr>
               	lsr	x2, x1, #63
               	add	x1, x1, x2
               	and	x1, x1, #0x1
               	sub	x1, x1, x2
               	mov	x16, #0x7f800000        // =2139095040
               	fmov	s0, w16
               	mov	x16, #0xff800000        // =4286578688
               	fmov	s1, w16
               	cmp	x1, #0x0
               	fcsel	s0, s0, s1, ne
               	fcvt	d0, s0
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	lsl	x17, x1, #3
               	sub	x1, x17, x1
               	mov	w1, w1
               	mov	x17, #0x8889            // =34953
               	movk	x17, #0x8888, lsl #16
               	mul	x3, x1, x17
               	lsr	x3, x3, #35
               	mov	x4, #0xf                // =15
               	msub	x1, x3, x4, x1
               	ldr	d0, [x2, x1, lsl #3]
               	b	<addr>
               	add	x0, x20, #0xa
               	cmp	w20, #0xa
               	mov	x16, #0xa0              // =160
               	csel	x0, x16, x0, eq
               	lsl	x25, x0, #2
               	add	x2, x21, x25
               	fmov	s9, #5.00000000
               	fmov	d0, d9
               	mov	x0, x24
               	mov	x1, x26
               	bl	<addr>
               	add	x2, x22, x25
               	fmov	d0, d9
               	mov	x0, x24
               	mov	x1, x27
               	bl	<addr>
               	mov	x0, x21
               	mov	x1, x22
               	mov	x2, #0x3c0              // =960
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xa
               	b.le	<addr>
               	add	x24, x24, #0x1
               	cmp	w24, #0x28
               	b.le	<addr>
               	mov	x24, #-0x1              // =-1
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	add	x26, x21, #0x28
               	add	x27, x22, #0x28
               	mov	x20, #-0x9              // =-9
               	add	x23, x24, x24, lsl #1
               	mov	x0, #0x0                // =0
               	add	x1, x0, x23
               	add	x1, x1, x20
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	lsl	x17, x1, #3
               	sub	x1, x17, x1
               	mov	w1, w1
               	mov	x17, #0x8889            // =34953
               	movk	x17, #0x8888, lsl #16
               	mul	x3, x1, x17
               	lsr	x3, x3, #35
               	mov	x4, #0xf                // =15
               	msub	x1, x3, x4, x1
               	ldr	d0, [x2, x1, lsl #3]
               	fcvtzs	x1, d0
               	str	w1, [x22, x0, lsl #2]
               	str	w1, [x21, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0xf0
               	b.lt	<addr>
               	add	x0, x20, #0xa
               	cmp	w20, #0xa
               	mov	x16, #0xa0              // =160
               	csel	x0, x16, x0, eq
               	lsl	x25, x0, #2
               	add	x2, x21, x25
               	mov	x0, x24
               	mov	x1, x26
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	add	x2, x22, x25
               	mov	x0, x24
               	mov	x1, x27
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	mov	x0, x21
               	mov	x1, x22
               	mov	x2, #0x3c0              // =960
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xa
               	b.le	<addr>
               	add	x24, x24, #0x1
               	cmp	w24, #0x28
               	b.le	<addr>
               	mov	x24, #-0x1              // =-1
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	add	x26, x21, #0xa
               	add	x27, x22, #0xa
               	mov	x20, #-0x9              // =-9
               	add	x23, x24, x24, lsl #1
               	mov	x0, #0x0                // =0
               	add	x1, x0, x23
               	add	x1, x1, x20
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	lsl	x17, x1, #3
               	sub	x1, x17, x1
               	mov	w1, w1
               	mov	x17, #0x8889            // =34953
               	movk	x17, #0x8888, lsl #16
               	mul	x3, x1, x17
               	lsr	x3, x3, #35
               	mov	x4, #0xf                // =15
               	msub	x1, x3, x4, x1
               	ldr	d0, [x2, x1, lsl #3]
               	fcvtzs	x1, d0
               	strb	w1, [x22, x0]
               	strb	w1, [x21, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0xf0
               	b.lt	<addr>
               	add	x0, x20, #0xa
               	cmp	w20, #0xa
               	mov	x16, #0xa0              // =160
               	csel	x25, x16, x0, eq
               	add	x2, x21, x25
               	mov	x0, x24
               	mov	x1, x26
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	add	x2, x22, x25
               	mov	x0, x24
               	mov	x1, x27
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	mov	x0, x21
               	mov	x1, x22
               	mov	x2, #0xf0               // =240
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xa
               	b.le	<addr>
               	add	x24, x24, #0x1
               	cmp	w24, #0x28
               	b.le	<addr>
               	mov	x24, #-0x1              // =-1
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	mov	x16, #0x7fc00000        // =2143289344
               	fmov	s0, w16
               	fcvt	d8, s0
               	add	x26, x21, #0x28
               	add	x27, x22, #0x28
               	mov	x20, #-0x9              // =-9
               	add	x23, x24, x24, lsl #1
               	mov	x0, #0x0                // =0
               	b	<addr>
               	fcvt	s0, d0
               	str	s0, [x22, x0, lsl #2]
               	str	s0, [x21, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0xf0
               	b.ge	<addr>
               	add	x1, x0, x23
               	add	x1, x1, x20
               	mov	x17, #0xa2e9            // =41705
               	movk	x17, #0x2e8b, lsl #16
               	mul	x2, x1, x17
               	asr	x2, x2, #33
               	add	x2, x2, x2, lsr #63
               	mov	x3, #0xb                // =11
               	msub	x2, x2, x3, x1
               	cmp	w2, #0x3
               	b.ne	<addr>
               	fmov	d0, d8
               	b	<addr>
               	mov	x17, #0xec4f            // =60495
               	movk	x17, #0x4ec4, lsl #16
               	mul	x2, x1, x17
               	asr	x2, x2, #34
               	add	x2, x2, x2, lsr #63
               	mov	x3, #0xd                // =13
               	msub	x2, x2, x3, x1
               	cmp	w2, #0x5
               	b.ne	<addr>
               	lsr	x2, x1, #63
               	add	x1, x1, x2
               	and	x1, x1, #0x1
               	sub	x1, x1, x2
               	mov	x16, #0x7f800000        // =2139095040
               	fmov	s0, w16
               	mov	x16, #0xff800000        // =4286578688
               	fmov	s1, w16
               	cmp	x1, #0x0
               	fcsel	s0, s0, s1, ne
               	fcvt	d0, s0
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	lsl	x17, x1, #3
               	sub	x1, x17, x1
               	mov	w1, w1
               	mov	x17, #0x8889            // =34953
               	movk	x17, #0x8888, lsl #16
               	mul	x3, x1, x17
               	lsr	x3, x3, #35
               	mov	x4, #0xf                // =15
               	msub	x1, x3, x4, x1
               	ldr	d0, [x2, x1, lsl #3]
               	b	<addr>
               	add	x0, x20, #0xa
               	cmp	w20, #0xa
               	mov	x16, #0xa0              // =160
               	csel	x0, x16, x0, eq
               	lsl	x25, x0, #2
               	add	x2, x21, x25
               	fmov	s9, #5.00000000
               	fmov	d0, d9
               	mov	x0, x24
               	mov	x1, x26
               	bl	<addr>
               	add	x2, x22, x25
               	fmov	d0, d9
               	mov	x0, x24
               	mov	x1, x27
               	bl	<addr>
               	mov	x0, x21
               	mov	x1, x22
               	mov	x2, #0x3c0              // =960
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xa
               	b.le	<addr>
               	add	x24, x24, #0x1
               	cmp	w24, #0x28
               	b.le	<addr>
               	mov	x24, #-0x1              // =-1
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	add	x26, x21, #0x14
               	add	x27, x22, #0x14
               	mov	x20, #-0x9              // =-9
               	add	x23, x24, x24, lsl #1
               	mov	x0, #0x0                // =0
               	add	x1, x0, x23
               	add	x1, x1, x20
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	lsl	x17, x1, #3
               	sub	x1, x17, x1
               	mov	w1, w1
               	mov	x17, #0x8889            // =34953
               	movk	x17, #0x8888, lsl #16
               	mul	x3, x1, x17
               	lsr	x3, x3, #35
               	mov	x4, #0xf                // =15
               	msub	x1, x3, x4, x1
               	ldr	d0, [x2, x1, lsl #3]
               	fcvtzs	x1, d0
               	strh	w1, [x22, x0, lsl #1]
               	strh	w1, [x21, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0xf0
               	b.lt	<addr>
               	add	x0, x20, #0xa
               	cmp	w20, #0xa
               	mov	x16, #0xa0              // =160
               	csel	x0, x16, x0, eq
               	lsl	x25, x0, #1
               	add	x2, x21, x25
               	mov	x0, x24
               	mov	x1, x26
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	add	x2, x22, x25
               	mov	x0, x24
               	mov	x1, x27
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	mov	x0, x21
               	mov	x1, x22
               	mov	x2, #0x1e0              // =480
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xa
               	b.le	<addr>
               	add	x24, x24, #0x1
               	cmp	w24, #0x28
               	b.le	<addr>
               	mov	x24, #-0x1              // =-1
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	add	x26, x21, #0x28
               	add	x27, x22, #0x28
               	mov	x20, #-0x9              // =-9
               	add	x23, x24, x24, lsl #1
               	mov	x0, #0x0                // =0
               	add	x1, x0, x23
               	add	x1, x1, x20
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	lsl	x17, x1, #3
               	sub	x1, x17, x1
               	mov	w1, w1
               	mov	x17, #0x8889            // =34953
               	movk	x17, #0x8888, lsl #16
               	mul	x3, x1, x17
               	lsr	x3, x3, #35
               	mov	x4, #0xf                // =15
               	msub	x1, x3, x4, x1
               	ldr	d0, [x2, x1, lsl #3]
               	fcvtzs	x1, d0
               	str	w1, [x22, x0, lsl #2]
               	str	w1, [x21, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0xf0
               	b.lt	<addr>
               	add	x0, x20, #0xa
               	cmp	w20, #0xa
               	mov	x16, #0xa0              // =160
               	csel	x0, x16, x0, eq
               	lsl	x25, x0, #2
               	add	x2, x21, x25
               	mov	x0, x24
               	mov	x1, x26
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	add	x2, x22, x25
               	mov	x0, x24
               	mov	x1, x27
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	mov	x0, x21
               	mov	x1, x22
               	mov	x2, #0x3c0              // =960
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xa
               	b.le	<addr>
               	add	x24, x24, #0x1
               	cmp	w24, #0x28
               	b.le	<addr>
               	mov	x0, #0x0                // =0
               	mov	x3, #0x25               // =37
               	mov	x4, #0x79b1             // =31153
               	movk	x4, #0x9e37, lsl #16
               	add	x5, sp, #0x50
               	add	x6, sp, #0xa0
               	add	x7, sp, #0x1e0
               	mul	x1, x0, x4
               	str	w1, [x6, x0, lsl #2]
               	mul	x1, x0, x3
               	strb	w1, [x5, x0]
               	add	x1, x0, #0x1
               	str	w1, [x7, x0, lsl #2]
               	mul	x2, x1, x4
               	str	w2, [x6, x1, lsl #2]
               	mul	x2, x1, x3
               	strb	w2, [x5, x1]
               	add	x2, x0, #0x2
               	str	w2, [x7, x1, lsl #2]
               	mul	x1, x2, x4
               	str	w1, [x6, x2, lsl #2]
               	mul	x1, x2, x3
               	strb	w1, [x5, x2]
               	add	x1, x0, #0x3
               	str	w1, [x7, x2, lsl #2]
               	mul	x2, x1, x4
               	str	w2, [x6, x1, lsl #2]
               	mul	x2, x1, x3
               	strb	w2, [x5, x1]
               	add	x0, x0, #0x4
               	str	w0, [x7, x1, lsl #2]
               	cmp	w0, #0x50
               	b.lt	<addr>
               	mov	x20, #0x0               // =0
               	mov	x0, x20
               	add	x1, sp, #0xa0
               	bl	<addr>
               	mov	x21, x0
               	mov	x0, x20
               	add	x1, sp, #0xa0
               	bl	<addr>
               	cmp	w21, w0
               	b.ne	<addr>
               	mov	x0, x20
               	add	x1, sp, #0x50
               	bl	<addr>
               	and	x21, x0, #0xff
               	mov	x0, x20
               	add	x1, sp, #0x50
               	bl	<addr>
               	and	x0, x0, #0xff
               	cmp	w21, w0
               	b.ne	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x28
               	b.le	<addr>
               	mov	x0, #0x28               // =40
               	add	x1, sp, #0x1e0
               	bl	<addr>
               	cmp	w0, #0x77
               	mov	x17, #0x4               // =4
               	csel	x0, xzr, x17, eq
               	ldp	x26, x27, [sp, #0x40]
               	ldp	x24, x25, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x320
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3                // =3
               	ldp	x26, x27, [sp, #0x40]
               	ldp	x24, x25, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x320
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2                // =2
               	ldp	x26, x27, [sp, #0x40]
               	ldp	x24, x25, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x320
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x24
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x26, x27, [sp, #0x40]
               	ldp	x24, x25, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x320
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x24
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x26, x27, [sp, #0x40]
               	ldp	x24, x25, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x320
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x24
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x26, x27, [sp, #0x40]
               	ldp	x24, x25, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x320
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x24
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x26, x27, [sp, #0x40]
               	ldp	x24, x25, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x320
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x24
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x26, x27, [sp, #0x40]
               	ldp	x24, x25, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x320
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x24
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x26, x27, [sp, #0x40]
               	ldp	x24, x25, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x320
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x24
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x26, x27, [sp, #0x40]
               	ldp	x24, x25, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x320
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x24
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x26, x27, [sp, #0x40]
               	ldp	x24, x25, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x320
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x24
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x26, x27, [sp, #0x40]
               	ldp	x24, x25, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x320
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x24
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x26, x27, [sp, #0x40]
               	ldp	x24, x25, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x320
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x24
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x26, x27, [sp, #0x40]
               	ldp	x24, x25, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x320
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x24
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x26, x27, [sp, #0x40]
               	ldp	x24, x25, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x320
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x24
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x26, x27, [sp, #0x40]
               	ldp	x24, x25, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x320
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x24
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x26, x27, [sp, #0x40]
               	ldp	x24, x25, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x320
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x24
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x26, x27, [sp, #0x40]
               	ldp	x24, x25, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x320
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x24
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x26, x27, [sp, #0x40]
               	ldp	x24, x25, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x320
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x24
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x26, x27, [sp, #0x40]
               	ldp	x24, x25, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x320
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x24
               	mov	x2, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x26, x27, [sp, #0x40]
               	ldp	x24, x25, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x320
               	ldp	x29, x30, [sp], #0x10
               	ret
