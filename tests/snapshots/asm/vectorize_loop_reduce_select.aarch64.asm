
vectorize_loop_reduce_select.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1

<sum_i32>:
               	sxtw	x1, w1
               	mov	x3, #0x0                // =0
               	cmp	x1, #0x8
               	b.lt	<addr>
               	and	x3, x1, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	add	x6, x0, x4
               	ldr	q1, [x6]
               	add	v0.4s, v0.4s, v1.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	addv	s0, v0.4s
               	smov	x4, v0.s[0]
               	add	x2, x2, x4
               	cmp	w3, w1
               	b.ge	<addr>
               	ldrsw	x4, [x0, x3, lsl #2]
               	add	x2, x2, x4
               	add	x3, x3, #0x1
               	cmp	w3, w1
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<xor_u32>:
               	sxtw	x1, w1
               	mov	x3, #0x0                // =0
               	cmp	x1, #0x8
               	b.lt	<addr>
               	and	x3, x1, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	add	x6, x0, x4
               	ldr	q1, [x6]
               	eor	v0.16b, v0.16b, v1.16b
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	eor	v0.16b, v0.16b, v1.16b
               	ext	v1.16b, v0.16b, v0.16b, #0x4
               	eor	v0.16b, v0.16b, v1.16b
               	smov	x4, v0.s[0]
               	eor	x2, x2, x4
               	cmp	w3, w1
               	b.ge	<addr>
               	ldr	w4, [x0, x3, lsl #2]
               	eor	x2, x2, x4
               	add	x3, x3, #0x1
               	cmp	w3, w1
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<ordered_row_f64>:
               	mov	x4, x0
               	sxtw	x2, w2
               	mov	x0, #0x0                // =0
               	cmp	x2, #0x4
               	b.lt	<addr>
               	and	x0, x2, #0xfffffffffffffffe
               	lsl	x5, x0, #3
               	mov	x3, #0x0                // =0
               	mov	x16, #0x100000000       // =4294967296
               	dup	v1.2d, x16
               	movi	v5.4s, #0x2
               	dup	v2.4s, w1
               	movi	v3.4s, #0x1
               	movi	d0, #0000000000000000
               	add	x6, x4, x3
               	ldr	q6, [x6]
               	add	v4.4s, v2.4s, v1.4s
               	add	v7.4s, v4.4s, v3.4s
               	mul	v4.4s, v4.4s, v7.4s
               	ushr	v7.4s, v4.4s, #0x1f
               	add	v4.4s, v4.4s, v7.4s
               	sshr	v4.4s, v4.4s, #0x1
               	add	v4.4s, v4.4s, v2.4s
               	add	v4.4s, v4.4s, v3.4s
               	sshll	v4.2d, v4.2s, #0x0
               	scvtf	v4.2d, v4.2d
               	fdiv	v4.2d, v6.2d, v4.2d
               	mov	d6, v4.d[1]
               	fadd	d0, d0, d4
               	fadd	d0, d0, d6
               	add	v1.4s, v1.4s, v5.4s
               	add	x3, x3, #0x10
               	cmp	x3, x5
               	b.ne	<addr>
               	cmp	w0, w2
               	b.ge	<addr>
               	ldr	d1, [x4, x0, lsl #3]
               	add	x3, x1, x0
               	add	x5, x3, #0x1
               	mul	x3, x3, x5
               	sxtw	x3, w3
               	add	x3, x3, x3, lsr #63
               	add	x3, x1, x3, asr #1
               	add	x3, x3, #0x1
               	sxtw	x3, w3
               	scvtf	d2, x3
               	fdiv	d1, d1, d2
               	fadd	d0, d0, d1
               	add	x0, x0, #0x1
               	cmp	w0, w2
               	b.lt	<addr>
               	ret
               	movi	d0, #0000000000000000
               	b	<addr>

<blend_gt_s32>:
               	sxtw	x5, w5
               	mov	x6, #0x0                // =0
               	cmp	x5, #0x8
               	b.lt	<addr>
               	and	x6, x5, #0xfffffffffffffffc
               	lsl	x8, x6, #2
               	mov	x7, #0x0                // =0
               	add	x9, x3, x7
               	ldr	q1, [x9]
               	add	x9, x4, x7
               	ldr	q2, [x9]
               	add	x9, x2, x7
               	ldr	q0, [x9]
               	add	x9, x1, x7
               	ldr	q3, [x9]
               	cmgt	v0.4s, v3.4s, v0.4s
               	bsl	v0.16b, v1.16b, v2.16b
               	add	x9, x0, x7
               	str	q0, [x9]
               	add	x7, x7, #0x10
               	cmp	x7, x8
               	b.ne	<addr>
               	cmp	w6, w5
               	b.ge	<addr>
               	ldrsw	x7, [x3, x6, lsl #2]
               	ldrsw	x8, [x4, x6, lsl #2]
               	ldrsw	x9, [x2, x6, lsl #2]
               	ldrsw	x10, [x1, x6, lsl #2]
               	cmp	w10, w9
               	csel	x7, x7, x8, gt
               	str	w7, [x0, x6, lsl #2]
               	add	x6, x6, #0x1
               	cmp	w6, w5
               	b.lt	<addr>
               	ret

<blend_hi_u32>:
               	sxtw	x5, w5
               	mov	x6, #0x0                // =0
               	cmp	x5, #0x8
               	b.lt	<addr>
               	and	x6, x5, #0xfffffffffffffffc
               	lsl	x8, x6, #2
               	mov	x7, #0x0                // =0
               	add	x9, x3, x7
               	ldr	q1, [x9]
               	add	x9, x4, x7
               	ldr	q2, [x9]
               	add	x9, x2, x7
               	ldr	q0, [x9]
               	add	x9, x1, x7
               	ldr	q3, [x9]
               	cmhi	v0.4s, v3.4s, v0.4s
               	bsl	v0.16b, v1.16b, v2.16b
               	add	x9, x0, x7
               	str	q0, [x9]
               	add	x7, x7, #0x10
               	cmp	x7, x8
               	b.ne	<addr>
               	cmp	w6, w5
               	b.ge	<addr>
               	ldr	w7, [x3, x6, lsl #2]
               	ldr	w8, [x4, x6, lsl #2]
               	ldr	w9, [x2, x6, lsl #2]
               	ldr	w10, [x1, x6, lsl #2]
               	cmp	w10, w9
               	csel	x7, x7, x8, hi
               	str	w7, [x0, x6, lsl #2]
               	add	x6, x6, #0x1
               	cmp	w6, w5
               	b.lt	<addr>
               	ret

<iv_affine_i32>:
               	sxtw	x4, w1
               	sxtw	x2, w2
               	cmp	x4, x2
               	cset	x3, lt
               	sub	x1, x2, x4
               	cmp	x1, #0x8
               	cset	x5, hs
               	and	x3, x3, x5
               	cbz	x3, <addr>
               	and	x1, x1, #0xfffffffffffffffc
               	lsl	x5, x1, #2
               	add	x1, x4, x1
               	mov	x3, #0x0                // =0
               	mov	x16, #0x100000000       // =4294967296
               	dup	v0.2d, x16
               	mov	x6, #0x2                // =2
               	movk	x6, #0x3, lsl #32
               	mov	v0.d[1], x6
               	dup	v1.4s, w4
               	add	v0.4s, v1.4s, v0.4s
               	movi	v1.4s, #0x4
               	movi	v2.4s, #0x5
               	movi	v3.4s, #0xb
               	mul	v4.4s, v0.4s, v2.4s
               	add	v4.4s, v4.4s, v3.4s
               	add	x6, x0, x3
               	str	q4, [x6]
               	add	v0.4s, v0.4s, v1.4s
               	add	x3, x3, #0x10
               	cmp	x3, x5
               	b.ne	<addr>
               	cmp	w1, w2
               	b.ge	<addr>
               	sub	x3, x1, x4
               	add	x5, x1, x1, lsl #2
               	add	x5, x5, #0xb
               	str	w5, [x0, w3, sxtw #2]
               	add	x1, x1, #0x1
               	cmp	w1, w2
               	b.lt	<addr>
               	ret
               	mov	x1, x4
               	b	<addr>

<count_zero_u8>:
               	mov	x3, x0
               	sxtw	x1, w1
               	mov	x0, #0x0                // =0
               	cmp	x1, #0x20
               	b.lt	<addr>
               	and	x0, x1, #0xfffffffffffffff0
               	mov	x2, #0x0                // =0
               	movi	v1.2d, #0000000000000000
               	movi	v2.16b, #0x1
               	movi	v0.2d, #0000000000000000
               	add	x4, x3, x2
               	ldr	q3, [x4]
               	cmeq	v3.16b, v3.16b, v1.16b
               	and	v3.16b, v3.16b, v2.16b
               	uaddlp	v3.8h, v3.16b
               	uaddlp	v3.4s, v3.8h
               	uadalp	v0.2d, v3.4s
               	add	x2, x2, #0x10
               	cmp	x2, x0
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x2, v0.d[0]
               	cmp	w0, w1
               	b.ge	<addr>
               	ldrb	w5, [x3, x0]
               	cmp	w5, #0x0
               	cinc	x2, x2, eq
               	add	x0, x0, #0x1
               	cmp	w0, w1
               	b.lt	<addr>
               	mov	x0, x2
               	ret
               	mov	x2, x0
               	b	<addr>

<sum_u8_to_i64>:
               	sxtw	x1, w1
               	mov	x3, #0x0                // =0
               	cmp	x1, #0x20
               	b.lt	<addr>
               	and	x3, x1, #0xfffffffffffffff0
               	mov	x4, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	add	x5, x0, x4
               	ldr	q1, [x5]
               	uaddlp	v1.8h, v1.16b
               	uaddlp	v1.4s, v1.8h
               	uadalp	v0.2d, v1.4s
               	add	x4, x4, #0x10
               	cmp	x4, x3
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x4, v0.d[0]
               	add	x2, x2, x4
               	cmp	w3, w1
               	b.ge	<addr>
               	ldrb	w4, [x0, x3]
               	add	x2, x2, x4
               	add	x3, x3, #0x1
               	cmp	w3, w1
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<horner_deg4_f64>:
               	mov	x3, #0x100              // =256
               	mov	x2, #0x0                // =0
               	ldr	d0, [x1, #0x18]
               	dup	v3.2d, v0.d[0]
               	ldr	d4, [x1, #0x20]
               	ldr	d0, [x1, #0x10]
               	dup	v5.2d, v0.d[0]
               	ldr	d0, [x1, #0x8]
               	dup	v6.2d, v0.d[0]
               	ldr	d0, [x1]
               	dup	v7.2d, v0.d[0]
               	movi	d0, #0000000000000000
               	add	x1, x0, x2
               	ldr	q1, [x1]
               	mov	v2.16b, v3.16b
               	fmla	v2.2d, v1.2d, v4.d[0]
               	mov	v19.16b, v5.16b
               	fmla	v19.2d, v2.2d, v1.2d
               	mov	v20.16b, v6.16b
               	fmla	v20.2d, v19.2d, v1.2d
               	mov	v2.16b, v7.16b
               	fmla	v2.2d, v20.2d, v1.2d
               	mov	d1, v2.d[1]
               	fadd	d0, d0, d2
               	fadd	d0, d0, d1
               	add	x2, x2, #0x10
               	cmp	x2, x3
               	b.ne	<addr>
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xb20
               	str	d8, [sp]
               	stp	x20, x21, [sp, #0x10]
               	stp	x22, x23, [sp, #0x20]
               	mov	x0, #0x0                // =0
               	mov	x1, #0x13               // =19
               	mov	x2, #0x79b9             // =31161
               	movk	x2, #0x9e37, lsl #16
               	sub	x3, x29, #0x378
               	mul	x4, x0, x1
               	sub	x4, x4, #0x190
               	str	w4, [x3, x0, lsl #2]
               	sub	x4, x29, #0x268
               	add	x5, x0, #0x1
               	mul	x6, x5, x2
               	str	w6, [x4, x0, lsl #2]
               	mul	x6, x5, x1
               	sub	x6, x6, #0x190
               	str	w6, [x3, x5, lsl #2]
               	add	x6, x0, #0x2
               	mul	x7, x6, x2
               	str	w7, [x4, x5, lsl #2]
               	mul	x5, x6, x1
               	sub	x5, x5, #0x190
               	str	w5, [x3, x6, lsl #2]
               	add	x5, x0, #0x3
               	mul	x7, x5, x2
               	str	w7, [x4, x6, lsl #2]
               	mul	x6, x5, x1
               	sub	x6, x6, #0x190
               	str	w6, [x3, x5, lsl #2]
               	add	x0, x0, #0x4
               	mul	x3, x0, x2
               	str	w3, [x4, x5, lsl #2]
               	cmp	w0, #0x44
               	b.lt	<addr>
               	sub	x0, x29, #0x50
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	mov	x23, #0x0               // =0
               	sub	x0, x29, #0x50
               	ldrsw	x22, [x0, x23, lsl #2]
               	mov	x21, #0x11              // =17
               	mov	x20, #0xbabe            // =47806
               	movk	x20, #0xcafe, lsl #16
               	stur	wzr, [x29, #-0x30]
               	b	<addr>
               	sub	x0, x29, #0x378
               	ldursw	x1, [x29, #-0x30]
               	ldrsw	x0, [x0, x1, lsl #2]
               	add	x21, x21, x0
               	sub	x0, x29, #0x268
               	ldursw	x1, [x29, #-0x30]
               	ldr	w0, [x0, x1, lsl #2]
               	eor	x20, x20, x0
               	ldursw	x0, [x29, #-0x30]
               	add	x0, x0, #0x1
               	stur	w0, [x29, #-0x30]
               	ldursw	x0, [x29, #-0x30]
               	cmp	w0, w22
               	b.lt	<addr>
               	mov	x1, x22
               	sub	x0, x29, #0x378
               	mov	x2, #0x11               // =17
               	bl	<addr>
               	cmp	w0, w21
               	b.ne	<addr>
               	mov	x1, x22
               	sub	x0, x29, #0x268
               	mov	x2, #0xbabe             // =47806
               	movk	x2, #0xcafe, lsl #16
               	bl	<addr>
               	cmp	w0, w20
               	b.ne	<addr>
               	add	x23, x23, #0x1
               	cmp	w23, #0x8
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	sub	x1, x29, #0x158
               	fmov	d0, #1.00000000
               	mov	x17, #0x3334            // =13108
               	movk	x17, #0x3333, lsl #16
               	mul	x2, x0, x17
               	lsr	x2, x2, #32
               	add	x2, x2, x2, lsl #2
               	sub	x2, x0, x2
               	scvtf	d1, x2
               	fmov	d2, #0.25000000
               	fmadd	d0, d1, d2, d0
               	str	d0, [x1, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x25
               	b.lt	<addr>
               	mov	x20, #0x0               // =0
               	stur	wzr, [x29, #-0x28]
               	movi	d8, #0000000000000000
               	b	<addr>
               	ldursw	x0, [x29, #-0x28]
               	sub	x1, x29, #0x158
               	ldr	d0, [x1, x0, lsl #3]
               	add	x0, x20, x0
               	add	x1, x0, #0x1
               	mul	x0, x0, x1
               	sxtw	x0, w0
               	add	x0, x0, x0, lsr #63
               	add	x0, x20, x0, asr #1
               	add	x0, x0, #0x1
               	scvtf	d1, x0
               	fdiv	d0, d0, d1
               	fadd	d8, d8, d0
               	ldursw	x0, [x29, #-0x28]
               	add	x0, x0, #0x1
               	stur	w0, [x29, #-0x28]
               	ldursw	x0, [x29, #-0x28]
               	cmp	w0, #0x25
               	b.lt	<addr>
               	mov	x1, x20
               	sub	x0, x29, #0x158
               	mov	x2, #0x25               // =37
               	bl	<addr>
               	fcmp	d0, d8
               	b.ne	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x4
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	sub	x1, x29, #0x8a0
               	add	x2, x0, #0x3e8
               	str	w2, [x1, x0, lsl #2]
               	sub	x1, x29, #0x808
               	mov	x2, #-0x3e8             // =-1000
               	sub	x2, x2, x0
               	str	w2, [x1, x0, lsl #2]
               	sub	x1, x29, #0x6d8
               	mov	x17, #0x80000000        // =2147483648
               	add	x2, x0, x17
               	tst	x0, #0x1
               	csel	x2, x2, x0, ne
               	str	w2, [x1, x0, lsl #2]
               	sub	x1, x29, #0x640
               	mov	x2, #0x32               // =50
               	str	w2, [x1, x0, lsl #2]
               	sub	x1, x29, #0x5a8
               	mov	x17, #0x11110000        // =286326784
               	add	x2, x0, x17
               	str	w2, [x1, x0, lsl #2]
               	sub	x1, x29, #0x510
               	mov	x17, #0x22220000        // =572653568
               	add	x2, x0, x17
               	str	w2, [x1, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x25
               	b.lt	<addr>
               	sub	x21, x29, #0x938
               	sub	x20, x29, #0x378
               	add	x2, x20, #0xc
               	sub	x22, x29, #0x8a0
               	sub	x23, x29, #0x808
               	mov	x0, x21
               	mov	x4, x23
               	mov	x3, x22
               	mov	x1, x20
               	mov	x5, #0x25               // =37
               	bl	<addr>
               	sub	x0, x29, #0x770
               	sub	x1, x29, #0x6d8
               	sub	x2, x29, #0x640
               	sub	x3, x29, #0x5a8
               	sub	x4, x29, #0x510
               	mov	x5, #0x25               // =37
               	bl	<addr>
               	stur	wzr, [x29, #-0x20]
               	b	<addr>
               	ldursw	x0, [x29, #-0x20]
               	ldrsw	x1, [x21, x0, lsl #2]
               	ldursw	x0, [x29, #-0x20]
               	ldrsw	x0, [x20, x0, lsl #2]
               	ldursw	x2, [x29, #-0x20]
               	add	x2, x2, #0x3
               	ldrsw	x2, [x20, w2, sxtw #2]
               	cmp	w0, w2
               	b.le	<addr>
               	ldursw	x0, [x29, #-0x20]
               	ldrsw	x0, [x22, x0, lsl #2]
               	cmp	w1, w0
               	b.ne	<addr>
               	sub	x0, x29, #0x770
               	ldursw	x1, [x29, #-0x20]
               	ldr	w1, [x0, x1, lsl #2]
               	sub	x0, x29, #0x6d8
               	ldursw	x2, [x29, #-0x20]
               	ldr	w0, [x0, x2, lsl #2]
               	sub	x2, x29, #0x640
               	ldursw	x3, [x29, #-0x20]
               	ldr	w2, [x2, x3, lsl #2]
               	cmp	w0, w2
               	b.ls	<addr>
               	sub	x0, x29, #0x5a8
               	ldursw	x2, [x29, #-0x20]
               	ldr	w0, [x0, x2, lsl #2]
               	cmp	w1, w0
               	b.eq	<addr>
               	b	<addr>
               	sub	x0, x29, #0x510
               	ldursw	x2, [x29, #-0x20]
               	ldr	w0, [x0, x2, lsl #2]
               	b	<addr>
               	ldursw	x0, [x29, #-0x20]
               	ldrsw	x0, [x23, x0, lsl #2]
               	b	<addr>
               	ldursw	x0, [x29, #-0x20]
               	add	x0, x0, #0x1
               	stur	w0, [x29, #-0x20]
               	ldursw	x0, [x29, #-0x20]
               	cmp	w0, #0x25
               	b.lt	<addr>
               	sub	x20, x29, #0xa58
               	mov	x0, x20
               	mov	x1, #0x0                // =0
               	mov	x2, #0x23               // =35
               	bl	<addr>
               	sub	x21, x29, #0x9c8
               	mov	x0, x21
               	mov	x1, #-0x9               // =-9
               	mov	x2, #0x1a               // =26
               	bl	<addr>
               	stur	wzr, [x29, #-0x18]
               	b	<addr>
               	ldursw	x0, [x29, #-0x18]
               	ldrsw	x0, [x20, x0, lsl #2]
               	ldursw	x1, [x29, #-0x18]
               	add	x1, x1, x1, lsl #2
               	add	x1, x1, #0xb
               	cmp	w0, w1
               	b.ne	<addr>
               	ldursw	x0, [x29, #-0x18]
               	ldrsw	x0, [x21, x0, lsl #2]
               	ldursw	x1, [x29, #-0x18]
               	sub	x1, x1, #0x9
               	add	x1, x1, x1, lsl #2
               	add	x1, x1, #0xb
               	cmp	w0, w1
               	b.ne	<addr>
               	ldursw	x0, [x29, #-0x18]
               	add	x0, x0, #0x1
               	stur	w0, [x29, #-0x18]
               	ldursw	x0, [x29, #-0x18]
               	cmp	w0, #0x23
               	b.lt	<addr>
               	mov	x1, #0x0                // =0
               	mov	x0, x1
               	b	<addr>
               	strb	w2, [x3, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x64
               	b.ge	<addr>
               	sub	x3, x29, #0xac0
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x0, x17
               	lsr	x2, x2, #32
               	add	x2, x2, x2, lsl #1
               	sub	x2, x0, x2
               	cbz	w2, <addr>
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x2, x0, x17
               	lsr	x2, x2, #32
               	mov	x17, #0x7               // =7
               	mul	x2, x2, x17
               	sub	x2, x0, x2
               	cbnz	w2, <addr>
               	mov	x2, x1
               	b	<addr>
               	mov	x17, #0x37              // =55
               	and	x2, x0, x17
               	add	x2, x2, #0xc8
               	b	<addr>
               	sub	x0, x29, #0x390
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	mov	x23, #0x0               // =0
               	sub	x0, x29, #0x390
               	ldrsw	x22, [x0, x23, lsl #2]
               	mov	x20, #0x0               // =0
               	mov	x21, #0x3e8             // =1000
               	stur	w20, [x29, #-0x10]
               	b	<addr>
               	sub	x0, x29, #0xac0
               	ldursw	x1, [x29, #-0x10]
               	ldrb	w1, [x0, x1]
               	cmp	w1, #0x0
               	cinc	x20, x20, eq
               	ldursw	x1, [x29, #-0x10]
               	ldrb	w0, [x0, x1]
               	add	x21, x21, x0
               	ldursw	x0, [x29, #-0x10]
               	add	x0, x0, #0x1
               	stur	w0, [x29, #-0x10]
               	ldursw	x0, [x29, #-0x10]
               	cmp	w0, w22
               	b.lt	<addr>
               	mov	x1, x22
               	sub	x0, x29, #0xac0
               	bl	<addr>
               	cmp	w0, w20
               	b.ne	<addr>
               	mov	x1, x22
               	sub	x0, x29, #0xac0
               	mov	x2, #0x3e8              // =1000
               	bl	<addr>
               	cmp	x0, x21
               	b.ne	<addr>
               	add	x23, x23, #0x1
               	cmp	w23, #0x6
               	b.lt	<addr>
               	sub	x0, x29, #0xae8
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	x16, [x1, #0x20]
               	str	x16, [x0, #0x20]
               	mov	x0, #0x0                // =0
               	sub	x1, x29, #0x478
               	fmov	d0, #-1.00000000
               	scvtf	d2, x0
               	mov	x16, #0x3fb0000000000000 // =4589168020290535424
               	fmov	d1, x16
               	fmadd	d2, d2, d1, d0
               	str	d2, [x1, x0, lsl #3]
               	add	x2, x0, #0x1
               	scvtf	d2, x2
               	fmadd	d2, d2, d1, d0
               	str	d2, [x1, x2, lsl #3]
               	add	x2, x0, #0x2
               	scvtf	d2, x2
               	fmadd	d2, d2, d1, d0
               	str	d2, [x1, x2, lsl #3]
               	add	x2, x0, #0x3
               	scvtf	d2, x2
               	fmadd	d0, d2, d1, d0
               	str	d0, [x1, x2, lsl #3]
               	add	x0, x0, #0x4
               	cmp	w0, #0x20
               	b.lt	<addr>
               	stur	wzr, [x29, #-0x8]
               	movi	d8, #0000000000000000
               	b	<addr>
               	sub	x0, x29, #0x478
               	ldursw	x1, [x29, #-0x8]
               	ldr	d0, [x0, x1, lsl #3]
               	ldr	d1, [sp, #0x58]
               	ldr	d2, [sp, #0x50]
               	fmadd	d1, d1, d0, d2
               	ldr	d2, [sp, #0x48]
               	fmadd	d1, d1, d0, d2
               	ldr	d2, [sp, #0x40]
               	fmadd	d1, d1, d0, d2
               	ldr	d2, [sp, #0x38]
               	fmadd	d0, d1, d0, d2
               	fadd	d8, d8, d0
               	ldursw	x0, [x29, #-0x8]
               	add	x0, x0, #0x1
               	stur	w0, [x29, #-0x8]
               	ldursw	x0, [x29, #-0x8]
               	cmp	w0, #0x20
               	b.lt	<addr>
               	sub	x0, x29, #0x478
               	sub	x1, x29, #0xae8
               	bl	<addr>
               	fcmp	d0, d8
               	b.eq	<addr>
               	mov	x0, #0x3c               // =60
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp]
               	add	sp, sp, #0xb20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp]
               	add	sp, sp, #0xb20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x33               // =51
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp]
               	add	sp, sp, #0xb20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x32               // =50
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp]
               	add	sp, sp, #0xb20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x29               // =41
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp]
               	add	sp, sp, #0xb20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x28               // =40
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp]
               	add	sp, sp, #0xb20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1f               // =31
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp]
               	add	sp, sp, #0xb20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1e               // =30
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp]
               	add	sp, sp, #0xb20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x14               // =20
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp]
               	add	sp, sp, #0xb20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xb                // =11
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp]
               	add	sp, sp, #0xb20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xa                // =10
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp]
               	add	sp, sp, #0xb20
               	ldp	x29, x30, [sp], #0x10
               	ret
