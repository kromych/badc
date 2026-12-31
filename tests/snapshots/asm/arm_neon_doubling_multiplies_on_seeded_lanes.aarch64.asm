
arm_neon_doubling_multiplies_on_seeded_lanes.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x1a0
               	mov	x12, #0x0               // =0
               	mov	x0, #0x1b3              // =435
               	movk	x0, #0x100, lsl #32
               	adrp	x4, <page>
               	b	<addr>
               	mov	v23.16b, v4.16b
               	mov	v23.d[1], x1
               	fmov	d4, d1
               	fmov	d5, d2
               	fmov	d21, d19
               	fmov	d6, d0
               	fmov	d7, d3
               	fmov	d22, d20
               	sqdmulh	v24.8h, v1.8h, v2.8h
               	str	q24, [sp]
               	sqrdmulh	v24.8h, v1.8h, v2.8h
               	str	q24, [sp, #0x10]
               	mov	v24.16b, v19.16b
               	sqrdmlah	v24.8h, v1.8h, v2.8h
               	str	q24, [sp, #0x20]
               	mov	v24.16b, v19.16b
               	sqrdmlsh	v24.8h, v1.8h, v2.8h
               	str	q24, [sp, #0x30]
               	sqdmulh	v24.4h, v4.4h, v5.4h
               	fmov	x2, d24
               	sqrdmulh	v24.4h, v4.4h, v5.4h
               	fmov	x3, d24
               	mov	v24.16b, v21.16b
               	sqrdmlah	v24.4h, v4.4h, v5.4h
               	fmov	x5, d24
               	sqrdmlsh	v21.4h, v4.4h, v5.4h
               	fmov	x6, d21
               	sqdmulh	v21.4s, v0.4s, v3.4s
               	str	q21, [sp, #0x40]
               	sqrdmulh	v21.4s, v0.4s, v3.4s
               	str	q21, [sp, #0x50]
               	mov	v21.16b, v20.16b
               	sqrdmlah	v21.4s, v0.4s, v3.4s
               	str	q21, [sp, #0x60]
               	sqrdmlsh	v20.4s, v0.4s, v3.4s
               	str	q20, [sp, #0x70]
               	sqdmulh	v20.2s, v6.2s, v7.2s
               	fmov	x7, d20
               	sqrdmulh	v20.2s, v6.2s, v7.2s
               	fmov	x8, d20
               	mov	v20.16b, v22.16b
               	sqrdmlah	v20.2s, v6.2s, v7.2s
               	fmov	x9, d20
               	sqrdmlsh	v22.2s, v6.2s, v7.2s
               	fmov	x10, d22
               	sqdmull	v20.4s, v4.4h, v5.4h
               	str	q20, [sp, #0x80]
               	sqdmull2	v20.4s, v1.8h, v2.8h
               	str	q20, [sp, #0x90]
               	mov	v20.16b, v0.16b
               	sqdmlal	v20.4s, v4.4h, v5.4h
               	str	q20, [sp, #0xa0]
               	mov	v4.16b, v0.16b
               	sqdmlsl2	v4.4s, v1.8h, v2.8h
               	str	q4, [sp, #0xb0]
               	sqdmull	v4.2d, v6.2s, v7.2s
               	str	q4, [sp, #0xc0]
               	sqdmull2	v4.2d, v0.4s, v3.4s
               	str	q4, [sp, #0xd0]
               	mov	v4.16b, v23.16b
               	sqdmlal2	v4.2d, v0.4s, v3.4s
               	str	q4, [sp, #0xe0]
               	sqdmlsl	v23.2d, v6.2s, v7.2s
               	str	q23, [sp, #0xf0]
               	smov	x13, v1.h[0]
               	smov	x14, v2.h[0]
               	mov	x1, #0x0                // =0
               	fmov	d4, x1
               	mov	v4.h[0], w13
               	fmov	d5, x1
               	mov	v5.h[0], w14
               	sqdmulh	v4.4h, v4.4h, v5.4h
               	smov	x13, v4.h[0]
               	strh	w13, [sp, #0x168]
               	smov	x13, v19.h[1]
               	smov	x14, v1.h[1]
               	smov	x15, v2.h[1]
               	fmov	d4, x1
               	mov	v4.h[0], w13
               	fmov	d5, x1
               	mov	v5.h[0], w14
               	fmov	d6, x1
               	mov	v6.h[0], w15
               	sqrdmlah	v4.4h, v5.4h, v6.4h
               	smov	x13, v4.h[0]
               	strh	w13, [sp, #0x170]
               	smov	x13, v0.s[0]
               	smov	x14, v3.s[0]
               	fmov	s4, w13
               	fmov	s5, w14
               	sqrdmulh	v4.2s, v4.2s, v5.2s
               	smov	x13, v4.s[0]
               	str	w13, [sp, #0x178]
               	smov	x13, v1.h[2]
               	smov	x14, v2.h[2]
               	fmov	d4, x1
               	mov	v4.h[0], w13
               	fmov	d5, x1
               	mov	v5.h[0], w14
               	sqdmull	v4.4s, v4.4h, v5.4h
               	smov	x13, v4.s[0]
               	str	w13, [sp, #0x180]
               	smov	x13, v0.s[1]
               	smov	x14, v1.h[3]
               	smov	x15, v2.h[3]
               	fmov	s1, w13
               	fmov	d2, x1
               	mov	v2.h[0], w14
               	fmov	d4, x1
               	mov	v4.h[0], w15
               	sqdmlsl	v1.4s, v2.4h, v4.4h
               	smov	x13, v1.s[0]
               	str	w13, [sp, #0x188]
               	smov	x13, v0.s[2]
               	smov	x14, v3.s[2]
               	fmov	s1, w13
               	fmov	s2, w14
               	sqdmull	v1.2d, v1.2s, v2.2s
               	mov	x13, v1.d[0]
               	str	x13, [sp, #0x190]
               	smov	x13, v0.s[3]
               	smov	x14, v3.s[3]
               	fmov	d0, x11
               	fmov	s1, w13
               	fmov	s2, w14
               	sqdmlal	v0.2d, v1.2s, v2.2s
               	mov	x1, v0.d[0]
               	str	x1, [sp, #0x198]
               	adrp	x1, <page>
               	ldr	x11, [x1, #0x18]
               	ldrb	w13, [sp]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x1]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x2]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x3]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x4]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x5]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x6]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x7]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x8]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x9]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0xa]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0xb]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0xc]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0xd]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0xe]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0xf]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x10]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x11]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x12]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x13]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x14]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x15]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x16]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x17]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x18]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x19]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x1a]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x1b]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x1c]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x1d]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x1e]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x1f]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x20]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x21]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x22]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x23]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x24]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x25]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x26]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x27]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x28]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x29]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x2a]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x2b]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x2c]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x2d]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x2e]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x2f]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x30]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x31]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x32]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x33]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x34]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x35]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x36]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x37]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x38]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x39]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x3a]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x3b]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x3c]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x3d]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x3e]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ldrb	w13, [sp, #0x3f]
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	and	x13, x2, #0xff
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ubfx	x13, x2, #8, #8
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ubfx	x13, x2, #16, #8
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ubfx	x13, x2, #24, #8
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ubfx	x13, x2, #32, #8
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ubfx	x13, x2, #40, #8
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	ubfx	x13, x2, #48, #8
               	eor	x11, x11, x13
               	mul	x11, x11, x0
               	eor	x2, x11, x2, lsr #56
               	mul	x2, x2, x0
               	and	x11, x3, #0xff
               	eor	x2, x2, x11
               	mul	x2, x2, x0
               	ubfx	x11, x3, #8, #8
               	eor	x2, x2, x11
               	mul	x2, x2, x0
               	ubfx	x11, x3, #16, #8
               	eor	x2, x2, x11
               	mul	x2, x2, x0
               	ubfx	x11, x3, #24, #8
               	eor	x2, x2, x11
               	mul	x2, x2, x0
               	ubfx	x11, x3, #32, #8
               	eor	x2, x2, x11
               	mul	x2, x2, x0
               	ubfx	x11, x3, #40, #8
               	eor	x2, x2, x11
               	mul	x2, x2, x0
               	ubfx	x11, x3, #48, #8
               	eor	x2, x2, x11
               	mul	x2, x2, x0
               	eor	x2, x2, x3, lsr #56
               	mul	x2, x2, x0
               	and	x3, x5, #0xff
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x5, #8, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x5, #16, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x5, #24, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x5, #32, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x5, #40, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x5, #48, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	eor	x2, x2, x5, lsr #56
               	mul	x2, x2, x0
               	and	x3, x6, #0xff
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x6, #8, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x6, #16, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x6, #24, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x6, #32, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x6, #40, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x6, #48, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	eor	x2, x2, x6, lsr #56
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x40]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x41]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x42]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x43]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x44]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x45]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x46]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x47]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x48]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x49]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x4a]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x4b]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x4c]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x4d]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x4e]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x4f]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x50]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x51]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x52]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x53]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x54]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x55]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x56]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x57]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x58]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x59]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x5a]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x5b]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x5c]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x5d]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x5e]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x5f]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x60]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x61]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x62]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x63]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x64]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x65]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x66]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x67]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x68]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x69]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x6a]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x6b]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x6c]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x6d]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x6e]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x6f]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x70]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x71]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x72]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x73]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x74]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x75]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x76]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x77]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x78]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x79]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x7a]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x7b]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x7c]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x7d]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x7e]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x7f]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	and	x3, x7, #0xff
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x7, #8, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x7, #16, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x7, #24, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x7, #32, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x7, #40, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x7, #48, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	eor	x2, x2, x7, lsr #56
               	mul	x2, x2, x0
               	and	x3, x8, #0xff
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x8, #8, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x8, #16, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x8, #24, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x8, #32, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x8, #40, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x8, #48, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	eor	x2, x2, x8, lsr #56
               	mul	x2, x2, x0
               	and	x3, x9, #0xff
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x9, #8, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x9, #16, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x9, #24, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x9, #32, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x9, #40, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x9, #48, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	eor	x2, x2, x9, lsr #56
               	mul	x2, x2, x0
               	and	x3, x10, #0xff
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x10, #8, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x10, #16, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x10, #24, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x10, #32, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x10, #40, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ubfx	x3, x10, #48, #8
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	eor	x2, x2, x10, lsr #56
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x80]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x81]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x82]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x83]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x84]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x85]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x86]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x87]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x88]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x89]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x8a]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x8b]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x8c]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x8d]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x8e]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x8f]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x90]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x91]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x92]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x93]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x94]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x95]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x96]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x97]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x98]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x99]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x9a]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x9b]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x9c]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x9d]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x9e]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x9f]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xa0]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xa1]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xa2]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xa3]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xa4]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xa5]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xa6]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xa7]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xa8]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xa9]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xaa]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xab]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xac]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xad]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xae]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xaf]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xb0]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xb1]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xb2]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xb3]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xb4]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xb5]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xb6]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xb7]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xb8]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xb9]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xba]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xbb]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xbc]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xbd]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xbe]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xbf]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xc0]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xc1]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xc2]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xc3]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xc4]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xc5]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xc6]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xc7]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xc8]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xc9]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xca]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xcb]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xcc]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xcd]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xce]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xcf]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xd0]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xd1]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xd2]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xd3]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xd4]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xd5]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xd6]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xd7]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xd8]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xd9]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xda]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xdb]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xdc]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xdd]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xde]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xdf]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xe0]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xe1]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xe2]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xe3]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xe4]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xe5]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xe6]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xe7]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xe8]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xe9]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xea]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xeb]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xec]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xed]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xee]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xef]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xf0]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xf1]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xf2]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xf3]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xf4]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xf5]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xf6]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xf7]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xf8]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xf9]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xfa]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xfb]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xfc]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xfd]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xfe]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0xff]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x168]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x169]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x170]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x171]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x178]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x179]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x17a]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x17b]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x180]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x181]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x182]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x183]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x188]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x189]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x18a]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x18b]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x190]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x191]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x192]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x193]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x194]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x195]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x196]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x197]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x198]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x199]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x19a]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x19b]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x19c]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x19d]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x19e]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	ldrb	w3, [sp, #0x19f]
               	eor	x2, x2, x3
               	mul	x2, x2, x0
               	str	x2, [x1, #0x18]
               	add	x12, x12, #0x1
               	cmp	w12, #0x3e8
               	b.ge	<addr>
               	mov	x2, #0x0                // =0
               	cmp	w2, #0x8
               	b.ge	<addr>
               	b	<addr>
               	strh	w3, [x5, x2, lsl #1]
               	add	x2, x2, #0x1
               	cmp	w2, #0x8
               	b.lt	<addr>
               	str	x1, [x4, #0x10]
               	b	<addr>
               	ldr	x1, [x4, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	add	x5, sp, #0x100
               	and	x3, x1, #0x7
               	cbnz	x3, <addr>
               	mov	x3, #-0x8000            // =-32768
               	b	<addr>
               	lsr	x6, x1, #8
               	sxth	x6, w6
               	cmp	w3, #0x1
               	mov	x16, #0x7fff            // =32767
               	csel	x3, x16, x6, eq
               	b	<addr>
               	ldr	q1, [sp, #0x100]
               	mov	x2, #0x0                // =0
               	cmp	w2, #0x8
               	b.ge	<addr>
               	b	<addr>
               	strh	w3, [x5, x2, lsl #1]
               	add	x2, x2, #0x1
               	cmp	w2, #0x8
               	b.lt	<addr>
               	str	x1, [x4, #0x10]
               	b	<addr>
               	ldr	x1, [x4, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	add	x5, sp, #0x110
               	and	x3, x1, #0x7
               	cbnz	x3, <addr>
               	mov	x3, #-0x8000            // =-32768
               	b	<addr>
               	lsr	x6, x1, #8
               	sxth	x6, w6
               	cmp	w3, #0x1
               	mov	x16, #0x7fff            // =32767
               	csel	x3, x16, x6, eq
               	b	<addr>
               	ldr	q2, [sp, #0x110]
               	mov	x2, #0x0                // =0
               	cmp	w2, #0x8
               	b.ge	<addr>
               	b	<addr>
               	strh	w3, [x5, x2, lsl #1]
               	add	x2, x2, #0x1
               	cmp	w2, #0x8
               	b.lt	<addr>
               	str	x1, [x4, #0x10]
               	b	<addr>
               	ldr	x1, [x4, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	add	x5, sp, #0x120
               	and	x3, x1, #0x7
               	cbnz	x3, <addr>
               	mov	x3, #-0x8000            // =-32768
               	b	<addr>
               	lsr	x6, x1, #8
               	sxth	x6, w6
               	cmp	w3, #0x1
               	mov	x16, #0x7fff            // =32767
               	csel	x3, x16, x6, eq
               	b	<addr>
               	ldr	q19, [sp, #0x120]
               	mov	x2, #0x0                // =0
               	cmp	w2, #0x4
               	b.ge	<addr>
               	b	<addr>
               	str	w3, [x5, x2, lsl #2]
               	add	x2, x2, #0x1
               	cmp	w2, #0x4
               	b.lt	<addr>
               	str	x1, [x4, #0x10]
               	b	<addr>
               	ldr	x1, [x4, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	add	x5, sp, #0x130
               	and	x3, x1, #0x7
               	cbnz	x3, <addr>
               	mov	x3, #-0x80000000        // =-2147483648
               	b	<addr>
               	lsr	x6, x1, #16
               	cmp	w3, #0x1
               	mov	x16, #0x7fffffff        // =2147483647
               	csel	x3, x16, x6, eq
               	b	<addr>
               	ldr	q0, [sp, #0x130]
               	mov	x2, #0x0                // =0
               	cmp	w2, #0x4
               	b.ge	<addr>
               	b	<addr>
               	str	w3, [x5, x2, lsl #2]
               	add	x2, x2, #0x1
               	cmp	w2, #0x4
               	b.lt	<addr>
               	str	x1, [x4, #0x10]
               	b	<addr>
               	ldr	x1, [x4, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	add	x5, sp, #0x140
               	and	x3, x1, #0x7
               	cbnz	x3, <addr>
               	mov	x3, #-0x80000000        // =-2147483648
               	b	<addr>
               	lsr	x6, x1, #16
               	cmp	w3, #0x1
               	mov	x16, #0x7fffffff        // =2147483647
               	csel	x3, x16, x6, eq
               	b	<addr>
               	ldr	q3, [sp, #0x140]
               	mov	x2, #0x0                // =0
               	cmp	w2, #0x4
               	b.ge	<addr>
               	b	<addr>
               	str	w3, [x5, x2, lsl #2]
               	add	x2, x2, #0x1
               	cmp	w2, #0x4
               	b.lt	<addr>
               	str	x1, [x4, #0x10]
               	b	<addr>
               	ldr	x1, [x4, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	add	x5, sp, #0x150
               	and	x3, x1, #0x7
               	cbnz	x3, <addr>
               	mov	x3, #-0x80000000        // =-2147483648
               	b	<addr>
               	lsr	x6, x1, #16
               	cmp	w3, #0x1
               	mov	x16, #0x7fffffff        // =2147483647
               	csel	x3, x16, x6, eq
               	b	<addr>
               	ldr	q20, [sp, #0x150]
               	ldr	x1, [x4, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x4, #0x10]
               	and	x2, x1, #0x7
               	cbnz	x2, <addr>
               	mov	x11, #-0x8000000000000000 // =-9223372036854775808
               	fmov	d4, x11
               	ldr	x1, [x4, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x4, #0x10]
               	and	x2, x1, #0x7
               	cbnz	x2, <addr>
               	mov	x1, #-0x8000000000000000 // =-9223372036854775808
               	b	<addr>
               	cmp	w2, #0x1
               	b.ne	<addr>
               	mov	x1, #0x7fffffffffffffff // =9223372036854775807
               	b	<addr>
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x4, #0x10]
               	b	<addr>
               	cmp	w2, #0x1
               	b.ne	<addr>
               	mov	x11, #0x7fffffffffffffff // =9223372036854775807
               	b	<addr>
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x11, x1, x1, lsl #17
               	str	x11, [x4, #0x10]
               	b	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	mov	x17, #0x20e8            // =8424
               	movk	x17, #0xcdc, lsl #16
               	movk	x17, #0xdce2, lsl #32
               	movk	x17, #0xf4e1, lsl #48
               	cmp	x0, x17
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, eq
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
