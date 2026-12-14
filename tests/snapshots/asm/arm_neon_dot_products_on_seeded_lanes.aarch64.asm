
arm_neon_dot_products_on_seeded_lanes.aarch64:	file format elf64-littleaarch64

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

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xa0
               	mov	x13, #0x0               // =0
               	mov	x1, #0x1b3              // =435
               	movk	x1, #0x100, lsl #32
               	adrp	x12, <page>
               	adrp	x0, <page>
               	add	x9, sp, #0x70
               	add	x10, sp, #0x60
               	add	x5, sp, #0x50
               	add	x6, sp, #0x40
               	add	x7, sp, #0x30
               	add	x11, sp, #0x20
               	mov	x3, #0x0                // =0
               	cmp	w3, #0x10
               	b.ge	<addr>
               	b	<addr>
               	strb	w4, [x10, x3]
               	add	x3, x3, #0x1
               	cmp	w3, #0x10
               	b.lt	<addr>
               	str	x2, [x12, #0x10]
               	b	<addr>
               	ldr	x2, [x12, #0x10]
               	eor	x2, x2, x2, lsl #13
               	eor	x2, x2, x2, lsr #7
               	eor	x2, x2, x2, lsl #17
               	and	x4, x2, #0x7
               	cbnz	x4, <addr>
               	mov	x4, #0x80               // =128
               	b	<addr>
               	ubfx	x8, x2, #8, #8
               	cmp	w4, #0x1
               	mov	x16, #0xff              // =255
               	csel	x4, x16, x8, eq
               	b	<addr>
               	ldr	q0, [sp, #0x60]
               	mov	x3, #0x0                // =0
               	cmp	w3, #0x10
               	b.ge	<addr>
               	b	<addr>
               	strb	w4, [x9, x3]
               	add	x3, x3, #0x1
               	cmp	w3, #0x10
               	b.lt	<addr>
               	str	x2, [x12, #0x10]
               	b	<addr>
               	ldr	x2, [x12, #0x10]
               	eor	x2, x2, x2, lsl #13
               	eor	x2, x2, x2, lsr #7
               	eor	x2, x2, x2, lsl #17
               	and	x4, x2, #0x7
               	cbnz	x4, <addr>
               	mov	x4, #0x80               // =128
               	b	<addr>
               	ubfx	x8, x2, #8, #8
               	cmp	w4, #0x1
               	mov	x16, #0xff              // =255
               	csel	x4, x16, x8, eq
               	b	<addr>
               	ldr	q1, [sp, #0x70]
               	ldr	x2, [x12, #0x10]
               	eor	x2, x2, x2, lsl #13
               	eor	x2, x2, x2, lsr #7
               	eor	x2, x2, x2, lsl #17
               	fmov	s2, w2
               	eor	x2, x2, x2, lsl #13
               	eor	x2, x2, x2, lsr #7
               	eor	x2, x2, x2, lsl #17
               	mov	v3.16b, v2.16b
               	mov	v3.s[1], w2
               	eor	x2, x2, x2, lsl #13
               	eor	x2, x2, x2, lsr #7
               	eor	x2, x2, x2, lsl #17
               	mov	v2.16b, v3.16b
               	mov	v2.s[2], w2
               	eor	x2, x2, x2, lsl #13
               	eor	x2, x2, x2, lsr #7
               	eor	x2, x2, x2, lsl #17
               	str	x2, [x12, #0x10]
               	mov	v2.s[3], w2
               	mov	v4.16b, v2.16b
               	udot	v4.4s, v0.16b, v1.16b
               	str	q4, [sp]
               	fmov	d4, d3
               	fmov	d5, d0
               	mov	d6, v1.d[1]
               	udot	v4.2s, v5.8b, v6.8b
               	str	d4, [sp, #0x80]
               	mov	v4.16b, v2.16b
               	sdot	v4.4s, v0.16b, v1.16b
               	str	q4, [sp, #0x10]
               	mov	d4, v2.d[1]
               	fmov	d5, d0
               	fmov	d6, d1
               	sdot	v4.2s, v5.8b, v6.8b
               	str	d4, [sp, #0x88]
               	mov	v4.16b, v2.16b
               	udot	v4.4s, v0.16b, v1.4b[3]
               	str	q4, [sp, #0x20]
               	fmov	d4, d3
               	fmov	d5, d0
               	fmov	d6, d1
               	udot	v4.2s, v5.8b, v6.4b[1]
               	str	d4, [sp, #0x90]
               	mov	d4, v1.d[1]
               	mov	v5.16b, v2.16b
               	sdot	v5.4s, v0.16b, v4.4b[0]
               	str	q5, [sp, #0x30]
               	mov	d4, v0.d[1]
               	sdot	v3.2s, v4.8b, v1.4b[2]
               	str	d3, [sp, #0x98]
               	mov	v3.16b, v2.16b
               	udot	v3.4s, v0.16b, v1.4b[0]
               	str	q3, [sp, #0x40]
               	sdot	v2.4s, v0.16b, v1.4b[1]
               	str	q2, [sp, #0x50]
               	mov	x4, sp
               	mov	x2, #0x0                // =0
               	cmp	w2, #0x10
               	b.hs	<addr>
               	ldr	x3, [x0, #0x18]
               	ldrb	w8, [x4, x2]
               	eor	x3, x3, x8
               	mul	x3, x3, x1
               	add	x2, x2, #0x1
               	cmp	w2, #0x10
               	b.lo	<addr>
               	str	x3, [x0, #0x18]
               	add	x4, sp, #0x80
               	mov	x2, #0x0                // =0
               	cmp	w2, #0x8
               	b.hs	<addr>
               	ldr	x3, [x0, #0x18]
               	ldrb	w8, [x4, x2]
               	eor	x3, x3, x8
               	mul	x3, x3, x1
               	add	x2, x2, #0x1
               	cmp	w2, #0x8
               	b.lo	<addr>
               	str	x3, [x0, #0x18]
               	add	x4, sp, #0x10
               	mov	x2, #0x0                // =0
               	cmp	w2, #0x10
               	b.hs	<addr>
               	ldr	x3, [x0, #0x18]
               	ldrb	w8, [x4, x2]
               	eor	x3, x3, x8
               	mul	x3, x3, x1
               	add	x2, x2, #0x1
               	cmp	w2, #0x10
               	b.lo	<addr>
               	str	x3, [x0, #0x18]
               	add	x4, sp, #0x88
               	mov	x2, #0x0                // =0
               	cmp	w2, #0x8
               	b.hs	<addr>
               	ldr	x3, [x0, #0x18]
               	ldrb	w8, [x4, x2]
               	eor	x3, x3, x8
               	mul	x3, x3, x1
               	add	x2, x2, #0x1
               	cmp	w2, #0x8
               	b.lo	<addr>
               	str	x3, [x0, #0x18]
               	mov	x2, #0x0                // =0
               	cmp	w2, #0x10
               	b.hs	<addr>
               	ldr	x3, [x0, #0x18]
               	ldrb	w4, [x11, x2]
               	eor	x3, x3, x4
               	mul	x3, x3, x1
               	add	x2, x2, #0x1
               	cmp	w2, #0x10
               	b.lo	<addr>
               	str	x3, [x0, #0x18]
               	add	x4, sp, #0x90
               	mov	x2, #0x0                // =0
               	cmp	w2, #0x8
               	b.hs	<addr>
               	ldr	x3, [x0, #0x18]
               	ldrb	w8, [x4, x2]
               	eor	x3, x3, x8
               	mul	x3, x3, x1
               	add	x2, x2, #0x1
               	cmp	w2, #0x8
               	b.lo	<addr>
               	str	x3, [x0, #0x18]
               	mov	x2, #0x0                // =0
               	ldr	x3, [x0, #0x18]
               	ldrb	w4, [x7, x2]
               	eor	x3, x3, x4
               	mul	x3, x3, x1
               	str	x3, [x0, #0x18]
               	add	x2, x2, #0x1
               	cmp	w2, #0x10
               	b.lo	<addr>
               	add	x3, sp, #0x98
               	mov	x2, #0x0                // =0
               	ldr	x4, [x0, #0x18]
               	ldrb	w8, [x3, x2]
               	eor	x4, x4, x8
               	mul	x4, x4, x1
               	str	x4, [x0, #0x18]
               	add	x2, x2, #0x1
               	cmp	w2, #0x8
               	b.lo	<addr>
               	mov	x2, #0x0                // =0
               	ldr	x3, [x0, #0x18]
               	ldrb	w4, [x6, x2]
               	eor	x3, x3, x4
               	mul	x3, x3, x1
               	str	x3, [x0, #0x18]
               	add	x2, x2, #0x1
               	cmp	w2, #0x10
               	b.lo	<addr>
               	mov	x2, #0x0                // =0
               	ldr	x3, [x0, #0x18]
               	ldrb	w4, [x5, x2]
               	eor	x3, x3, x4
               	mul	x3, x3, x1
               	str	x3, [x0, #0x18]
               	add	x2, x2, #0x1
               	cmp	w2, #0x10
               	b.lo	<addr>
               	add	x13, x13, #0x1
               	cmp	w13, #0x7d0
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
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
