
arm_neon_roundings_on_seeded_lanes.aarch64:	file format elf64-littleaarch64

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

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x2c0
               	stp	d8, d9, [sp]
               	stp	x20, x21, [sp, #0x10]
               	mov	x20, #0x0               // =0
               	b	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x3e8
               	b.ge	<addr>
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
               	mov	v0.s[3], w1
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
               	ldr	x2, [x0, #0x10]
               	eor	x2, x2, x2, lsl #13
               	eor	x2, x2, x2, lsr #7
               	eor	x2, x2, x2, lsl #17
               	str	x2, [x0, #0x10]
               	and	x0, x2, #0x7
               	cbnz	w0, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	lsr	x0, x2, #8
               	mov	x2, #0xaaab             // =43691
               	movk	x2, #0xaaaa, lsl #16
               	movk	x2, #0xaaaa, lsl #32
               	movk	x2, #0xaaa, lsl #48
               	umulh	x2, x0, x2
               	mov	x4, #0x18               // =24
               	msub	x0, x2, x4, x0
               	ldr	w0, [x3, x0, lsl #2]
               	mov	w1, w1
               	orr	x0, x1, x0, lsl #32
               	fmov	d8, x0
               	str	q0, [sp, #0x200]
               	bl	<addr>
               	ldr	q0, [sp, #0x200]
               	fmov	d16, x0
               	str	q16, [sp, #0x220]
               	str	q0, [sp, #0x200]
               	bl	<addr>
               	ldr	q0, [sp, #0x200]
               	ldr	q1, [sp, #0x220]
               	mov	v1.d[1], x0
               	str	q0, [sp, #0x200]
               	str	q1, [sp, #0x210]
               	bl	<addr>
               	ldr	q0, [sp, #0x200]
               	ldr	q1, [sp, #0x210]
               	fmov	d9, x0
               	tbz	w20, #0x0, <addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	q2, [x0]
               	fmul	v0.4s, v0.4s, v2.4s
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	q2, [x0]
               	fmul	v1.2d, v1.2d, v2.2d
               	str	q1, [sp, #0x210]
               	str	q0, [sp, #0x200]
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	ldr	q1, [sp, #0x210]
               	ldr	q0, [sp, #0x200]
               	frintz	v2.4s, v0.4s
               	str	q2, [sp, #0x20]
               	frintz	v2.2s, v8.2s
               	fmov	x0, d2
               	frintz	v2.2d, v1.2d
               	str	q2, [sp, #0x30]
               	frintz	d2, d9
               	fmov	x2, d2
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [sp, #0x20]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x21]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x22]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x23]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x24]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x25]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x26]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x27]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x28]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x29]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x2a]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x2b]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x2c]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x2d]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x2e]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x2f]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	and	x4, x0, #0xff
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #8, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #16, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #24, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #32, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #40, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #48, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	eor	x0, x3, x0, lsr #56
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x30]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x31]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x32]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x33]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x34]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x35]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x36]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x37]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x38]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x39]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x3a]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x3b]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x3c]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x3d]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x3e]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x3f]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	and	x3, x2, #0xff
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #8, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #16, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #24, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #32, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #40, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #48, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	eor	x0, x0, x2, lsr #56
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x1, #0x18]
               	frintn	v2.4s, v0.4s
               	str	q2, [sp, #0x40]
               	frintn	v2.2s, v8.2s
               	fmov	x0, d2
               	frintn	v2.2d, v1.2d
               	str	q2, [sp, #0x50]
               	frintn	d2, d9
               	fmov	x2, d2
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [sp, #0x40]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x41]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x42]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x43]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x44]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x45]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x46]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x47]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x48]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x49]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x4a]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x4b]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x4c]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x4d]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x4e]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x4f]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	and	x4, x0, #0xff
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #8, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #16, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #24, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #32, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #40, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #48, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	eor	x0, x3, x0, lsr #56
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x50]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x51]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x52]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x53]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x54]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x55]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x56]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x57]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x58]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x59]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x5a]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x5b]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x5c]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x5d]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x5e]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x5f]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	and	x3, x2, #0xff
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #8, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #16, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #24, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #32, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #40, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #48, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	eor	x0, x0, x2, lsr #56
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x1, #0x18]
               	frintm	v2.4s, v0.4s
               	str	q2, [sp, #0x60]
               	frintm	v2.2s, v8.2s
               	fmov	x0, d2
               	frintm	v2.2d, v1.2d
               	str	q2, [sp, #0x70]
               	frintm	d2, d9
               	fmov	x2, d2
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [sp, #0x60]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x61]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x62]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x63]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x64]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x65]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x66]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x67]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x68]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x69]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x6a]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x6b]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x6c]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x6d]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x6e]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x6f]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	and	x4, x0, #0xff
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #8, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #16, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #24, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #32, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #40, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #48, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	eor	x0, x3, x0, lsr #56
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x70]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x71]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x72]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x73]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x74]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x75]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x76]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x77]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x78]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x79]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x7a]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x7b]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x7c]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x7d]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x7e]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x7f]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	and	x3, x2, #0xff
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #8, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #16, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #24, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #32, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #40, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #48, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	eor	x0, x0, x2, lsr #56
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x1, #0x18]
               	frintp	v2.4s, v0.4s
               	str	q2, [sp, #0x80]
               	frintp	v2.2s, v8.2s
               	fmov	x0, d2
               	frintp	v2.2d, v1.2d
               	str	q2, [sp, #0x90]
               	frintp	d2, d9
               	fmov	x2, d2
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [sp, #0x80]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x81]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x82]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x83]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x84]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x85]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x86]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x87]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x88]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x89]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x8a]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x8b]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x8c]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x8d]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x8e]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0x8f]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	and	x4, x0, #0xff
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #8, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #16, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #24, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #32, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #40, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #48, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	eor	x0, x3, x0, lsr #56
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x90]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x91]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x92]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x93]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x94]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x95]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x96]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x97]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x98]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x99]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x9a]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x9b]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x9c]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x9d]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x9e]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0x9f]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	and	x3, x2, #0xff
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #8, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #16, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #24, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #32, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #40, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #48, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	eor	x0, x0, x2, lsr #56
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x1, #0x18]
               	frinta	v2.4s, v0.4s
               	str	q2, [sp, #0xa0]
               	frinta	v2.2s, v8.2s
               	fmov	x0, d2
               	frinta	v2.2d, v1.2d
               	str	q2, [sp, #0xb0]
               	frinta	d2, d9
               	fmov	x2, d2
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [sp, #0xa0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xa1]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xa2]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xa3]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xa4]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xa5]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xa6]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xa7]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xa8]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xa9]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xaa]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xab]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xac]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xad]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xae]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xaf]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	and	x4, x0, #0xff
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #8, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #16, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #24, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #32, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #40, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #48, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	eor	x0, x3, x0, lsr #56
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xb0]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xb1]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xb2]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xb3]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xb4]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xb5]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xb6]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xb7]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xb8]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xb9]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xba]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xbb]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xbc]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xbd]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xbe]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xbf]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	and	x3, x2, #0xff
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #8, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #16, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #24, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #32, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #40, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #48, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	eor	x0, x0, x2, lsr #56
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x1, #0x18]
               	frinti	v2.4s, v0.4s
               	str	q2, [sp, #0xc0]
               	frinti	v2.2s, v8.2s
               	fmov	x0, d2
               	frinti	v2.2d, v1.2d
               	str	q2, [sp, #0xd0]
               	frinti	d2, d9
               	fmov	x2, d2
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [sp, #0xc0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xc1]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xc2]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xc3]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xc4]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xc5]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xc6]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xc7]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xc8]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xc9]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xca]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xcb]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xcc]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xcd]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xce]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xcf]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	and	x4, x0, #0xff
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #8, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #16, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #24, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #32, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #40, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #48, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	eor	x0, x3, x0, lsr #56
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xd0]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xd1]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xd2]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xd3]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xd4]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xd5]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xd6]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xd7]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xd8]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xd9]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xda]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xdb]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xdc]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xdd]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xde]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xdf]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	and	x3, x2, #0xff
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #8, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #16, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #24, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #32, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #40, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #48, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	eor	x0, x0, x2, lsr #56
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x1, #0x18]
               	frintx	v2.4s, v0.4s
               	str	q2, [sp, #0xe0]
               	frintx	v2.2s, v8.2s
               	fmov	x0, d2
               	frintx	v2.2d, v1.2d
               	str	q2, [sp, #0xf0]
               	frintx	d2, d9
               	fmov	x2, d2
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [sp, #0xe0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xe1]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xe2]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xe3]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xe4]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xe5]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xe6]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xe7]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xe8]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xe9]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xea]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xeb]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xec]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xed]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xee]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ldrb	w4, [sp, #0xef]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	and	x4, x0, #0xff
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #8, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #16, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #24, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #32, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #40, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	ubfx	x4, x0, #48, #8
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	eor	x0, x3, x0, lsr #56
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xf0]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xf1]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xf2]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xf3]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xf4]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xf5]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xf6]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xf7]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xf8]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xf9]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xfa]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xfb]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xfc]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xfd]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xfe]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w3, [sp, #0xff]
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	and	x3, x2, #0xff
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #8, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #16, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #24, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #32, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #40, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x3, x2, #48, #8
               	eor	x0, x0, x3
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	eor	x0, x0, x2, lsr #56
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x1, #0x18]
               	frint32x	v2.4s, v0.4s
               	str	q2, [sp, #0x100]
               	frint32x	v2.2s, v8.2s
               	add	x3, sp, #0x230
               	str	d2, [sp, #0x230]
               	frint32x	v2.2d, v1.2d
               	str	q2, [sp, #0x110]
               	frint32x	d2, d9
               	str	d2, [sp, #0x238]
               	ldr	x0, [x1, #0x18]
               	ldrb	w2, [sp, #0x100]
               	eor	x0, x0, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w2, [sp, #0x101]
               	eor	x0, x0, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w2, [sp, #0x102]
               	eor	x0, x0, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w2, [sp, #0x103]
               	eor	x0, x0, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w2, [sp, #0x104]
               	eor	x0, x0, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w2, [sp, #0x105]
               	eor	x0, x0, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w2, [sp, #0x106]
               	eor	x0, x0, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w2, [sp, #0x107]
               	eor	x0, x0, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w2, [sp, #0x108]
               	eor	x0, x0, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w2, [sp, #0x109]
               	eor	x0, x0, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w2, [sp, #0x10a]
               	eor	x0, x0, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w2, [sp, #0x10b]
               	eor	x0, x0, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w2, [sp, #0x10c]
               	eor	x0, x0, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w2, [sp, #0x10d]
               	eor	x0, x0, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w2, [sp, #0x10e]
               	eor	x0, x0, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w2, [sp, #0x10f]
               	eor	x0, x0, x2
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x1, #0x18]
               	mov	x0, #0x0                // =0
               	cmp	w0, #0x8
               	b.hs	<addr>
               	ldr	x2, [x1, #0x18]
               	ldrb	w4, [x3, x0]
               	eor	x2, x2, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x2, x2, x17
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lo	<addr>
               	str	x2, [x1, #0x18]
               	add	x3, sp, #0x110
               	mov	x0, #0x0                // =0
               	cmp	w0, #0x10
               	b.hs	<addr>
               	ldr	x2, [x1, #0x18]
               	ldrb	w4, [x3, x0]
               	eor	x2, x2, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x2, x2, x17
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lo	<addr>
               	str	x2, [x1, #0x18]
               	add	x3, sp, #0x238
               	mov	x0, #0x0                // =0
               	cmp	w0, #0x8
               	b.hs	<addr>
               	ldr	x2, [x1, #0x18]
               	ldrb	w4, [x3, x0]
               	eor	x2, x2, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x2, x2, x17
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lo	<addr>
               	str	x2, [x1, #0x18]
               	frint32z	v2.4s, v0.4s
               	add	x3, sp, #0x120
               	str	q2, [sp, #0x120]
               	frint32z	v2.2s, v8.2s
               	str	d2, [sp, #0x240]
               	frint32z	v2.2d, v1.2d
               	str	q2, [sp, #0x130]
               	frint32z	d2, d9
               	str	d2, [sp, #0x248]
               	mov	x0, #0x0                // =0
               	cmp	w0, #0x10
               	b.hs	<addr>
               	ldr	x2, [x1, #0x18]
               	ldrb	w4, [x3, x0]
               	eor	x2, x2, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x2, x2, x17
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lo	<addr>
               	str	x2, [x1, #0x18]
               	add	x3, sp, #0x240
               	mov	x0, #0x0                // =0
               	cmp	w0, #0x8
               	b.hs	<addr>
               	ldr	x2, [x1, #0x18]
               	ldrb	w4, [x3, x0]
               	eor	x2, x2, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x2, x2, x17
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lo	<addr>
               	str	x2, [x1, #0x18]
               	add	x3, sp, #0x130
               	mov	x0, #0x0                // =0
               	cmp	w0, #0x10
               	b.hs	<addr>
               	ldr	x2, [x1, #0x18]
               	ldrb	w4, [x3, x0]
               	eor	x2, x2, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x2, x2, x17
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lo	<addr>
               	str	x2, [x1, #0x18]
               	add	x3, sp, #0x248
               	mov	x0, #0x0                // =0
               	cmp	w0, #0x8
               	b.hs	<addr>
               	ldr	x2, [x1, #0x18]
               	ldrb	w4, [x3, x0]
               	eor	x2, x2, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x2, x2, x17
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lo	<addr>
               	str	x2, [x1, #0x18]
               	frint64x	v2.4s, v0.4s
               	add	x3, sp, #0x140
               	str	q2, [sp, #0x140]
               	frint64x	v2.2s, v8.2s
               	str	d2, [sp, #0x250]
               	frint64x	v2.2d, v1.2d
               	str	q2, [sp, #0x150]
               	frint64x	d2, d9
               	str	d2, [sp, #0x258]
               	mov	x0, #0x0                // =0
               	cmp	w0, #0x10
               	b.hs	<addr>
               	ldr	x2, [x1, #0x18]
               	ldrb	w4, [x3, x0]
               	eor	x2, x2, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x2, x2, x17
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lo	<addr>
               	str	x2, [x1, #0x18]
               	add	x2, sp, #0x250
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lo	<addr>
               	add	x2, sp, #0x150
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lo	<addr>
               	add	x2, sp, #0x258
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lo	<addr>
               	frint64z	v2.4s, v0.4s
               	add	x2, sp, #0x160
               	str	q2, [sp, #0x160]
               	frint64z	v2.2s, v8.2s
               	str	d2, [sp, #0x260]
               	frint64z	v2.2d, v1.2d
               	str	q2, [sp, #0x170]
               	frint64z	d2, d9
               	str	d2, [sp, #0x268]
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lo	<addr>
               	add	x2, sp, #0x260
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lo	<addr>
               	add	x2, sp, #0x170
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lo	<addr>
               	add	x2, sp, #0x268
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lo	<addr>
               	fmov	s2, s0
               	mov	x0, #0x0                // =0
               	fmov	s2, s2
               	frintn	v2.2s, v2.2s
               	str	s2, [sp, #0x270]
               	add	x2, sp, #0x270
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lo	<addr>
               	str	q1, [sp, #0x210]
               	str	q0, [sp, #0x200]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	sxtw	x0, w0
               	ldr	q1, [sp, #0x210]
               	ldr	q0, [sp, #0x200]
               	cmp	x0, #0x0
               	cset	x0, eq
               	cmp	w0, #0x0
               	cset	x21, eq
               	str	q1, [sp, #0x210]
               	str	q0, [sp, #0x200]
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	sxtw	x0, w0
               	ldr	q1, [sp, #0x210]
               	ldr	q0, [sp, #0x200]
               	cmp	x0, #0x0
               	cset	x0, eq
               	cmp	w0, #0x0
               	cset	x0, eq
               	orr	x21, x21, x0, lsl #1
               	str	q1, [sp, #0x210]
               	str	q0, [sp, #0x200]
               	mov	x0, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	ldr	q1, [sp, #0x210]
               	ldr	q0, [sp, #0x200]
               	cmp	x0, #0x0
               	cset	x0, eq
               	cmp	w0, #0x0
               	cset	x0, eq
               	orr	x21, x21, x0, lsl #2
               	str	q1, [sp, #0x210]
               	str	q0, [sp, #0x200]
               	mov	x0, #0x8                // =8
               	bl	<addr>
               	sxtw	x0, w0
               	ldr	q1, [sp, #0x210]
               	ldr	q0, [sp, #0x200]
               	cmp	x0, #0x0
               	cset	x0, eq
               	cmp	w0, #0x0
               	cset	x0, eq
               	orr	x21, x21, x0, lsl #3
               	str	q1, [sp, #0x210]
               	str	q0, [sp, #0x200]
               	mov	x0, #0x10               // =16
               	bl	<addr>
               	sxtw	x0, w0
               	ldr	q1, [sp, #0x210]
               	ldr	q0, [sp, #0x200]
               	cmp	x0, #0x0
               	cset	x0, eq
               	cmp	w0, #0x0
               	cset	x0, eq
               	orr	x0, x21, x0, lsl #4
               	str	w0, [sp, #0x2b8]
               	add	x2, sp, #0x2b8
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lo	<addr>
               	and	x0, x20, #0x3
               	cmp	w0, #0x2
               	b.ne	<addr>
               	and	x0, x20, #0x7
               	cmp	w0, #0x2
               	mov	x16, #0x400000          // =4194304
               	mov	x17, #0xc00000          // =12582912
               	csel	x0, x16, x17, eq
               	str	q1, [sp, #0x210]
               	str	q0, [sp, #0x200]
               	bl	<addr>
               	ldr	q1, [sp, #0x210]
               	ldr	q0, [sp, #0x200]
               	frinti	v2.4s, v0.4s
               	add	x2, sp, #0x180
               	str	q2, [sp, #0x180]
               	frinti	v2.2s, v8.2s
               	str	d2, [sp, #0x278]
               	frinti	v2.2d, v1.2d
               	str	q2, [sp, #0x190]
               	frinti	d2, d9
               	str	d2, [sp, #0x280]
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lo	<addr>
               	add	x2, sp, #0x278
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lo	<addr>
               	add	x2, sp, #0x190
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lo	<addr>
               	add	x2, sp, #0x280
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lo	<addr>
               	frintx	v2.4s, v0.4s
               	add	x2, sp, #0x1a0
               	str	q2, [sp, #0x1a0]
               	frintx	v2.2s, v8.2s
               	str	d2, [sp, #0x288]
               	frintx	v2.2d, v1.2d
               	str	q2, [sp, #0x1b0]
               	frintx	d2, d9
               	str	d2, [sp, #0x290]
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lo	<addr>
               	add	x2, sp, #0x288
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lo	<addr>
               	add	x2, sp, #0x1b0
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lo	<addr>
               	add	x2, sp, #0x290
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lo	<addr>
               	frint32x	v2.4s, v0.4s
               	add	x2, sp, #0x1c0
               	str	q2, [sp, #0x1c0]
               	frint32x	v2.2s, v8.2s
               	str	d2, [sp, #0x298]
               	frint32x	v2.2d, v1.2d
               	str	q2, [sp, #0x1d0]
               	frint32x	d2, d9
               	str	d2, [sp, #0x2a0]
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lo	<addr>
               	add	x2, sp, #0x298
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lo	<addr>
               	add	x2, sp, #0x1d0
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lo	<addr>
               	add	x2, sp, #0x2a0
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lo	<addr>
               	frint64x	v0.4s, v0.4s
               	add	x2, sp, #0x1e0
               	str	q0, [sp, #0x1e0]
               	frint64x	v0.2s, v8.2s
               	str	d0, [sp, #0x2a8]
               	frint64x	v0.2d, v1.2d
               	str	q0, [sp, #0x1f0]
               	frint64x	d0, d9
               	str	d0, [sp, #0x2b0]
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lo	<addr>
               	add	x2, sp, #0x2a8
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lo	<addr>
               	add	x2, sp, #0x1f0
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lo	<addr>
               	add	x2, sp, #0x2b0
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lo	<addr>
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	b	<addr>
               	cmp	w0, #0x1
               	b.ne	<addr>
               	lsr	x0, x2, #32
               	and	w0, w0, #0x80ffffff
               	b	<addr>
               	cmp	w0, #0x2
               	b.ne	<addr>
               	ubfx	x0, x2, #20, #25
               	mov	x17, #0x3f000000        // =1056964608
               	add	x0, x0, x17
               	b	<addr>
               	lsr	x0, x2, #16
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
               	mov	x17, #0x8f04            // =36612
               	movk	x17, #0x8a03, lsl #16
               	movk	x17, #0xa214, lsl #32
               	movk	x17, #0x110c, lsl #48
               	cmp	x0, x17
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, eq
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x2c0
               	ldp	x29, x30, [sp], #0x10
               	ret
