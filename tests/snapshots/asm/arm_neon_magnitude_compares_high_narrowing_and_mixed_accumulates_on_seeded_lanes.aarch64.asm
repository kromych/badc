
arm_neon_magnitude_compares_high_narrowing_and_mixed_accumulates_on_seeded_lanes.aarch64:	file format elf64-littleaarch64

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

<f4>:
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
               	mov	v0.s[1], w1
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
               	mov	v0.s[3], w0
               	ret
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

<f2>:
               	adrp	x1, <page>
               	ldr	x0, [x1, #0x10]
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	str	x0, [x1, #0x10]
               	and	x2, x0, #0x7
               	cbnz	w2, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	lsr	x0, x0, #8
               	mov	x3, #0xaaab             // =43691
               	movk	x3, #0xaaaa, lsl #16
               	movk	x3, #0xaaaa, lsl #32
               	movk	x3, #0xaaa, lsl #48
               	umulh	x3, x0, x3
               	mov	x4, #0x18               // =24
               	msub	x0, x3, x4, x0
               	ldr	w0, [x2, x0, lsl #2]
               	ldr	x2, [x1, #0x10]
               	eor	x2, x2, x2, lsl #13
               	eor	x2, x2, x2, lsr #7
               	eor	x2, x2, x2, lsl #17
               	str	x2, [x1, #0x10]
               	and	x1, x2, #0x7
               	cbnz	w1, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	lsr	x1, x2, #8
               	mov	x2, #0xaaab             // =43691
               	movk	x2, #0xaaaa, lsl #16
               	movk	x2, #0xaaaa, lsl #32
               	movk	x2, #0xaaa, lsl #48
               	umulh	x2, x1, x2
               	mov	x4, #0x18               // =24
               	msub	x1, x2, x4, x1
               	ldr	w1, [x3, x1, lsl #2]
               	mov	w0, w0
               	orr	x0, x0, x1, lsl #32
               	fmov	d0, x0
               	ret
               	cmp	w1, #0x1
               	b.ne	<addr>
               	lsr	x1, x2, #32
               	and	w1, w1, #0x80ffffff
               	b	<addr>
               	cmp	w1, #0x2
               	b.ne	<addr>
               	ubfx	x1, x2, #20, #25
               	mov	x17, #0x3f000000        // =1056964608
               	add	x1, x1, x17
               	b	<addr>
               	lsr	x1, x2, #16
               	b	<addr>
               	cmp	w2, #0x1
               	b.ne	<addr>
               	lsr	x0, x0, #32
               	and	w0, w0, #0x80ffffff
               	b	<addr>
               	cmp	w2, #0x2
               	b.ne	<addr>
               	ubfx	x0, x0, #20, #25
               	mov	x17, #0x3f000000        // =1056964608
               	add	x0, x0, x17
               	b	<addr>
               	lsr	x0, x0, #16
               	b	<addr>

<i64>:
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x0, #0x10]
               	and	x2, x1, #0x7
               	cbnz	w2, <addr>
               	mov	x1, #-0x8000000000000000 // =-9223372036854775808
               	fmov	d0, x1
               	ldr	x1, [x0, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x0, #0x10]
               	and	x2, x1, #0x7
               	cbnz	w2, <addr>
               	mov	x1, #-0x8000000000000000 // =-9223372036854775808
               	mov	v0.d[1], x1
               	ret
               	cmp	w2, #0x1
               	b.ne	<addr>
               	mov	x1, #0x7fffffffffffffff // =9223372036854775807
               	b	<addr>
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x0, #0x10]
               	b	<addr>
               	cmp	w2, #0x1
               	b.ne	<addr>
               	mov	x1, #0x7fffffffffffffff // =9223372036854775807
               	b	<addr>
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x0, #0x10]
               	b	<addr>

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x230
               	stp	d8, d9, [sp]
               	stp	d10, d11, [sp, #0x10]
               	str	x20, [sp, #0x20]
               	mov	x20, #0x0               // =0
               	bl	<addr>
               	str	q0, [sp, #0x1c0]
               	bl	<addr>
               	str	q0, [sp, #0x1b0]
               	bl	<addr>
               	fmov	d8, d0
               	bl	<addr>
               	fmov	d10, d0
               	bl	<addr>
               	fmov	d16, x0
               	str	q16, [sp, #0x1a0]
               	bl	<addr>
               	ldr	q16, [sp, #0x1a0]
               	mov	v16.d[1], x0
               	str	q16, [sp, #0x1a0]
               	bl	<addr>
               	fmov	d16, x0
               	str	q16, [sp, #0x190]
               	bl	<addr>
               	ldr	q16, [sp, #0x190]
               	mov	v16.d[1], x0
               	str	q16, [sp, #0x190]
               	bl	<addr>
               	fmov	d9, x0
               	bl	<addr>
               	fmov	d11, x0
               	ldr	q1, [sp, #0x1c0]
               	ldr	q2, [sp, #0x1b0]
               	facge	v0.4s, v1.4s, v2.4s
               	str	q0, [sp, #0x30]
               	facgt	v0.4s, v2.4s, v1.4s
               	str	q0, [sp, #0x40]
               	facgt	v0.2s, v8.2s, v10.2s
               	fmov	x0, d0
               	facge	v0.2s, v10.2s, v8.2s
               	fmov	x1, d0
               	ldr	q3, [sp, #0x1a0]
               	ldr	q4, [sp, #0x190]
               	facgt	v0.2d, v3.2d, v4.2d
               	str	q0, [sp, #0x50]
               	facge	v0.2d, v4.2d, v3.2d
               	str	q0, [sp, #0x60]
               	facge	d0, d9, d11
               	fmov	x2, d0
               	facgt	d0, d11, d9
               	fmov	x3, d0
               	fmov	s0, s1
               	fmov	s1, s2
               	facge	v0.2s, v0.2s, v1.2s
               	mov	w4, v0.s[0]
               	str	w4, [sp, #0x1d0]
               	mov	d0, v3.d[1]
               	mov	d1, v4.d[1]
               	facgt	d0, d1, d0
               	mov	x4, v0.d[0]
               	str	x4, [sp, #0x1d8]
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
               	ldrb	w6, [sp, #0x40]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0x41]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0x42]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0x43]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0x44]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0x45]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0x46]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0x47]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0x48]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0x49]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0x4a]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0x4b]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0x4c]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0x4d]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0x4e]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0x4f]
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
               	ldrb	w1, [sp, #0x1d0]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x1d1]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x1d2]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x1d3]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x1d8]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x1d9]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x1da]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x1db]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x1dc]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x1dd]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x1de]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x1df]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x4, #0x18]
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strh	w1, [x3, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.ge	<addr>
               	adrp	x2, <page>
               	ldr	x1, [x2, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x2, #0x10]
               	add	x3, sp, #0x100
               	and	x2, x1, #0x7
               	cbnz	w2, <addr>
               	mov	x1, #-0x8000            // =-32768
               	b	<addr>
               	lsr	x1, x1, #8
               	sxth	x1, w1
               	cmp	w2, #0x1
               	mov	x16, #0x7fff            // =32767
               	csel	x1, x16, x1, eq
               	b	<addr>
               	ldr	q1, [sp, #0x100]
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strh	w1, [x3, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.ge	<addr>
               	adrp	x2, <page>
               	ldr	x1, [x2, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x2, #0x10]
               	add	x3, sp, #0x110
               	and	x2, x1, #0x7
               	cbnz	w2, <addr>
               	mov	x1, #-0x8000            // =-32768
               	b	<addr>
               	lsr	x1, x1, #8
               	sxth	x1, w1
               	cmp	w2, #0x1
               	mov	x16, #0x7fff            // =32767
               	csel	x1, x16, x1, eq
               	b	<addr>
               	ldr	q2, [sp, #0x110]
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x3, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.ge	<addr>
               	adrp	x2, <page>
               	ldr	x1, [x2, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x2, #0x10]
               	add	x3, sp, #0x120
               	and	x2, x1, #0x7
               	cbnz	w2, <addr>
               	mov	x1, #-0x80000000        // =-2147483648
               	b	<addr>
               	lsr	x1, x1, #16
               	cmp	w2, #0x1
               	mov	x16, #0x7fffffff        // =2147483647
               	csel	x1, x16, x1, eq
               	b	<addr>
               	ldr	q16, [sp, #0x120]
               	str	q16, [sp, #0x1a0]
               	mov	x0, #0x0                // =0
               	b	<addr>
               	str	w1, [x3, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.ge	<addr>
               	adrp	x2, <page>
               	ldr	x1, [x2, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x2, #0x10]
               	add	x3, sp, #0x130
               	and	x2, x1, #0x7
               	cbnz	w2, <addr>
               	mov	x1, #-0x80000000        // =-2147483648
               	b	<addr>
               	lsr	x1, x1, #16
               	cmp	w2, #0x1
               	mov	x16, #0x7fffffff        // =2147483647
               	csel	x1, x16, x1, eq
               	b	<addr>
               	ldr	q16, [sp, #0x130]
               	str	q16, [sp, #0x190]
               	str	q1, [sp, #0x180]
               	str	q2, [sp, #0x170]
               	bl	<addr>
               	ldr	q1, [sp, #0x180]
               	ldr	q2, [sp, #0x170]
               	mov	v3.16b, v0.16b
               	str	q1, [sp, #0x180]
               	str	q2, [sp, #0x170]
               	str	q3, [sp, #0x160]
               	bl	<addr>
               	ldr	q1, [sp, #0x180]
               	ldr	q2, [sp, #0x170]
               	ldr	q3, [sp, #0x160]
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strb	w1, [x3, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.ge	<addr>
               	adrp	x2, <page>
               	ldr	x1, [x2, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x2, #0x10]
               	add	x3, sp, #0x140
               	and	x2, x1, #0x7
               	cbnz	w2, <addr>
               	mov	x1, #-0x80              // =-128
               	b	<addr>
               	lsr	x1, x1, #8
               	sxtb	x1, w1
               	cmp	w2, #0x1
               	mov	x16, #0x7f              // =127
               	csel	x1, x16, x1, eq
               	b	<addr>
               	ldr	q4, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strb	w1, [x3, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.ge	<addr>
               	adrp	x2, <page>
               	ldr	x1, [x2, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x2, #0x10]
               	add	x3, sp, #0x150
               	and	x2, x1, #0x7
               	cbnz	w2, <addr>
               	mov	x1, #-0x80              // =-128
               	b	<addr>
               	lsr	x1, x1, #8
               	sxtb	x1, w1
               	cmp	w2, #0x1
               	mov	x16, #0x7f              // =127
               	csel	x1, x16, x1, eq
               	b	<addr>
               	ldr	q5, [sp, #0x150]
               	addhn	v6.8b, v1.8h, v2.8h
               	fmov	x0, d6
               	rsubhn	v7.8b, v1.8h, v2.8h
               	fmov	x1, d7
               	ldr	q7, [sp, #0x1a0]
               	ldr	q19, [sp, #0x190]
               	raddhn	v20.4h, v7.4s, v19.4s
               	fmov	x2, d20
               	subhn	v20.2s, v3.2d, v0.2d
               	fmov	x3, d20
               	raddhn	v21.8b, v1.8h, v2.8h
               	mov	v6.d[1], v21.d[0]
               	str	q6, [sp, #0x70]
               	rsubhn	v6.2s, v3.2d, v0.2d
               	zip1	v6.2d, v20.2d, v6.2d
               	str	q6, [sp, #0x80]
               	adrp	x4, <page>
               	ldr	x5, [x4, #0x18]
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
               	ldrb	w1, [sp, #0x70]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x71]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x72]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x73]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x74]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x75]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x76]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x77]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x78]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x79]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x7a]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x7b]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x7c]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x7d]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x7e]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x7f]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x80]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x81]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x82]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x83]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x84]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x85]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x86]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x87]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x88]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x89]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x8a]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x8b]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x8c]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x8d]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x8e]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x8f]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x4, #0x18]
               	mov	v6.16b, v4.16b
               	suqadd	v6.16b, v5.16b
               	str	q6, [sp, #0x90]
               	fmov	d6, d1
               	fmov	d20, d2
               	usqadd	v6.4h, v20.4h
               	fmov	x0, d6
               	mov	v6.16b, v7.16b
               	suqadd	v6.4s, v19.4s
               	str	q6, [sp, #0xa0]
               	mov	v6.16b, v3.16b
               	usqadd	v6.2d, v0.2d
               	str	q6, [sp, #0xb0]
               	mov	x1, v3.d[0]
               	mov	x2, v0.d[1]
               	fmov	d6, x1
               	fmov	d7, x2
               	suqadd	d6, d7
               	mov	x1, v6.d[0]
               	str	x1, [sp, #0x1e0]
               	smov	x2, v4.b[3]
               	smov	x3, v5.b[4]
               	mov	x1, #0x0                // =0
               	fmov	d6, x1
               	mov	v6.b[0], w2
               	fmov	d7, x1
               	mov	v7.b[0], w3
               	usqadd	v6.8b, v7.8b
               	umov	w2, v6.b[0]
               	strb	w2, [sp, #0x1f8]
               	smov	x2, v1.h[2]
               	smov	x3, v2.h[5]
               	fmov	d6, x1
               	mov	v6.h[0], w2
               	fmov	d7, x1
               	mov	v7.h[0], w3
               	suqadd	v6.4h, v7.4h
               	smov	x1, v6.h[0]
               	strh	w1, [sp, #0x1f0]
               	ldr	x1, [x4, #0x18]
               	ldrb	w2, [sp, #0x90]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x91]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x92]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x93]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x94]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x95]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x96]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x97]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x98]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x99]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x9a]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x9b]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x9c]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x9d]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x9e]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ldrb	w2, [sp, #0x9f]
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	and	x2, x0, #0xff
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ubfx	x2, x0, #8, #8
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ubfx	x2, x0, #16, #8
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ubfx	x2, x0, #24, #8
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ubfx	x2, x0, #32, #8
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ubfx	x2, x0, #40, #8
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	ubfx	x2, x0, #48, #8
               	eor	x1, x1, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x1, x1, x17
               	eor	x0, x1, x0, lsr #56
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xa0]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xa1]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xa2]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xa3]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xa4]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xa5]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xa6]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xa7]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xa8]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xa9]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xaa]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xab]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xac]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xad]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xae]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xaf]
               	eor	x0, x0, x1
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
               	ldrb	w1, [sp, #0x1e0]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x1e1]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x1e2]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x1e3]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x1e4]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x1e5]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x1e6]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x1e7]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x1f8]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x1f0]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x1f1]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x4, #0x18]
               	rbit	v4.16b, v4.16b
               	str	q4, [sp, #0xc0]
               	rbit	v4.8b, v5.8b
               	fmov	x0, d4
               	ldr	q4, [sp, #0x1c0]
               	ldr	q16, [sp, #0x1b0]
               	fmul	v5.4s, v16.4s, v4.4s
               	fadd	v5.4s, v4.4s, v5.4s
               	str	q5, [sp, #0xd0]
               	fmul	d5, d11, d9
               	fsub	d5, d9, d5
               	mov	x1, v5.d[0]
               	fmul	v5.2s, v10.2s, v8.2s
               	fsub	v5.2s, v8.2s, v5.2s
               	mov	x2, v5.d[0]
               	smov	x3, v2.h[6]
               	mov	v1.h[3], w3
               	str	q1, [sp, #0xe0]
               	mov	s1, v4.s[2]
               	mov	v16.16b, v8.16b
               	mov	v16.s[1], v1.s[0]
               	fmov	d1, d16
               	fmov	x3, d1
               	mov	d0, v0.d[1]
               	mov	x5, v0.d[0]
               	mov	v0.16b, v3.16b
               	mov	v0.d[0], x5
               	str	q0, [sp, #0xf0]
               	ldr	x5, [x4, #0x18]
               	ldrb	w6, [sp, #0xc0]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0xc1]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0xc2]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0xc3]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0xc4]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0xc5]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0xc6]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0xc7]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0xc8]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0xc9]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0xca]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0xcb]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0xcc]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0xcd]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0xce]
               	eor	x5, x5, x6
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x5, x5, x17
               	ldrb	w6, [sp, #0xcf]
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
               	ldrb	w5, [sp, #0xd0]
               	eor	x0, x0, x5
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w5, [sp, #0xd1]
               	eor	x0, x0, x5
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w5, [sp, #0xd2]
               	eor	x0, x0, x5
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w5, [sp, #0xd3]
               	eor	x0, x0, x5
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w5, [sp, #0xd4]
               	eor	x0, x0, x5
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w5, [sp, #0xd5]
               	eor	x0, x0, x5
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w5, [sp, #0xd6]
               	eor	x0, x0, x5
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w5, [sp, #0xd7]
               	eor	x0, x0, x5
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w5, [sp, #0xd8]
               	eor	x0, x0, x5
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w5, [sp, #0xd9]
               	eor	x0, x0, x5
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w5, [sp, #0xda]
               	eor	x0, x0, x5
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w5, [sp, #0xdb]
               	eor	x0, x0, x5
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w5, [sp, #0xdc]
               	eor	x0, x0, x5
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w5, [sp, #0xdd]
               	eor	x0, x0, x5
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w5, [sp, #0xde]
               	eor	x0, x0, x5
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w5, [sp, #0xdf]
               	eor	x0, x0, x5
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
               	ldrb	w1, [sp, #0xe0]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xe1]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xe2]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xe3]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xe4]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xe5]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xe6]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xe7]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xe8]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xe9]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xea]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xeb]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xec]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xed]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xee]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xef]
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
               	ldrb	w1, [sp, #0xf0]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xf1]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xf2]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xf3]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xf4]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xf5]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xf6]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xf7]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xf8]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xf9]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xfa]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xfb]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xfc]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xfd]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xfe]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0xff]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x4, #0x18]
               	add	x20, x20, #0x1
               	cmp	w20, #0x3e8
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	mov	x17, #0x7372            // =29554
               	movk	x17, #0xcf96, lsl #16
               	movk	x17, #0xbdd1, lsl #32
               	movk	x17, #0x2fe, lsl #48
               	cmp	x0, x17
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, eq
               	ldr	x20, [sp, #0x20]
               	ldp	d10, d11, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
