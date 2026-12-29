
arm_neon_dot_products_on_seeded_lanes.aarch64:	file format elf64-littleaarch64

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

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x80
               	mov	x8, #0x0                // =0
               	mov	x0, #0x1b3              // =435
               	movk	x0, #0x100, lsl #32
               	adrp	x7, <page>
               	adrp	x9, <page>
               	add	x5, sp, #0x70
               	add	x6, sp, #0x60
               	mov	x2, #0x0                // =0
               	cmp	w2, #0x10
               	b.ge	<addr>
               	b	<addr>
               	strb	w3, [x6, x2]
               	add	x2, x2, #0x1
               	cmp	w2, #0x10
               	b.lt	<addr>
               	str	x1, [x7, #0x10]
               	b	<addr>
               	ldr	x1, [x7, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	and	x3, x1, #0x7
               	cbnz	x3, <addr>
               	mov	x3, #0x80               // =128
               	b	<addr>
               	ubfx	x4, x1, #8, #8
               	cmp	w3, #0x1
               	mov	x16, #0xff              // =255
               	csel	x3, x16, x4, eq
               	b	<addr>
               	ldr	q0, [sp, #0x60]
               	mov	x2, #0x0                // =0
               	cmp	w2, #0x10
               	b.ge	<addr>
               	b	<addr>
               	strb	w3, [x5, x2]
               	add	x2, x2, #0x1
               	cmp	w2, #0x10
               	b.lt	<addr>
               	str	x1, [x7, #0x10]
               	b	<addr>
               	ldr	x1, [x7, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	and	x3, x1, #0x7
               	cbnz	x3, <addr>
               	mov	x3, #0x80               // =128
               	b	<addr>
               	ubfx	x4, x1, #8, #8
               	cmp	w3, #0x1
               	mov	x16, #0xff              // =255
               	csel	x3, x16, x4, eq
               	b	<addr>
               	ldr	q1, [sp, #0x70]
               	ldr	x1, [x7, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	fmov	s2, w1
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	mov	v3.16b, v2.16b
               	mov	v3.s[1], w1
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	mov	v2.16b, v3.16b
               	mov	v2.s[2], w1
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x7, #0x10]
               	mov	v2.s[3], w1
               	mov	v4.16b, v2.16b
               	udot	v4.4s, v0.16b, v1.16b
               	str	q4, [sp]
               	fmov	d4, d3
               	fmov	d5, d0
               	mov	d6, v1.d[1]
               	udot	v4.2s, v5.8b, v6.8b
               	fmov	x1, d4
               	mov	v4.16b, v2.16b
               	sdot	v4.4s, v0.16b, v1.16b
               	str	q4, [sp, #0x10]
               	mov	d4, v2.d[1]
               	fmov	d5, d0
               	fmov	d6, d1
               	sdot	v4.2s, v5.8b, v6.8b
               	fmov	x2, d4
               	mov	v4.16b, v2.16b
               	udot	v4.4s, v0.16b, v1.4b[3]
               	str	q4, [sp, #0x20]
               	fmov	d4, d3
               	fmov	d5, d0
               	fmov	d6, d1
               	udot	v4.2s, v5.8b, v6.4b[1]
               	fmov	x3, d4
               	mov	d4, v1.d[1]
               	mov	v5.16b, v2.16b
               	sdot	v5.4s, v0.16b, v4.4b[0]
               	str	q5, [sp, #0x30]
               	mov	d4, v0.d[1]
               	sdot	v3.2s, v4.8b, v1.4b[2]
               	fmov	x4, d3
               	mov	v3.16b, v2.16b
               	udot	v3.4s, v0.16b, v1.4b[0]
               	str	q3, [sp, #0x40]
               	sdot	v2.4s, v0.16b, v1.4b[1]
               	str	q2, [sp, #0x50]
               	ldr	x10, [x9, #0x18]
               	ldrb	w11, [sp]
               	eor	x10, x10, x11
               	mul	x10, x10, x0
               	ldrb	w11, [sp, #0x1]
               	eor	x10, x10, x11
               	mul	x10, x10, x0
               	ldrb	w11, [sp, #0x2]
               	eor	x10, x10, x11
               	mul	x10, x10, x0
               	ldrb	w11, [sp, #0x3]
               	eor	x10, x10, x11
               	mul	x10, x10, x0
               	ldrb	w11, [sp, #0x4]
               	eor	x10, x10, x11
               	mul	x10, x10, x0
               	ldrb	w11, [sp, #0x5]
               	eor	x10, x10, x11
               	mul	x10, x10, x0
               	ldrb	w11, [sp, #0x6]
               	eor	x10, x10, x11
               	mul	x10, x10, x0
               	ldrb	w11, [sp, #0x7]
               	eor	x10, x10, x11
               	mul	x10, x10, x0
               	ldrb	w11, [sp, #0x8]
               	eor	x10, x10, x11
               	mul	x10, x10, x0
               	ldrb	w11, [sp, #0x9]
               	eor	x10, x10, x11
               	mul	x10, x10, x0
               	ldrb	w11, [sp, #0xa]
               	eor	x10, x10, x11
               	mul	x10, x10, x0
               	ldrb	w11, [sp, #0xb]
               	eor	x10, x10, x11
               	mul	x10, x10, x0
               	ldrb	w11, [sp, #0xc]
               	eor	x10, x10, x11
               	mul	x10, x10, x0
               	ldrb	w11, [sp, #0xd]
               	eor	x10, x10, x11
               	mul	x10, x10, x0
               	ldrb	w11, [sp, #0xe]
               	eor	x10, x10, x11
               	mul	x10, x10, x0
               	ldrb	w11, [sp, #0xf]
               	eor	x10, x10, x11
               	mul	x10, x10, x0
               	and	x11, x1, #0xff
               	eor	x10, x10, x11
               	mul	x10, x10, x0
               	ubfx	x11, x1, #8, #8
               	eor	x10, x10, x11
               	mul	x10, x10, x0
               	ubfx	x11, x1, #16, #8
               	eor	x10, x10, x11
               	mul	x10, x10, x0
               	ubfx	x11, x1, #24, #8
               	eor	x10, x10, x11
               	mul	x10, x10, x0
               	ubfx	x11, x1, #32, #8
               	eor	x10, x10, x11
               	mul	x10, x10, x0
               	ubfx	x11, x1, #40, #8
               	eor	x10, x10, x11
               	mul	x10, x10, x0
               	ubfx	x11, x1, #48, #8
               	eor	x10, x10, x11
               	mul	x10, x10, x0
               	eor	x1, x10, x1, lsr #56
               	mul	x1, x1, x0
               	ldrb	w10, [sp, #0x10]
               	eor	x1, x1, x10
               	mul	x1, x1, x0
               	ldrb	w10, [sp, #0x11]
               	eor	x1, x1, x10
               	mul	x1, x1, x0
               	ldrb	w10, [sp, #0x12]
               	eor	x1, x1, x10
               	mul	x1, x1, x0
               	ldrb	w10, [sp, #0x13]
               	eor	x1, x1, x10
               	mul	x1, x1, x0
               	ldrb	w10, [sp, #0x14]
               	eor	x1, x1, x10
               	mul	x1, x1, x0
               	ldrb	w10, [sp, #0x15]
               	eor	x1, x1, x10
               	mul	x1, x1, x0
               	ldrb	w10, [sp, #0x16]
               	eor	x1, x1, x10
               	mul	x1, x1, x0
               	ldrb	w10, [sp, #0x17]
               	eor	x1, x1, x10
               	mul	x1, x1, x0
               	ldrb	w10, [sp, #0x18]
               	eor	x1, x1, x10
               	mul	x1, x1, x0
               	ldrb	w10, [sp, #0x19]
               	eor	x1, x1, x10
               	mul	x1, x1, x0
               	ldrb	w10, [sp, #0x1a]
               	eor	x1, x1, x10
               	mul	x1, x1, x0
               	ldrb	w10, [sp, #0x1b]
               	eor	x1, x1, x10
               	mul	x1, x1, x0
               	ldrb	w10, [sp, #0x1c]
               	eor	x1, x1, x10
               	mul	x1, x1, x0
               	ldrb	w10, [sp, #0x1d]
               	eor	x1, x1, x10
               	mul	x1, x1, x0
               	ldrb	w10, [sp, #0x1e]
               	eor	x1, x1, x10
               	mul	x1, x1, x0
               	ldrb	w10, [sp, #0x1f]
               	eor	x1, x1, x10
               	mul	x1, x1, x0
               	and	x10, x2, #0xff
               	eor	x1, x1, x10
               	mul	x1, x1, x0
               	ubfx	x10, x2, #8, #8
               	eor	x1, x1, x10
               	mul	x1, x1, x0
               	ubfx	x10, x2, #16, #8
               	eor	x1, x1, x10
               	mul	x1, x1, x0
               	ubfx	x10, x2, #24, #8
               	eor	x1, x1, x10
               	mul	x1, x1, x0
               	ubfx	x10, x2, #32, #8
               	eor	x1, x1, x10
               	mul	x1, x1, x0
               	ubfx	x10, x2, #40, #8
               	eor	x1, x1, x10
               	mul	x1, x1, x0
               	ubfx	x10, x2, #48, #8
               	eor	x1, x1, x10
               	mul	x1, x1, x0
               	eor	x1, x1, x2, lsr #56
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x20]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x21]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x22]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x23]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x24]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x25]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x26]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x27]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x28]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x29]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x2a]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x2b]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x2c]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x2d]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x2e]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x2f]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	and	x2, x3, #0xff
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ubfx	x2, x3, #8, #8
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ubfx	x2, x3, #16, #8
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ubfx	x2, x3, #24, #8
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ubfx	x2, x3, #32, #8
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ubfx	x2, x3, #40, #8
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ubfx	x2, x3, #48, #8
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	eor	x1, x1, x3, lsr #56
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x30]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x31]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x32]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x33]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x34]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x35]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x36]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x37]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x38]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x39]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x3a]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x3b]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x3c]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x3d]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x3e]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x3f]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	and	x2, x4, #0xff
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ubfx	x2, x4, #8, #8
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ubfx	x2, x4, #16, #8
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ubfx	x2, x4, #24, #8
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ubfx	x2, x4, #32, #8
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ubfx	x2, x4, #40, #8
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ubfx	x2, x4, #48, #8
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	eor	x1, x1, x4, lsr #56
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x40]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x41]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x42]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x43]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x44]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x45]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x46]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x47]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x48]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x49]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x4a]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x4b]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x4c]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x4d]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x4e]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x4f]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x50]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x51]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x52]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x53]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x54]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x55]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x56]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x57]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x58]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x59]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x5a]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x5b]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x5c]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x5d]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x5e]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	ldrb	w2, [sp, #0x5f]
               	eor	x1, x1, x2
               	mul	x1, x1, x0
               	str	x1, [x9, #0x18]
               	add	x8, x8, #0x1
               	cmp	w8, #0x7d0
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	mov	x17, #0xc697            // =50839
               	movk	x17, #0xd8c9, lsl #16
               	movk	x17, #0xd59b, lsl #32
               	movk	x17, #0xa8a1, lsl #48
               	cmp	x0, x17
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, eq
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
