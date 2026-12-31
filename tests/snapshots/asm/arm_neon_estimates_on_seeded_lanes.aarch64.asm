
arm_neon_estimates_on_seeded_lanes.aarch64:	file format elf64-littleaarch64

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

<main>:
               	stp	d8, d9, [sp, #-0x170]!
               	str	d10, [sp, #0x10]
               	stp	x20, x21, [sp, #0x20]
               	stp	x29, x30, [sp, #0x160]
               	add	x29, sp, #0x160
               	mov	x20, #0x0               // =0
               	mov	x21, x20
               	bl	<addr>
               	str	q0, [sp, #0x100]
               	bl	<addr>
               	str	q0, [sp, #0xf0]
               	bl	<addr>
               	fmov	d8, d0
               	bl	<addr>
               	fmov	d10, d0
               	bl	<addr>
               	fmov	d16, x0
               	str	q16, [sp, #0xe0]
               	bl	<addr>
               	ldr	q16, [sp, #0xe0]
               	mov	v16.d[1], x0
               	str	q16, [sp, #0xe0]
               	bl	<addr>
               	fmov	d16, x0
               	str	q16, [sp, #0xd0]
               	bl	<addr>
               	ldr	q16, [sp, #0xd0]
               	mov	v16.d[1], x0
               	str	q16, [sp, #0xd0]
               	bl	<addr>
               	fmov	d9, x0
               	bl	<addr>
               	fmov	d4, x0
               	ldr	q1, [sp, #0x100]
               	frecpe	v0.4s, v1.4s
               	str	q0, [sp, #0x30]
               	frsqrte	v0.4s, v1.4s
               	str	q0, [sp, #0x40]
               	ldr	q2, [sp, #0xf0]
               	frecps	v0.4s, v1.4s, v2.4s
               	str	q0, [sp, #0x50]
               	frsqrts	v0.4s, v1.4s, v2.4s
               	str	q0, [sp, #0x60]
               	frecpe	v0.2s, v8.2s
               	fmov	x0, d0
               	frsqrte	v0.2s, v8.2s
               	fmov	x1, d0
               	frecps	v0.2s, v8.2s, v10.2s
               	fmov	x2, d0
               	frsqrts	v0.2s, v8.2s, v10.2s
               	fmov	x3, d0
               	ldr	q0, [sp, #0xe0]
               	frecpe	v3.2d, v0.2d
               	str	q3, [sp, #0x70]
               	frsqrte	v3.2d, v0.2d
               	str	q3, [sp, #0x80]
               	ldr	q3, [sp, #0xd0]
               	frecps	v5.2d, v0.2d, v3.2d
               	str	q5, [sp, #0x90]
               	frsqrts	v5.2d, v0.2d, v3.2d
               	str	q5, [sp, #0xa0]
               	frecpe	d5, d9
               	fmov	x4, d5
               	frsqrte	d5, d9
               	fmov	x5, d5
               	frecps	d5, d9, d4
               	fmov	x6, d5
               	frsqrts	d4, d9, d4
               	fmov	x7, d4
               	adrp	x9, <page>
               	ldr	x8, [x9, #0x10]
               	eor	x8, x8, x8, lsl #13
               	eor	x8, x8, x8, lsr #7
               	eor	x8, x8, x8, lsl #17
               	fmov	s4, w8
               	eor	x8, x8, x8, lsl #13
               	eor	x8, x8, x8, lsr #7
               	eor	x8, x8, x8, lsl #17
               	mov	v4.s[1], w8
               	eor	x8, x8, x8, lsl #13
               	eor	x8, x8, x8, lsr #7
               	eor	x8, x8, x8, lsl #17
               	mov	v4.s[2], w8
               	eor	x8, x8, x8, lsl #13
               	eor	x8, x8, x8, lsr #7
               	eor	x8, x8, x8, lsl #17
               	str	x8, [x9, #0x10]
               	mov	v4.s[3], w8
               	urecpe	v4.4s, v4.4s
               	str	q4, [sp, #0xb0]
               	ldr	x8, [x9, #0x10]
               	eor	x8, x8, x8, lsl #13
               	eor	x8, x8, x8, lsr #7
               	eor	x8, x8, x8, lsl #17
               	fmov	s4, w8
               	eor	x8, x8, x8, lsl #13
               	eor	x8, x8, x8, lsr #7
               	eor	x8, x8, x8, lsl #17
               	mov	v4.s[1], w8
               	eor	x8, x8, x8, lsl #13
               	eor	x8, x8, x8, lsr #7
               	eor	x8, x8, x8, lsl #17
               	mov	v4.s[2], w8
               	eor	x8, x8, x8, lsl #13
               	eor	x8, x8, x8, lsr #7
               	eor	x8, x8, x8, lsl #17
               	str	x8, [x9, #0x10]
               	mov	v4.s[3], w8
               	ursqrte	v4.4s, v4.4s
               	str	q4, [sp, #0xc0]
               	ldr	x8, [x9, #0x10]
               	eor	x8, x8, x8, lsl #13
               	eor	x8, x8, x8, lsr #7
               	eor	x8, x8, x8, lsl #17
               	fmov	s4, w8
               	eor	x8, x8, x8, lsl #13
               	eor	x8, x8, x8, lsr #7
               	eor	x10, x8, x8, lsl #17
               	mov	v4.s[1], w10
               	urecpe	v4.2s, v4.2s
               	fmov	x8, d4
               	eor	x10, x10, x10, lsl #13
               	eor	x10, x10, x10, lsr #7
               	eor	x10, x10, x10, lsl #17
               	fmov	s4, w10
               	eor	x10, x10, x10, lsl #13
               	eor	x10, x10, x10, lsr #7
               	eor	x10, x10, x10, lsl #17
               	str	x10, [x9, #0x10]
               	mov	v4.s[1], w10
               	ursqrte	v4.2s, v4.2s
               	fmov	x9, d4
               	fmov	s4, s1
               	fmov	s4, s4
               	frecpe	v4.2s, v4.2s
               	str	s4, [sp, #0x118]
               	mov	s1, v1.s[1]
               	mov	s2, v2.s[1]
               	fmov	s1, s1
               	fmov	s2, s2
               	frsqrts	v1.2s, v1.2s, v2.2s
               	str	s1, [sp, #0x120]
               	fmov	d1, d0
               	frsqrte	d1, d1
               	str	d1, [sp, #0x128]
               	mov	d0, v0.d[1]
               	mov	d1, v3.d[1]
               	frecps	d0, d0, d1
               	str	d0, [sp, #0x130]
               	adrp	x10, <page>
               	ldr	x11, [x10, #0x18]
               	ldrb	w12, [sp, #0x30]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x31]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x32]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x33]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x34]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x35]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x36]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x37]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x38]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x39]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x3a]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x3b]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x3c]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x3d]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x3e]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x3f]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x40]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x41]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x42]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x43]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x44]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x45]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x46]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x47]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x48]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x49]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x4a]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x4b]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x4c]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x4d]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x4e]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x4f]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x50]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x51]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x52]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x53]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x54]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x55]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x56]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x57]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x58]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x59]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x5a]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x5b]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x5c]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x5d]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x5e]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x5f]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x60]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x61]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x62]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x63]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x64]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x65]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x66]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x67]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x68]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x69]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x6a]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x6b]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x6c]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x6d]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x6e]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ldrb	w12, [sp, #0x6f]
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	and	x12, x0, #0xff
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ubfx	x12, x0, #8, #8
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ubfx	x12, x0, #16, #8
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ubfx	x12, x0, #24, #8
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ubfx	x12, x0, #32, #8
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ubfx	x12, x0, #40, #8
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	ubfx	x12, x0, #48, #8
               	eor	x11, x11, x12
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x11, x11, x17
               	eor	x0, x11, x0, lsr #56
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	and	x11, x1, #0xff
               	eor	x0, x0, x11
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x11, x1, #8, #8
               	eor	x0, x0, x11
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x11, x1, #16, #8
               	eor	x0, x0, x11
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x11, x1, #24, #8
               	eor	x0, x0, x11
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x11, x1, #32, #8
               	eor	x0, x0, x11
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x11, x1, #40, #8
               	eor	x0, x0, x11
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x11, x1, #48, #8
               	eor	x0, x0, x11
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
               	ldrb	w1, [sp, #0x90]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x91]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x92]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x93]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x94]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x95]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x96]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x97]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x98]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x99]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x9a]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x9b]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x9c]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x9d]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x9e]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x9f]
               	eor	x0, x0, x1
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
               	and	x1, x6, #0xff
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x6, #8, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x6, #16, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x6, #24, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x6, #32, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x6, #40, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x6, #48, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	eor	x0, x0, x6, lsr #56
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	and	x1, x7, #0xff
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x7, #8, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x7, #16, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x7, #24, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x7, #32, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x7, #40, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x7, #48, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	eor	x0, x0, x7, lsr #56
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
               	and	x1, x8, #0xff
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x8, #8, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x8, #16, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x8, #24, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x8, #32, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x8, #40, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x8, #48, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	eor	x0, x0, x8, lsr #56
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	and	x1, x9, #0xff
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x9, #8, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x9, #16, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x9, #24, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x9, #32, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x9, #40, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ubfx	x1, x9, #48, #8
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	eor	x0, x0, x9, lsr #56
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x118]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x119]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x11a]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x11b]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x120]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x121]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x122]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x123]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x128]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x129]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x12a]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x12b]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x12c]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x12d]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x12e]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x12f]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x130]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x131]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x132]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x133]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x134]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x135]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x136]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	ldrb	w1, [sp, #0x137]
               	eor	x0, x0, x1
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x10, #0x18]
               	add	x21, x21, #0x1
               	cmp	w21, #0x7d0
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	mov	x17, #0x414c            // =16716
               	movk	x17, #0xd123, lsl #16
               	movk	x17, #0x18ff, lsl #32
               	movk	x17, #0x6ebc, lsl #48
               	cmp	x0, x17
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, eq
               	ldp	x29, x30, [sp, #0x160]
               	ldp	x20, x21, [sp, #0x20]
               	ldr	d10, [sp, #0x10]
               	ldp	d8, d9, [sp], #0x170
               	ret
