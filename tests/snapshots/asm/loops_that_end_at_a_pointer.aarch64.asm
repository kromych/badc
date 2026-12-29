
loops_that_end_at_a_pointer.aarch64:	file format elf64-littleaarch64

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

<until>:
               	mov	x2, #0x0                // =0
               	sub	x3, x1, x0
               	lsr	x3, x3, #3
               	cmp	x3, #0x4
               	b.lo	<addr>
               	and	x2, x3, #0xfffffffffffffffc
               	lsl	x5, x2, #3
               	mov	x3, #0x0                // =0
               	add	x4, x0, x3
               	ldp	q1, q2, [x4]
               	fmul	v1.2d, v1.2d, v0.d[0]
               	fmul	v2.2d, v2.2d, v0.d[0]
               	stp	q1, q2, [x4]
               	add	x3, x3, #0x20
               	cmp	x3, x5
               	b.ne	<addr>
               	add	x3, x0, x2, lsl #3
               	cmp	x3, x1
               	b.eq	<addr>
               	ldr	d1, [x3]
               	fmul	d1, d1, d0
               	str	d1, [x3]
               	add	x2, x2, #0x1
               	add	x3, x0, x2, lsl #3
               	cmp	x3, x1
               	b.ne	<addr>
               	ret

<below>:
               	mov	x2, #0x0                // =0
               	sub	x3, x1, x0
               	cmp	x0, x1
               	csel	x3, x3, xzr, ls
               	lsr	x3, x3, #3
               	cmp	x3, #0x4
               	b.lo	<addr>
               	and	x2, x3, #0xfffffffffffffffc
               	lsl	x5, x2, #3
               	mov	x3, #0x0                // =0
               	add	x4, x0, x3
               	ldp	q1, q2, [x4]
               	fmul	v1.2d, v1.2d, v0.d[0]
               	fmul	v2.2d, v2.2d, v0.d[0]
               	stp	q1, q2, [x4]
               	add	x3, x3, #0x20
               	cmp	x3, x5
               	b.ne	<addr>
               	add	x3, x0, x2, lsl #3
               	cmp	x3, x1
               	b.hs	<addr>
               	ldr	d1, [x3]
               	fmul	d1, d1, d0
               	str	d1, [x3]
               	add	x2, x2, #0x1
               	add	x3, x0, x2, lsl #3
               	cmp	x3, x1
               	b.lo	<addr>
               	ret

<up_to>:
               	mov	x2, #0x0                // =0
               	sub	x3, x1, x0
               	cmp	x0, x1
               	csel	x3, x3, xzr, ls
               	lsr	x3, x3, #2
               	cmp	x3, #0x8
               	b.lo	<addr>
               	and	x2, x3, #0xfffffffffffffff8
               	lsl	x5, x2, #2
               	mov	x3, #0x0                // =0
               	dup	v1.4s, v0.s[0]
               	add	x4, x0, x3
               	ldp	q2, q3, [x4]
               	fadd	v2.4s, v2.4s, v1.4s
               	fadd	v3.4s, v3.4s, v1.4s
               	stp	q2, q3, [x4]
               	add	x3, x3, #0x20
               	cmp	x3, x5
               	b.ne	<addr>
               	add	x3, x0, x2, lsl #2
               	cmp	x3, x1
               	b.hi	<addr>
               	ldr	s1, [x3]
               	fadd	s1, s1, s0
               	str	s1, [x3]
               	add	x2, x2, #0x1
               	add	x3, x0, x2, lsl #2
               	cmp	x3, x1
               	b.ls	<addr>
               	ret

<above>:
               	cmp	x1, x0
               	b.ls	<addr>
               	ldrsh	x2, [x0]
               	sub	x2, x2, #0x5
               	strh	w2, [x0]
               	add	x0, x0, #0x2
               	cmp	x1, x0
               	b.hi	<addr>
               	ret

<tail>:
               	add	x3, x0, #0x10
               	mov	x2, #0x0                // =0
               	add	x4, x0, x1, lsl #3
               	sub	x5, x4, x3
               	cmp	x3, x4
               	csel	x4, x5, xzr, ls
               	lsr	x5, x4, #3
               	add	x4, x0, x1, lsl #3
               	cmp	x5, #0x4
               	b.lo	<addr>
               	and	x2, x5, #0xfffffffffffffffc
               	lsl	x5, x2, #3
               	mov	x0, #0x0                // =0
               	add	x1, x3, x0
               	ldp	q1, q2, [x1]
               	fmul	v1.2d, v1.2d, v0.d[0]
               	fmul	v2.2d, v2.2d, v0.d[0]
               	stp	q1, q2, [x1]
               	add	x0, x0, #0x20
               	cmp	x0, x5
               	b.ne	<addr>
               	add	x0, x3, x2, lsl #3
               	cmp	x0, x4
               	b.hs	<addr>
               	ldr	d1, [x0]
               	fmul	d1, d1, d0
               	str	d1, [x0]
               	add	x2, x2, #0x1
               	add	x0, x3, x2, lsl #3
               	cmp	x0, x4
               	b.lo	<addr>
               	ret

<flip>:
               	mov	x2, #0x0                // =0
               	sub	x3, x1, x0
               	cmp	x0, x1
               	csel	x3, x3, xzr, ls
               	mov	x5, #0x81               // =129
               	cmp	x3, #0x20
               	b.lo	<addr>
               	and	x2, x3, #0xfffffffffffffff0
               	mov	x3, #0x0                // =0
               	movi	v0.16b, #0x81
               	add	x4, x0, x3
               	ldr	q1, [x4]
               	eor	v1.16b, v1.16b, v0.16b
               	str	q1, [x4]
               	add	x3, x3, #0x10
               	cmp	x3, x2
               	b.ne	<addr>
               	add	x3, x0, x2
               	cmp	x3, x1
               	b.hs	<addr>
               	ldrb	w4, [x3]
               	eor	x4, x4, x5
               	strb	w4, [x3]
               	add	x2, x2, #0x1
               	add	x3, x0, x2
               	cmp	x3, x1
               	b.lo	<addr>
               	ret

<eights>:
               	mov	x2, #0x0                // =0
               	sub	x3, x1, x0
               	cmp	x0, x1
               	csel	x3, x3, xzr, ls
               	lsr	x3, x3, #3
               	cmp	x3, #0x4
               	b.lo	<addr>
               	and	x2, x3, #0xfffffffffffffffc
               	lsl	x5, x2, #3
               	mov	x3, #0x0                // =0
               	add	x4, x0, x3
               	ldp	q1, q2, [x4]
               	fmul	v1.2d, v1.2d, v0.d[0]
               	fmul	v2.2d, v2.2d, v0.d[0]
               	stp	q1, q2, [x4]
               	add	x3, x3, #0x20
               	cmp	x3, x5
               	b.ne	<addr>
               	add	x3, x0, x2, lsl #3
               	cmp	x3, x1
               	b.hs	<addr>
               	ldr	d1, [x3]
               	fmul	d1, d1, d0
               	str	d1, [x3]
               	add	x2, x2, #0x1
               	add	x3, x0, x2, lsl #3
               	cmp	x3, x1
               	b.lo	<addr>
               	ret

<zeros>:
               	mov	x4, x0
               	mov	x0, #0x0                // =0
               	mov	x2, #0x0                // =0
               	sub	x3, x1, x4
               	cmp	x3, #0x20
               	b.lo	<addr>
               	and	x2, x3, #0xfffffffffffffff0
               	mov	x3, #0x0                // =0
               	movi	v1.2d, #0000000000000000
               	movi	v2.16b, #0x1
               	movi	v0.2d, #0000000000000000
               	ldr	q3, [x4, x3]
               	cmeq	v3.16b, v3.16b, v1.16b
               	and	v3.16b, v3.16b, v2.16b
               	uaddlp	v3.8h, v3.16b
               	uaddlp	v3.4s, v3.8h
               	uadalp	v0.2d, v3.4s
               	add	x3, x3, #0x10
               	cmp	x3, x2
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x0, v0.d[0]
               	add	x3, x4, x2
               	cmp	x3, x1
               	b.eq	<addr>
               	ldrb	w3, [x3]
               	cmp	w3, #0x0
               	cset	x3, eq
               	add	x0, x0, x3
               	add	x2, x2, #0x1
               	add	x3, x4, x2
               	cmp	x3, x1
               	b.ne	<addr>
               	ret

<others>:
               	mov	x4, x0
               	mov	x0, #0x0                // =0
               	mov	x2, #0x0                // =0
               	sub	x3, x1, x4
               	cmp	x4, x1
               	csel	x3, x3, xzr, ls
               	cmp	x3, #0x20
               	b.lo	<addr>
               	and	x2, x3, #0xfffffffffffffff0
               	mov	x3, #0x0                // =0
               	movi	v1.16b, #0x2
               	movi	v2.2d, #0xffffffffffffffff
               	movi	v3.16b, #0x1
               	movi	v0.2d, #0000000000000000
               	ldr	q4, [x4, x3]
               	cmeq	v4.16b, v4.16b, v1.16b
               	eor	v4.16b, v4.16b, v2.16b
               	and	v4.16b, v4.16b, v3.16b
               	uaddlp	v4.8h, v4.16b
               	uaddlp	v4.4s, v4.8h
               	uadalp	v0.2d, v4.4s
               	add	x3, x3, #0x10
               	cmp	x3, x2
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x0, v0.d[0]
               	add	x3, x4, x2
               	cmp	x3, x1
               	b.hs	<addr>
               	ldrb	w3, [x3]
               	cmp	w3, #0x2
               	cinc	x0, x0, ne
               	add	x2, x2, #0x1
               	add	x3, x4, x2
               	cmp	x3, x1
               	b.lo	<addr>
               	ret

<sum>:
               	movi	d0, #0000000000000000
               	cmp	x0, x1
               	b.hs	<addr>
               	ldr	d1, [x0], #0x8
               	fadd	d0, d0, d1
               	cmp	x0, x1
               	b.lo	<addr>
               	ret

<differences>:
               	mov	x3, #0x0                // =0
               	sub	x4, x2, #0x1
               	cmp	x2, #0x0
               	csel	x4, x4, xzr, ne
               	cmp	x4, #0x8
               	b.lo	<addr>
               	and	x3, x4, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	add	x6, x1, #0x4
               	mov	x4, #0x0                // =0
               	ldr	q0, [x6, x4]
               	ldr	q1, [x1, x4]
               	sub	v0.4s, v0.4s, v1.4s
               	str	q0, [x0, x4]
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	add	x4, x3, #0x1
               	cmp	x4, x2
               	b.hs	<addr>
               	ldrsw	x5, [x1, x4, lsl #2]
               	ldrsw	x6, [x1, x3, lsl #2]
               	sub	x5, x5, x6
               	str	w5, [x0, x3, lsl #2]
               	mov	x3, x4
               	add	x4, x3, #0x1
               	cmp	x4, x2
               	b.lo	<addr>
               	ret

<pairs>:
               	mov	x3, #0x0                // =0
               	sub	x4, x2, #0x2
               	add	x5, x4, #0x1
               	cmn	x4, #0x1
               	csel	x4, x5, xzr, ge
               	sub	x6, x2, #0x2
               	cmp	x4, #0x8
               	b.lo	<addr>
               	and	x3, x4, #0xfffffffffffffffc
               	lsl	x4, x3, #2
               	add	x5, x1, #0x4
               	mov	x2, #0x0                // =0
               	ldr	q0, [x1, x2]
               	ldr	q1, [x5, x2]
               	add	v0.4s, v0.4s, v1.4s
               	str	q0, [x0, x2]
               	add	x2, x2, #0x10
               	cmp	x2, x4
               	b.ne	<addr>
               	cmp	x3, x6
               	b.gt	<addr>
               	ldrsw	x4, [x1, x3, lsl #2]
               	add	x2, x3, #0x1
               	ldrsw	x5, [x1, x2, lsl #2]
               	add	x4, x4, x5
               	str	w4, [x0, x3, lsl #2]
               	mov	x3, x2
               	cmp	x3, x6
               	b.le	<addr>
               	ret

<meet>:
               	cmp	x0, x1
               	b.hs	<addr>
               	ldrsw	x2, [x0], #0x4
               	add	x2, x2, #0x1
               	stur	w2, [x0, #-0x4]
               	sub	x1, x1, #0x4
               	cmp	x0, x1
               	b.lo	<addr>
               	ret

<found>:
               	mov	x5, x0
               	mov	x2, #0x0                // =0
               	sub	x0, x1, x5
               	cmp	x5, x1
               	csel	x0, x0, xzr, ls
               	lsr	x0, x0, #3
               	fmov	d1, #1.00000000
               	cmp	x0, #0x4
               	b.lo	<addr>
               	and	x2, x0, #0xfffffffffffffffc
               	lsl	x0, x2, #3
               	mov	x3, #0x0                // =0
               	fmov	d0, #1.00000000
               	dup	v0.2d, v0.d[0]
               	add	x4, x5, x3
               	ldp	q2, q3, [x4]
               	fadd	v2.2d, v2.2d, v0.2d
               	fadd	v3.2d, v3.2d, v0.2d
               	stp	q2, q3, [x4]
               	add	x3, x3, #0x20
               	cmp	x3, x0
               	b.ne	<addr>
               	add	x0, x5, x2, lsl #3
               	cmp	x0, x1
               	b.hs	<addr>
               	ldr	d0, [x0]
               	fadd	d0, d0, d1
               	str	d0, [x0]
               	add	x2, x2, #0x1
               	add	x0, x5, x2, lsl #3
               	cmp	x0, x1
               	b.lo	<addr>
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x710
               	str	d8, [sp]
               	stp	x20, x21, [sp, #0x10]
               	stp	x22, x23, [sp, #0x20]
               	stp	x24, x25, [sp, #0x30]
               	stp	x26, x27, [sp, #0x40]
               	str	x28, [sp, #0x50]
               	add	x0, sp, #0x1b0
               	add	x23, x0, #0x40
               	add	x0, sp, #0x448
               	add	x20, x0, #0x40
               	add	x0, sp, #0x590
               	add	x25, x0, #0x20
               	add	x0, sp, #0x638
               	add	x26, x0, #0x10
               	add	x0, sp, #0x3f0
               	add	x27, x0, #0x8
               	add	x0, sp, #0x688
               	add	x21, x0, #0x8
               	add	x0, sp, #0x60
               	add	x28, x0, #0x20
               	add	x0, sp, #0x2f8
               	add	x22, x0, #0x20
               	str	wzr, [sp, #0x6e0]
               	b	<addr>
               	ldrsw	x0, [sp, #0x6e0]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0x6e0]
               	ldrsw	x0, [sp, #0x6e0]
               	cmp	w0, #0x43
               	b.gt	<addr>
               	add	x2, sp, #0x1b0
               	add	x3, sp, #0x448
               	mov	x0, #0x0                // =0
               	mul	x1, x0, x0
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0x7                // =7
               	msub	x1, x4, x5, x1
               	scvtf	d0, x1
               	str	d0, [x3, x0, lsl #3]
               	str	d0, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x53
               	b.lt	<addr>
               	ldrsw	x0, [sp, #0x6e0]
               	add	x1, x23, x0, lsl #3
               	fmov	d8, #3.00000000
               	fmov	d0, d8
               	mov	x0, x23
               	bl	<addr>
               	str	wzr, [sp, #0x6e8]
               	b	<addr>
               	ldrsw	x0, [sp, #0x6e8]
               	ldr	d0, [x20, x0, lsl #3]
               	fmul	d0, d0, d8
               	str	d0, [x20, x0, lsl #3]
               	ldrsw	x0, [sp, #0x6e8]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0x6e8]
               	ldrsw	x0, [sp, #0x6e8]
               	ldrsw	x1, [sp, #0x6e0]
               	cmp	w0, w1
               	b.lt	<addr>
               	ldrsw	x24, [sp, #0x6e0]
               	add	x0, sp, #0x1b0
               	add	x1, sp, #0x448
               	mov	x2, #0x298              // =664
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x2, x24
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldrsw	x0, [sp, #0x6e0]
               	add	x0, x23, x0, lsl #3
               	sub	x1, x0, #0x8
               	fmov	d8, #0.50000000
               	fmov	d0, d8
               	mov	x0, x23
               	bl	<addr>
               	str	wzr, [sp, #0x6e8]
               	b	<addr>
               	ldrsw	x0, [sp, #0x6e8]
               	ldr	d0, [x20, x0, lsl #3]
               	fmul	d0, d0, d8
               	str	d0, [x20, x0, lsl #3]
               	ldrsw	x0, [sp, #0x6e8]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0x6e8]
               	ldrsw	x0, [sp, #0x6e8]
               	ldrsw	x1, [sp, #0x6e0]
               	sub	x1, x1, #0x1
               	cmp	w0, w1
               	b.lt	<addr>
               	ldrsw	x24, [sp, #0x6e0]
               	add	x0, sp, #0x1b0
               	add	x1, sp, #0x448
               	mov	x2, #0x298              // =664
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x2, x24
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldrsw	x1, [sp, #0x6e0]
               	fmov	d8, #2.00000000
               	fmov	d0, d8
               	mov	x0, x23
               	bl	<addr>
               	mov	x0, #0x2                // =2
               	str	w0, [sp, #0x6e8]
               	b	<addr>
               	ldrsw	x0, [sp, #0x6e8]
               	ldr	d0, [x20, x0, lsl #3]
               	fmul	d0, d0, d8
               	str	d0, [x20, x0, lsl #3]
               	ldrsw	x0, [sp, #0x6e8]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0x6e8]
               	ldrsw	x0, [sp, #0x6e8]
               	ldrsw	x1, [sp, #0x6e0]
               	cmp	w0, w1
               	b.lt	<addr>
               	ldrsw	x24, [sp, #0x6e0]
               	add	x0, sp, #0x1b0
               	add	x1, sp, #0x448
               	mov	x2, #0x298              // =664
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x2, x24
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	str	xzr, [sp, #0x6f0]
               	str	wzr, [sp, #0x6e8]
               	b	<addr>
               	ldr	d0, [sp, #0x6f0]
               	ldrsw	x0, [sp, #0x6e8]
               	ldr	d1, [x20, x0, lsl #3]
               	fadd	d0, d0, d1
               	str	d0, [sp, #0x6f0]
               	ldrsw	x0, [sp, #0x6e8]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0x6e8]
               	ldrsw	x0, [sp, #0x6e8]
               	ldrsw	x1, [sp, #0x6e0]
               	cmp	w0, w1
               	b.lt	<addr>
               	ldrsw	x24, [sp, #0x6e0]
               	ldrsw	x0, [sp, #0x6e0]
               	add	x1, x23, x0, lsl #3
               	mov	x0, x23
               	bl	<addr>
               	ldr	d1, [sp, #0x6f0]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x2, x24
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldrsw	x24, [sp, #0x6e0]
               	ldrsw	x0, [sp, #0x6e0]
               	add	x0, x23, x0, lsl #3
               	mov	x1, x23
               	bl	<addr>
               	movi	d1, #0000000000000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x2, x24
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldrsw	x24, [sp, #0x6e0]
               	ldrsw	x0, [sp, #0x6e0]
               	add	x1, x23, x0, lsl #3
               	mov	x0, x23
               	bl	<addr>
               	sub	x0, x0, x23
               	asr	x0, x0, #3
               	scvtf	d0, x0
               	ldrsw	x0, [sp, #0x6e0]
               	scvtf	d1, x0
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x2, x24
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	str	wzr, [sp, #0x6e8]
               	b	<addr>
               	ldrsw	x0, [sp, #0x6e8]
               	ldr	d0, [x20, x0, lsl #3]
               	fmov	d1, #1.00000000
               	fadd	d0, d0, d1
               	str	d0, [x20, x0, lsl #3]
               	ldrsw	x0, [sp, #0x6e8]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0x6e8]
               	ldrsw	x0, [sp, #0x6e8]
               	ldrsw	x1, [sp, #0x6e0]
               	cmp	w0, w1
               	b.lt	<addr>
               	ldrsw	x24, [sp, #0x6e0]
               	add	x0, sp, #0x1b0
               	add	x1, sp, #0x448
               	mov	x2, #0x298              // =664
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x2, x24
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	str	wzr, [sp, #0x6f8]
               	b	<addr>
               	ldrsw	x0, [sp, #0x6f8]
               	add	x0, x0, #0x3
               	str	w0, [sp, #0x6f8]
               	ldrsw	x0, [sp, #0x6f8]
               	cmp	w0, #0x8
               	b.ge	<addr>
               	ldrsw	x0, [sp, #0x6e0]
               	cmp	w0, #0x0
               	b.le	<addr>
               	ldrsw	x0, [sp, #0x6e0]
               	add	x0, x23, x0, lsl #3
               	sub	x0, x0, #0x8
               	ldrsw	x1, [sp, #0x6f8]
               	add	x1, x0, x1
               	fmov	d8, #1.50000000
               	fmov	d0, d8
               	mov	x0, x23
               	bl	<addr>
               	str	wzr, [sp, #0x6e8]
               	b	<addr>
               	ldrsw	x0, [sp, #0x6e8]
               	ldr	d0, [x20, x0, lsl #3]
               	fmul	d0, d0, d8
               	str	d0, [x20, x0, lsl #3]
               	ldrsw	x0, [sp, #0x6e8]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0x6e8]
               	ldrsw	x0, [sp, #0x6e8]
               	ldrsw	x1, [sp, #0x6e0]
               	sub	x1, x1, #0x1
               	ldrsw	x2, [sp, #0x6f8]
               	cmp	w2, #0x0
               	cset	x2, gt
               	add	x1, x1, x2
               	cmp	w0, w1
               	b.lt	<addr>
               	ldrsw	x24, [sp, #0x6e0]
               	add	x0, sp, #0x1b0
               	add	x1, sp, #0x448
               	mov	x2, #0x298              // =664
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x2, x24
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	b	<addr>
               	add	x3, sp, #0x2f8
               	add	x0, x3, #0x20
               	add	x4, sp, #0x590
               	mov	x1, #0x0                // =0
               	mul	x2, x1, x1
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x5, x2, x17
               	lsr	x5, x5, #32
               	mov	x6, #0x7                // =7
               	msub	x2, x5, x6, x2
               	scvtf	s0, x2
               	str	s0, [x4, x1, lsl #2]
               	str	s0, [x3, x1, lsl #2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x53
               	b.lt	<addr>
               	ldrsw	x1, [sp, #0x6e0]
               	add	x1, x0, x1, lsl #2
               	fmov	s8, #0.25000000
               	fmov	d0, d8
               	bl	<addr>
               	str	wzr, [sp, #0x6e8]
               	b	<addr>
               	ldrsw	x0, [sp, #0x6e8]
               	ldr	s0, [x25, x0, lsl #2]
               	fadd	s0, s0, s8
               	str	s0, [x25, x0, lsl #2]
               	ldrsw	x0, [sp, #0x6e8]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0x6e8]
               	ldrsw	x0, [sp, #0x6e8]
               	ldrsw	x1, [sp, #0x6e0]
               	cmp	w0, w1
               	b.le	<addr>
               	ldrsw	x24, [sp, #0x6e0]
               	add	x0, sp, #0x2f8
               	add	x1, sp, #0x590
               	mov	x2, #0x14c              // =332
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x2, x24
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	add	x3, sp, #0x3a0
               	add	x0, x3, #0x10
               	add	x4, sp, #0x638
               	mov	x1, #0x0                // =0
               	mul	x2, x1, x1
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x5, x2, x17
               	lsr	x5, x5, #32
               	mov	x6, #0x7                // =7
               	msub	x2, x5, x6, x2
               	strh	w2, [x4, x1, lsl #1]
               	strh	w2, [x3, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x53
               	b.lt	<addr>
               	ldrsw	x1, [sp, #0x6e0]
               	add	x1, x0, x1, lsl #1
               	mov	x2, #0x5                // =5
               	bl	<addr>
               	str	wzr, [sp, #0x6e8]
               	b	<addr>
               	ldrsw	x0, [sp, #0x6e8]
               	ldrsh	x1, [x26, x0, lsl #1]
               	sub	x1, x1, #0x5
               	strh	w1, [x26, x0, lsl #1]
               	ldrsw	x0, [sp, #0x6e8]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0x6e8]
               	ldrsw	x0, [sp, #0x6e8]
               	ldrsw	x1, [sp, #0x6e0]
               	cmp	w0, w1
               	b.lt	<addr>
               	ldrsw	x24, [sp, #0x6e0]
               	add	x0, sp, #0x3a0
               	add	x1, sp, #0x638
               	mov	x2, #0xa6               // =166
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x2, x24
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	add	x2, sp, #0x3f0
               	add	x3, sp, #0x688
               	mov	x0, #0x0                // =0
               	mul	x1, x0, x0
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0x7                // =7
               	msub	x1, x4, x5, x1
               	strb	w1, [x3, x0]
               	strb	w1, [x2, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x53
               	b.lt	<addr>
               	str	wzr, [sp, #0x700]
               	str	wzr, [sp, #0x708]
               	str	wzr, [sp, #0x6e8]
               	b	<addr>
               	ldrsw	x0, [sp, #0x700]
               	ldrsw	x1, [sp, #0x6e8]
               	ldrb	w1, [x21, x1]
               	cmp	w1, #0x0
               	cset	x1, eq
               	add	x0, x0, x1
               	str	w0, [sp, #0x700]
               	ldrsw	x0, [sp, #0x708]
               	ldrsw	x1, [sp, #0x6e8]
               	ldrb	w1, [x21, x1]
               	cmp	w1, #0x2
               	cset	x1, ne
               	add	x0, x0, x1
               	str	w0, [sp, #0x708]
               	ldrsw	x0, [sp, #0x6e8]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0x6e8]
               	ldrsw	x0, [sp, #0x6e8]
               	ldrsw	x1, [sp, #0x6e0]
               	cmp	w0, w1
               	b.lt	<addr>
               	ldrsw	x24, [sp, #0x6e0]
               	ldrsw	x0, [sp, #0x6e0]
               	add	x1, x27, x0
               	mov	x0, x27
               	bl	<addr>
               	scvtf	d0, x0
               	ldrsw	x0, [sp, #0x700]
               	scvtf	d1, x0
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x2, x24
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldrsw	x24, [sp, #0x6e0]
               	ldrsw	x0, [sp, #0x6e0]
               	add	x1, x27, x0
               	mov	x0, x27
               	mov	x2, #0x2                // =2
               	bl	<addr>
               	sxtw	x0, w0
               	scvtf	d0, x0
               	ldrsw	x0, [sp, #0x708]
               	scvtf	d1, x0
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x2, x24
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldrsw	x0, [sp, #0x6e0]
               	add	x1, x27, x0
               	mov	x0, x27
               	mov	x2, #0x81               // =129
               	bl	<addr>
               	str	wzr, [sp, #0x6e8]
               	b	<addr>
               	ldrsw	x0, [sp, #0x6e8]
               	ldrb	w1, [x21, x0]
               	mov	x17, #0x81              // =129
               	eor	x1, x1, x17
               	strb	w1, [x21, x0]
               	ldrsw	x0, [sp, #0x6e8]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0x6e8]
               	ldrsw	x0, [sp, #0x6e8]
               	ldrsw	x1, [sp, #0x6e0]
               	cmp	w0, w1
               	b.lt	<addr>
               	ldrsw	x24, [sp, #0x6e0]
               	add	x0, sp, #0x3f0
               	add	x1, sp, #0x688
               	mov	x2, #0x53               // =83
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x2, x24
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	add	x2, sp, #0x60
               	add	x3, sp, #0x2f8
               	mov	x0, #0x0                // =0
               	mul	x1, x0, x0
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x4, x1, x17
               	lsr	x4, x4, #32
               	mov	x5, #0x7                // =7
               	msub	x1, x4, x5, x1
               	str	w1, [x3, x0, lsl #2]
               	str	w1, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x53
               	b.lt	<addr>
               	str	wzr, [sp, #0x6e8]
               	b	<addr>
               	add	x2, sp, #0x590
               	ldrsw	x3, [sp, #0x6e8]
               	ldrsw	x0, [sp, #0x6e8]
               	ldrsw	x1, [sp, #0x6e8]
               	mul	x0, x0, x1
               	sxtw	x0, w0
               	mov	x17, #0x851f            // =34079
               	movk	x17, #0x51eb, lsl #16
               	mul	x1, x0, x17
               	asr	x1, x1, #36
               	add	x1, x1, x1, lsr #63
               	mov	x4, #0x32               // =50
               	msub	x0, x1, x4, x0
               	str	w0, [x2, x3, lsl #2]
               	ldrsw	x0, [sp, #0x6e8]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0x6e8]
               	ldrsw	x0, [sp, #0x6e8]
               	cmp	w0, #0x53
               	b.lt	<addr>
               	add	x24, sp, #0x590
               	ldrsw	x2, [sp, #0x6e0]
               	mov	x0, x28
               	mov	x1, x24
               	bl	<addr>
               	str	wzr, [sp, #0x6e8]
               	b	<addr>
               	ldrsw	x0, [sp, #0x6e8]
               	ldrsw	x1, [sp, #0x6e8]
               	add	x1, x1, #0x1
               	ldrsw	x1, [x24, w1, sxtw #2]
               	ldrsw	x2, [sp, #0x6e8]
               	ldrsw	x2, [x24, x2, lsl #2]
               	sub	x1, x1, x2
               	str	w1, [x22, x0, lsl #2]
               	ldrsw	x0, [sp, #0x6e8]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0x6e8]
               	ldrsw	x0, [sp, #0x6e8]
               	add	x0, x0, #0x1
               	ldrsw	x1, [sp, #0x6e0]
               	cmp	w0, w1
               	b.lt	<addr>
               	ldrsw	x24, [sp, #0x6e0]
               	add	x0, sp, #0x60
               	add	x1, sp, #0x2f8
               	mov	x2, #0x14c              // =332
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x2, x24
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	add	x24, sp, #0x590
               	ldrsw	x2, [sp, #0x6e0]
               	mov	x0, x28
               	mov	x1, x24
               	bl	<addr>
               	str	wzr, [sp, #0x6e8]
               	b	<addr>
               	ldrsw	x0, [sp, #0x6e8]
               	ldrsw	x1, [sp, #0x6e8]
               	ldrsw	x1, [x24, x1, lsl #2]
               	ldrsw	x2, [sp, #0x6e8]
               	add	x2, x2, #0x1
               	ldrsw	x2, [x24, w2, sxtw #2]
               	add	x1, x1, x2
               	str	w1, [x22, x0, lsl #2]
               	ldrsw	x0, [sp, #0x6e8]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0x6e8]
               	ldrsw	x0, [sp, #0x6e8]
               	add	x0, x0, #0x1
               	ldrsw	x1, [sp, #0x6e0]
               	cmp	w0, w1
               	b.lt	<addr>
               	ldrsw	x24, [sp, #0x6e0]
               	add	x0, sp, #0x60
               	add	x1, sp, #0x2f8
               	mov	x2, #0x14c              // =332
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x2, x24
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldrsw	x0, [sp, #0x6e0]
               	add	x1, x28, x0, lsl #2
               	mov	x0, x28
               	bl	<addr>
               	str	wzr, [sp, #0x6e8]
               	b	<addr>
               	ldrsw	x0, [sp, #0x6e8]
               	ldrsw	x1, [x22, x0, lsl #2]
               	add	x1, x1, #0x1
               	str	w1, [x22, x0, lsl #2]
               	ldrsw	x0, [sp, #0x6e8]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0x6e8]
               	ldrsw	x1, [sp, #0x6e8]
               	ldrsw	x0, [sp, #0x6e0]
               	add	x0, x0, #0x1
               	sxtw	x0, w0
               	add	x0, x0, x0, lsr #63
               	asr	x0, x0, #1
               	cmp	w1, w0
               	b.lt	<addr>
               	ldrsw	x24, [sp, #0x6e0]
               	add	x0, sp, #0x60
               	add	x1, sp, #0x2f8
               	mov	x2, #0x14c              // =332
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x2, x24
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	b	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x20]
               	cmp	w0, #0x0
               	cset	x0, ne
               	ldr	x28, [sp, #0x50]
               	ldp	x26, x27, [sp, #0x40]
               	ldp	x24, x25, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp]
               	add	sp, sp, #0x710
               	ldp	x29, x30, [sp], #0x10
               	ret
