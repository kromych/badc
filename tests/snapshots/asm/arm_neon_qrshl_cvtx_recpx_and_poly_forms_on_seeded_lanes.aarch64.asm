
arm_neon_qrshl_cvtx_recpx_and_poly_forms_on_seeded_lanes.aarch64:	file format elf64-littleaarch64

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

<r64>:
               	adrp	x1, <page>
               	ldr	x0, [x1, #0x10]
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	str	x0, [x1, #0x10]
               	and	x2, x0, #0x7
               	cbnz	w2, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	lsr	x0, x0, #8
               	mov	x2, #0xc31              // =3121
               	movk	x2, #0x30c3, lsl #16
               	movk	x2, #0xc30c, lsl #32
               	movk	x2, #0xc30, lsl #48
               	umulh	x2, x0, x2
               	mov	x3, #0x15               // =21
               	msub	x0, x2, x3, x0
               	ldr	x0, [x1, x0, lsl #3]
               	ret
               	cmp	w2, #0x1
               	b.ne	<addr>
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	str	x0, [x1, #0x10]
               	and	x0, x0, #0x800fffffffffffff
               	ret
               	cmp	w2, #0x2
               	b.ne	<addr>
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	str	x0, [x1, #0x10]
               	mov	x1, #0x3fe0000000000000 // =4602678819172646912
               	add	x0, x1, x0, lsr #11
               	ret
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	str	x0, [x1, #0x10]
               	ret

<i32>:
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x0, #0x10]
               	and	x2, x1, #0x3
               	cbnz	w2, <addr>
               	lsr	x1, x1, #8
               	mov	x2, #0x3334             // =13108
               	movk	x2, #0x3333, lsl #16
               	movk	x2, #0x3333, lsl #32
               	movk	x2, #0x333, lsl #48
               	umulh	x2, x1, x2
               	mov	x3, #0x50               // =80
               	msub	x1, x2, x3, x1
               	sub	x1, x1, #0x28
               	fmov	s0, w1
               	ldr	x1, [x0, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x0, #0x10]
               	and	x2, x1, #0x3
               	cbnz	w2, <addr>
               	lsr	x1, x1, #8
               	mov	x2, #0x3334             // =13108
               	movk	x2, #0x3333, lsl #16
               	movk	x2, #0x3333, lsl #32
               	movk	x2, #0x333, lsl #48
               	umulh	x2, x1, x2
               	mov	x3, #0x50               // =80
               	msub	x1, x2, x3, x1
               	sub	x1, x1, #0x28
               	mov	v0.s[1], w1
               	ldr	x1, [x0, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x0, #0x10]
               	and	x2, x1, #0x3
               	cbnz	w2, <addr>
               	lsr	x1, x1, #8
               	mov	x2, #0x3334             // =13108
               	movk	x2, #0x3333, lsl #16
               	movk	x2, #0x3333, lsl #32
               	movk	x2, #0x333, lsl #48
               	umulh	x2, x1, x2
               	mov	x3, #0x50               // =80
               	msub	x1, x2, x3, x1
               	sub	x1, x1, #0x28
               	mov	v0.s[2], w1
               	ldr	x1, [x0, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x0, #0x10]
               	and	x0, x1, #0x3
               	cbnz	w0, <addr>
               	lsr	x0, x1, #8
               	mov	x1, #0x3334             // =13108
               	movk	x1, #0x3333, lsl #16
               	movk	x1, #0x3333, lsl #32
               	movk	x1, #0x333, lsl #48
               	umulh	x1, x0, x1
               	mov	x2, #0x50               // =80
               	msub	x0, x1, x2, x0
               	sub	x0, x0, #0x28
               	mov	v0.s[3], w0
               	ret
               	lsr	x0, x1, #16
               	b	<addr>
               	lsr	x1, x1, #16
               	b	<addr>
               	lsr	x1, x1, #16
               	b	<addr>
               	lsr	x1, x1, #16
               	b	<addr>

<i64>:
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x0, #0x10]
               	and	x2, x1, #0x3
               	cbnz	w2, <addr>
               	lsr	x1, x1, #8
               	mov	x2, #0x999a             // =39322
               	movk	x2, #0x9999, lsl #16
               	movk	x2, #0x9999, lsl #32
               	movk	x2, #0x199, lsl #48
               	umulh	x2, x1, x2
               	mov	x3, #0xa0               // =160
               	msub	x1, x2, x3, x1
               	sub	x1, x1, #0x50
               	fmov	d0, x1
               	ldr	x1, [x0, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x0, #0x10]
               	and	x2, x1, #0x3
               	cbnz	w2, <addr>
               	lsr	x0, x1, #8
               	mov	x1, #0x999a             // =39322
               	movk	x1, #0x9999, lsl #16
               	movk	x1, #0x9999, lsl #32
               	movk	x1, #0x199, lsl #48
               	umulh	x1, x0, x1
               	mov	x2, #0xa0               // =160
               	msub	x0, x1, x2, x0
               	sub	x1, x0, #0x50
               	mov	v0.d[1], x1
               	ret
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x0, #0x10]
               	b	<addr>
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x0, #0x10]
               	b	<addr>

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x240
               	str	d8, [sp]
               	stp	x20, x21, [sp, #0x10]
               	str	x22, [sp, #0x20]
               	mov	x21, #0x0               // =0
               	b	<addr>
               	str	q1, [sp, #0x110]
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	ldr	q1, [sp, #0x110]
               	fcvtxn	v0.2s, v1.2d
               	fmov	x20, d0
               	ldr	q16, [sp, #0x140]
               	fmov	d0, d16
               	fcvtxn	v2.2s, v1.2d
               	mov	v0.d[1], v2.d[0]
               	str	q0, [sp, #0x70]
               	fmov	d0, d8
               	fcvtxn	v0.2s, v0.2d
               	str	s0, [sp, #0x1b8]
               	ldr	q16, [sp, #0x120]
               	mov	s0, v16.s[1]
               	fmov	s0, s0
               	frecpx	s0, s0
               	str	s0, [sp, #0x1c0]
               	frecpx	d0, d1
               	str	d0, [sp, #0x1c8]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x0
               	cset	x0, eq
               	cmp	w0, #0x0
               	cset	x22, eq
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x0
               	cset	x0, eq
               	cmp	w0, #0x0
               	cset	x0, eq
               	orr	x22, x22, x0, lsl #1
               	mov	x0, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x0
               	cset	x0, eq
               	cmp	w0, #0x0
               	cset	x0, eq
               	orr	x22, x22, x0, lsl #2
               	mov	x0, #0x8                // =8
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x0
               	cset	x0, eq
               	cmp	w0, #0x0
               	cset	x0, eq
               	orr	x22, x22, x0, lsl #3
               	mov	x0, #0x10               // =16
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x0
               	cset	x0, eq
               	cmp	w0, #0x0
               	cset	x0, eq
               	orr	x0, x22, x0, lsl #4
               	str	w0, [sp, #0x1d0]
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x18]
               	and	x2, x20, #0xff
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ubfx	x2, x20, #8, #8
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ubfx	x2, x20, #16, #8
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ubfx	x2, x20, #24, #8
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ubfx	x2, x20, #32, #8
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ubfx	x2, x20, #40, #8
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ubfx	x2, x20, #48, #8
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	eor	x1, x1, x20, lsr #56
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x70]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x71]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x72]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x73]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x74]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x75]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x76]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x77]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x78]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x79]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x7a]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x7b]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x7c]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x7d]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x7e]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x7f]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x1b8]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x1b9]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x1ba]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x1bb]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x1c0]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x1c1]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x1c2]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x1c3]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x1c8]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x1c9]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x1ca]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x1cb]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x1cc]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x1cd]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x1ce]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x1cf]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x1d0]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x1d1]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x1d2]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x1d3]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	str	x1, [x0, #0x18]
               	ldr	q2, [sp, #0x1a0]
               	cls	v0.16b, v2.16b
               	str	q0, [sp, #0x80]
               	ldr	q1, [sp, #0x180]
               	fmov	d0, d1
               	cls	v0.4h, v0.4h
               	fmov	x0, d0
               	ldr	q16, [sp, #0x160]
               	cls	v0.4s, v16.4s
               	str	q0, [sp, #0x90]
               	ldr	q17, [sp, #0x190]
               	eor	v0.16b, v2.16b, v17.16b
               	str	q0, [sp, #0xa0]
               	ldr	q0, [sp, #0x150]
               	fmov	d3, d0
               	ldr	q2, [sp, #0x130]
               	mov	d4, v2.d[1]
               	eor	v3.8b, v3.8b, v4.8b
               	fmov	x1, d3
               	fmov	d4, d1
               	ldr	q3, [sp, #0x170]
               	mov	d5, v3.d[1]
               	eor	v4.8b, v4.8b, v5.8b
               	fmov	x2, d4
               	cmtst	v1.8h, v1.8h, v3.8h
               	str	q1, [sp, #0xb0]
               	cmtst	v1.2d, v0.2d, v2.2d
               	str	q1, [sp, #0xc0]
               	mov	x3, v0.d[0]
               	mov	x4, v2.d[1]
               	mov	x5, v0.d[1]
               	adrp	x6, <page>
               	ldr	x7, [x6, #0x18]
               	ldrb	w8, [sp, #0x80]
               	eor	x7, x7, x8
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x7, x7, x17
               	ldrb	w8, [sp, #0x81]
               	eor	x7, x7, x8
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x7, x7, x17
               	ldrb	w8, [sp, #0x82]
               	eor	x7, x7, x8
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x7, x7, x17
               	ldrb	w8, [sp, #0x83]
               	eor	x7, x7, x8
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x7, x7, x17
               	ldrb	w8, [sp, #0x84]
               	eor	x7, x7, x8
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x7, x7, x17
               	ldrb	w8, [sp, #0x85]
               	eor	x7, x7, x8
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x7, x7, x17
               	ldrb	w8, [sp, #0x86]
               	eor	x7, x7, x8
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x7, x7, x17
               	ldrb	w8, [sp, #0x87]
               	eor	x7, x7, x8
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x7, x7, x17
               	ldrb	w8, [sp, #0x88]
               	eor	x7, x7, x8
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x7, x7, x17
               	ldrb	w8, [sp, #0x89]
               	eor	x7, x7, x8
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x7, x7, x17
               	ldrb	w8, [sp, #0x8a]
               	eor	x7, x7, x8
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x7, x7, x17
               	ldrb	w8, [sp, #0x8b]
               	eor	x7, x7, x8
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x7, x7, x17
               	ldrb	w8, [sp, #0x8c]
               	eor	x7, x7, x8
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x7, x7, x17
               	ldrb	w8, [sp, #0x8d]
               	eor	x7, x7, x8
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x7, x7, x17
               	ldrb	w8, [sp, #0x8e]
               	eor	x7, x7, x8
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x7, x7, x17
               	ldrb	w8, [sp, #0x8f]
               	eor	x7, x7, x8
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x7, x7, x17
               	and	x8, x0, #0xff
               	eor	x7, x7, x8
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x7, x7, x17
               	ubfx	x8, x0, #8, #8
               	eor	x7, x7, x8
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x7, x7, x17
               	ubfx	x8, x0, #16, #8
               	eor	x7, x7, x8
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x7, x7, x17
               	ubfx	x8, x0, #24, #8
               	eor	x7, x7, x8
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x7, x7, x17
               	ubfx	x8, x0, #32, #8
               	eor	x7, x7, x8
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x7, x7, x17
               	ubfx	x8, x0, #40, #8
               	eor	x7, x7, x8
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x7, x7, x17
               	ubfx	x8, x0, #48, #8
               	eor	x7, x7, x8
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x7, x7, x17
               	eor	x0, x7, x0, lsr #56
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0x90]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0x91]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0x92]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0x93]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0x94]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0x95]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0x96]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0x97]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0x98]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0x99]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0x9a]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0x9b]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0x9c]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0x9d]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0x9e]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0x9f]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0xa0]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0xa1]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0xa2]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0xa3]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0xa4]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0xa5]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0xa6]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0xa7]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0xa8]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0xa9]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0xaa]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0xab]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0xac]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0xad]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0xae]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w7, [sp, #0xaf]
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	and	x7, x1, #0xff
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x7, x1, #8, #8
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x7, x1, #16, #8
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x7, x1, #24, #8
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x7, x1, #32, #8
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x7, x1, #40, #8
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x7, x1, #48, #8
               	eor	x0, x0, x7
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	eor	x0, x0, x1, lsr #56
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	and	x1, x2, #0xff
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x2, #8, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x2, #16, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x2, #24, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x2, #32, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x2, #40, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x2, #48, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	eor	x0, x0, x2, lsr #56
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xb0]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xb1]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xb2]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xb3]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xb4]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xb5]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xb6]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xb7]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xb8]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xb9]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xba]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xbb]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xbc]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xbd]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xbe]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xbf]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xc0]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xc1]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xc2]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xc3]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xc4]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xc5]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xc6]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xc7]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xc8]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xc9]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xca]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xcb]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xcc]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xcd]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xce]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xcf]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	and	x1, x3, #0xff
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x3, #8, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x3, #16, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x3, #24, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x3, #32, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x3, #40, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x3, #48, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	eor	x0, x0, x3, lsr #56
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	and	x1, x4, #0xff
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x4, #8, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x4, #16, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x4, #24, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x4, #32, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x4, #40, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x4, #48, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	eor	x0, x0, x4, lsr #56
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	and	x1, x5, #0xff
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x5, #8, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x5, #16, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x5, #24, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x5, #32, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x5, #40, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x5, #48, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	eor	x0, x0, x5, lsr #56
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x6, #0x18]
               	add	x21, x21, #0x1
               	cmp	w21, #0x3e8
               	b.ge	<addr>
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strb	w1, [x2, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.ge	<addr>
               	adrp	x2, <page>
               	ldr	x1, [x2, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x2, #0x10]
               	add	x2, sp, #0xd0
               	and	x3, x1, #0x3
               	cbnz	w3, <addr>
               	lsr	x1, x1, #8
               	mov	x3, #0xcccd             // =52429
               	movk	x3, #0xcccc, lsl #16
               	movk	x3, #0xcccc, lsl #32
               	movk	x3, #0xccc, lsl #48
               	umulh	x3, x1, x3
               	mov	x4, #0x14               // =20
               	msub	x1, x3, x4, x1
               	sub	x1, x1, #0xa
               	b	<addr>
               	lsr	x1, x1, #8
               	sxtb	x1, w1
               	b	<addr>
               	ldr	q16, [sp, #0xd0]
               	str	q16, [sp, #0x1a0]
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strb	w1, [x2, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.ge	<addr>
               	adrp	x2, <page>
               	ldr	x1, [x2, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x2, #0x10]
               	add	x2, sp, #0xe0
               	and	x3, x1, #0x3
               	cbnz	w3, <addr>
               	lsr	x1, x1, #8
               	mov	x3, #0xcccd             // =52429
               	movk	x3, #0xcccc, lsl #16
               	movk	x3, #0xcccc, lsl #32
               	movk	x3, #0xccc, lsl #48
               	umulh	x3, x1, x3
               	mov	x4, #0x14               // =20
               	msub	x1, x3, x4, x1
               	sub	x1, x1, #0xa
               	b	<addr>
               	lsr	x1, x1, #8
               	sxtb	x1, w1
               	b	<addr>
               	ldr	q16, [sp, #0xe0]
               	str	q16, [sp, #0x190]
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strh	w1, [x2, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.ge	<addr>
               	adrp	x2, <page>
               	ldr	x1, [x2, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x2, #0x10]
               	add	x2, sp, #0xf0
               	and	x3, x1, #0x3
               	cbnz	w3, <addr>
               	lsr	x1, x1, #8
               	mov	x3, #0x6667             // =26215
               	movk	x3, #0x6666, lsl #16
               	movk	x3, #0x6666, lsl #32
               	movk	x3, #0x666, lsl #48
               	umulh	x3, x1, x3
               	mov	x4, #0x28               // =40
               	msub	x1, x3, x4, x1
               	sub	x1, x1, #0x14
               	b	<addr>
               	lsr	x1, x1, #8
               	sxth	x1, w1
               	b	<addr>
               	ldr	q16, [sp, #0xf0]
               	str	q16, [sp, #0x180]
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strh	w1, [x2, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.ge	<addr>
               	adrp	x2, <page>
               	ldr	x1, [x2, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x2, #0x10]
               	add	x2, sp, #0x100
               	and	x3, x1, #0x3
               	cbnz	w3, <addr>
               	lsr	x1, x1, #8
               	mov	x3, #0x6667             // =26215
               	movk	x3, #0x6666, lsl #16
               	movk	x3, #0x6666, lsl #32
               	movk	x3, #0x666, lsl #48
               	umulh	x3, x1, x3
               	mov	x4, #0x28               // =40
               	msub	x1, x3, x4, x1
               	sub	x1, x1, #0x14
               	b	<addr>
               	lsr	x1, x1, #8
               	sxth	x1, w1
               	b	<addr>
               	ldr	q16, [sp, #0x100]
               	str	q16, [sp, #0x170]
               	bl	<addr>
               	str	q0, [sp, #0x160]
               	bl	<addr>
               	str	q0, [sp, #0x140]
               	bl	<addr>
               	str	q0, [sp, #0x150]
               	bl	<addr>
               	ldr	q1, [sp, #0x1a0]
               	ldr	q2, [sp, #0x190]
               	sqrshl	v3.16b, v1.16b, v2.16b
               	str	q3, [sp, #0x30]
               	mov	d2, v2.d[1]
               	uqrshl	v1.8b, v1.8b, v2.8b
               	fmov	x0, d1
               	ldr	q1, [sp, #0x180]
               	fmov	d3, d1
               	ldr	q2, [sp, #0x170]
               	fmov	d4, d2
               	sqrshl	v3.4h, v3.4h, v4.4h
               	fmov	x1, d3
               	uqrshl	v1.8h, v1.8h, v2.8h
               	str	q1, [sp, #0x40]
               	ldr	q1, [sp, #0x160]
               	ldr	q2, [sp, #0x140]
               	sqrshl	v3.4s, v1.4s, v2.4s
               	str	q3, [sp, #0x50]
               	uqrshl	v1.2s, v1.2s, v2.2s
               	fmov	x2, d1
               	ldr	q1, [sp, #0x150]
               	fmov	d2, d1
               	fmov	d3, d0
               	sqrshl	d2, d2, d3
               	fmov	x3, d2
               	uqrshl	v1.2d, v1.2d, v0.2d
               	str	q1, [sp, #0x60]
               	adrp	x4, <page>
               	ldr	x5, [x4, #0x18]
               	ldrb	w6, [sp, #0x30]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0x31]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0x32]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0x33]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0x34]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0x35]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0x36]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0x37]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0x38]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0x39]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0x3a]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0x3b]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0x3c]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0x3d]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0x3e]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0x3f]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	and	x6, x0, #0xff
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ubfx	x6, x0, #8, #8
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ubfx	x6, x0, #16, #8
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ubfx	x6, x0, #24, #8
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ubfx	x6, x0, #32, #8
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ubfx	x6, x0, #40, #8
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ubfx	x6, x0, #48, #8
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	eor	x0, x5, x0, lsr #56
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	and	x5, x1, #0xff
               	eor	x0, x0, x5
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x5, x1, #8, #8
               	eor	x0, x0, x5
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x5, x1, #16, #8
               	eor	x0, x0, x5
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x5, x1, #24, #8
               	eor	x0, x0, x5
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x5, x1, #32, #8
               	eor	x0, x0, x5
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x5, x1, #40, #8
               	eor	x0, x0, x5
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x5, x1, #48, #8
               	eor	x0, x0, x5
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	eor	x0, x0, x1, lsr #56
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x40]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x41]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x42]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x43]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x44]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x45]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x46]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x47]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x48]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x49]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x4a]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x4b]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x4c]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x4d]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x4e]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x4f]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x50]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x51]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x52]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x53]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x54]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x55]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x56]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x57]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x58]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x59]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x5a]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x5b]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x5c]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x5d]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x5e]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x5f]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	and	x1, x2, #0xff
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x2, #8, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x2, #16, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x2, #24, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x2, #32, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x2, #40, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x2, #48, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	eor	x0, x0, x2, lsr #56
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	and	x1, x3, #0xff
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x3, #8, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x3, #16, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x3, #24, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x3, #32, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x3, #40, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x3, #48, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	eor	x0, x0, x3, lsr #56
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x60]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x61]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x62]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x63]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x64]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x65]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x66]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x67]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x68]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x69]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x6a]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x6b]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x6c]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x6d]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x6e]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x6f]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x4, #0x18]
               	str	q0, [sp, #0x130]
               	bl	<addr>
               	fmov	d16, x0
               	str	q16, [sp, #0x140]
               	bl	<addr>
               	ldr	q1, [sp, #0x140]
               	mov	v1.d[1], x0
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x0, #0x10]
               	and	x2, x1, #0x7
               	cbnz	w2, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	lsr	x1, x1, #8
               	mov	x3, #0xaaab             // =43691
               	movk	x3, #0xaaaa, lsl #16
               	movk	x3, #0xaaaa, lsl #32
               	movk	x3, #0xaaa, lsl #48
               	umulh	x3, x1, x3
               	mov	x4, #0x18               // =24
               	msub	x1, x3, x4, x1
               	ldr	w1, [x2, x1, lsl #2]
               	fmov	s0, w1
               	ldr	x1, [x0, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x0, #0x10]
               	and	x2, x1, #0x7
               	cbnz	w2, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	lsr	x1, x1, #8
               	mov	x3, #0xaaab             // =43691
               	movk	x3, #0xaaaa, lsl #16
               	movk	x3, #0xaaaa, lsl #32
               	movk	x3, #0xaaa, lsl #48
               	umulh	x3, x1, x3
               	mov	x4, #0x18               // =24
               	msub	x1, x3, x4, x1
               	ldr	w1, [x2, x1, lsl #2]
               	mov	v16.16b, v0.16b
               	mov	v16.s[1], w1
               	str	q16, [sp, #0x140]
               	ldr	x1, [x0, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x0, #0x10]
               	and	x2, x1, #0x7
               	cbnz	w2, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	lsr	x1, x1, #8
               	mov	x3, #0xaaab             // =43691
               	movk	x3, #0xaaaa, lsl #16
               	movk	x3, #0xaaaa, lsl #32
               	movk	x3, #0xaaa, lsl #48
               	umulh	x3, x1, x3
               	mov	x4, #0x18               // =24
               	msub	x1, x3, x4, x1
               	ldr	w1, [x2, x1, lsl #2]
               	ldr	q0, [sp, #0x140]
               	mov	v0.s[2], w1
               	ldr	x1, [x0, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x0, #0x10]
               	and	x0, x1, #0x7
               	cbnz	w0, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	lsr	x0, x1, #8
               	mov	x1, #0xaaab             // =43691
               	movk	x1, #0xaaaa, lsl #16
               	movk	x1, #0xaaaa, lsl #32
               	movk	x1, #0xaaa, lsl #48
               	umulh	x1, x0, x1
               	mov	x3, #0x18               // =24
               	msub	x0, x1, x3, x0
               	ldr	w0, [x2, x0, lsl #2]
               	mov	v16.16b, v0.16b
               	mov	v16.s[3], w0
               	str	q16, [sp, #0x120]
               	str	q1, [sp, #0x110]
               	bl	<addr>
               	ldr	q1, [sp, #0x110]
               	fmov	d8, x0
               	tbz	w21, #0x0, <addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	q0, [x0]
               	fmul	v1.2d, v1.2d, v0.2d
               	b	<addr>
               	cmp	w0, #0x1
               	b.ne	<addr>
               	lsr	x0, x1, #32
               	and	w0, w0, #0x80ffffff
               	b	<addr>
               	cmp	w0, #0x2
               	b.ne	<addr>
               	ubfx	x0, x1, #20, #25
               	mov	x17, #0x3f000000        // =1056964608
               	add	x0, x0, x17
               	b	<addr>
               	lsr	x0, x1, #16
               	b	<addr>
               	cmp	w2, #0x1
               	b.ne	<addr>
               	lsr	x1, x1, #32
               	and	w1, w1, #0x80ffffff
               	b	<addr>
               	cmp	w2, #0x2
               	b.ne	<addr>
               	ubfx	x1, x1, #20, #25
               	mov	x17, #0x3f000000        // =1056964608
               	add	x1, x1, x17
               	b	<addr>
               	lsr	x1, x1, #16
               	b	<addr>
               	cmp	w2, #0x1
               	b.ne	<addr>
               	lsr	x1, x1, #32
               	and	w1, w1, #0x80ffffff
               	b	<addr>
               	cmp	w2, #0x2
               	b.ne	<addr>
               	ubfx	x1, x1, #20, #25
               	mov	x17, #0x3f000000        // =1056964608
               	add	x1, x1, x17
               	b	<addr>
               	lsr	x1, x1, #16
               	b	<addr>
               	cmp	w2, #0x1
               	b.ne	<addr>
               	lsr	x1, x1, #32
               	and	w1, w1, #0x80ffffff
               	b	<addr>
               	cmp	w2, #0x2
               	b.ne	<addr>
               	ubfx	x1, x1, #20, #25
               	mov	x17, #0x3f000000        // =1056964608
               	add	x1, x1, x17
               	b	<addr>
               	lsr	x1, x1, #16
               	b	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	mov	x17, #0xc6af            // =50863
               	movk	x17, #0xd1ed, lsl #16
               	movk	x17, #0xc97e, lsl #32
               	movk	x17, #0x4d14, lsl #48
               	cmp	x0, x17
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, eq
               	ldr	x22, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp]
               	add	sp, sp, #0x240
               	ldp	x29, x30, [sp], #0x10
               	ret
