
arm_neon_doubling_multiplies_on_seeded_lanes.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x1f0
               	mov	x13, #0x0               // =0
               	mov	x1, #0x1b3              // =435
               	movk	x1, #0x100, lsl #32
               	adrp	x2, <page>
               	adrp	x0, <page>
               	add	x6, sp, #0x160
               	add	x7, sp, #0x150
               	add	x8, sp, #0x140
               	add	x9, sp, #0x130
               	add	x10, sp, #0x120
               	add	x11, sp, #0x110
               	mov	x3, #0x0                // =0
               	b	<addr>
               	strh	w4, [x12, x3, lsl #1]
               	add	x3, x3, #0x1
               	cmp	w3, #0x8
               	b.ge	<addr>
               	ldr	x4, [x2, #0x10]
               	eor	x4, x4, x4, lsl #13
               	eor	x4, x4, x4, lsr #7
               	eor	x4, x4, x4, lsl #17
               	str	x4, [x2, #0x10]
               	add	x12, sp, #0x100
               	and	x5, x4, #0x7
               	cbnz	w5, <addr>
               	mov	x4, #-0x8000            // =-32768
               	b	<addr>
               	lsr	x4, x4, #8
               	sxth	x4, w4
               	cmp	w5, #0x1
               	mov	x16, #0x7fff            // =32767
               	csel	x4, x16, x4, eq
               	b	<addr>
               	ldr	q1, [sp, #0x100]
               	mov	x3, #0x0                // =0
               	b	<addr>
               	strh	w4, [x11, x3, lsl #1]
               	add	x3, x3, #0x1
               	cmp	w3, #0x8
               	b.ge	<addr>
               	ldr	x4, [x2, #0x10]
               	eor	x4, x4, x4, lsl #13
               	eor	x4, x4, x4, lsr #7
               	eor	x4, x4, x4, lsl #17
               	str	x4, [x2, #0x10]
               	and	x5, x4, #0x7
               	cbnz	w5, <addr>
               	mov	x4, #-0x8000            // =-32768
               	b	<addr>
               	lsr	x4, x4, #8
               	sxth	x4, w4
               	cmp	w5, #0x1
               	mov	x16, #0x7fff            // =32767
               	csel	x4, x16, x4, eq
               	b	<addr>
               	ldr	q2, [sp, #0x110]
               	mov	x3, #0x0                // =0
               	b	<addr>
               	strh	w4, [x10, x3, lsl #1]
               	add	x3, x3, #0x1
               	cmp	w3, #0x8
               	b.ge	<addr>
               	ldr	x4, [x2, #0x10]
               	eor	x4, x4, x4, lsl #13
               	eor	x4, x4, x4, lsr #7
               	eor	x4, x4, x4, lsl #17
               	str	x4, [x2, #0x10]
               	and	x5, x4, #0x7
               	cbnz	w5, <addr>
               	mov	x4, #-0x8000            // =-32768
               	b	<addr>
               	lsr	x4, x4, #8
               	sxth	x4, w4
               	cmp	w5, #0x1
               	mov	x16, #0x7fff            // =32767
               	csel	x4, x16, x4, eq
               	b	<addr>
               	ldr	q19, [sp, #0x120]
               	mov	x3, #0x0                // =0
               	b	<addr>
               	str	w4, [x9, x3, lsl #2]
               	add	x3, x3, #0x1
               	cmp	w3, #0x4
               	b.ge	<addr>
               	ldr	x4, [x2, #0x10]
               	eor	x4, x4, x4, lsl #13
               	eor	x4, x4, x4, lsr #7
               	eor	x4, x4, x4, lsl #17
               	str	x4, [x2, #0x10]
               	and	x5, x4, #0x7
               	cbnz	w5, <addr>
               	mov	x4, #-0x80000000        // =-2147483648
               	b	<addr>
               	lsr	x4, x4, #16
               	cmp	w5, #0x1
               	mov	x16, #0x7fffffff        // =2147483647
               	csel	x4, x16, x4, eq
               	b	<addr>
               	ldr	q0, [sp, #0x130]
               	mov	x3, #0x0                // =0
               	b	<addr>
               	str	w4, [x8, x3, lsl #2]
               	add	x3, x3, #0x1
               	cmp	w3, #0x4
               	b.ge	<addr>
               	ldr	x4, [x2, #0x10]
               	eor	x4, x4, x4, lsl #13
               	eor	x4, x4, x4, lsr #7
               	eor	x4, x4, x4, lsl #17
               	str	x4, [x2, #0x10]
               	and	x5, x4, #0x7
               	cbnz	w5, <addr>
               	mov	x4, #-0x80000000        // =-2147483648
               	b	<addr>
               	lsr	x4, x4, #16
               	cmp	w5, #0x1
               	mov	x16, #0x7fffffff        // =2147483647
               	csel	x4, x16, x4, eq
               	b	<addr>
               	ldr	q3, [sp, #0x140]
               	mov	x3, #0x0                // =0
               	b	<addr>
               	str	w4, [x7, x3, lsl #2]
               	add	x3, x3, #0x1
               	cmp	w3, #0x4
               	b.ge	<addr>
               	ldr	x4, [x2, #0x10]
               	eor	x4, x4, x4, lsl #13
               	eor	x4, x4, x4, lsr #7
               	eor	x4, x4, x4, lsl #17
               	str	x4, [x2, #0x10]
               	and	x5, x4, #0x7
               	cbnz	w5, <addr>
               	mov	x4, #-0x80000000        // =-2147483648
               	b	<addr>
               	lsr	x4, x4, #16
               	cmp	w5, #0x1
               	mov	x16, #0x7fffffff        // =2147483647
               	csel	x4, x16, x4, eq
               	b	<addr>
               	ldr	q20, [sp, #0x150]
               	mov	x3, #0x0                // =0
               	b	<addr>
               	str	x4, [x6, x3, lsl #3]
               	add	x3, x3, #0x1
               	cmp	w3, #0x2
               	b.ge	<addr>
               	ldr	x4, [x2, #0x10]
               	eor	x4, x4, x4, lsl #13
               	eor	x4, x4, x4, lsr #7
               	eor	x4, x4, x4, lsl #17
               	str	x4, [x2, #0x10]
               	and	x5, x4, #0x7
               	cbnz	w5, <addr>
               	mov	x4, #-0x8000000000000000 // =-9223372036854775808
               	b	<addr>
               	cmp	w5, #0x1
               	b.ne	<addr>
               	mov	x4, #0x7fffffffffffffff // =9223372036854775807
               	b	<addr>
               	eor	x4, x4, x4, lsl #13
               	eor	x4, x4, x4, lsr #7
               	eor	x4, x4, x4, lsl #17
               	str	x4, [x2, #0x10]
               	b	<addr>
               	ldr	q21, [sp, #0x160]
               	fmov	d4, d1
               	fmov	d5, d2
               	fmov	d22, d19
               	fmov	d6, d0
               	fmov	d7, d3
               	fmov	d23, d20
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
               	str	d24, [sp, #0x178]
               	sqrdmulh	v24.4h, v4.4h, v5.4h
               	str	d24, [sp, #0x180]
               	mov	v24.16b, v22.16b
               	sqrdmlah	v24.4h, v4.4h, v5.4h
               	str	d24, [sp, #0x188]
               	sqrdmlsh	v22.4h, v4.4h, v5.4h
               	str	d22, [sp, #0x190]
               	sqdmulh	v22.4s, v0.4s, v3.4s
               	str	q22, [sp, #0x40]
               	sqrdmulh	v22.4s, v0.4s, v3.4s
               	str	q22, [sp, #0x50]
               	mov	v22.16b, v20.16b
               	sqrdmlah	v22.4s, v0.4s, v3.4s
               	str	q22, [sp, #0x60]
               	sqrdmlsh	v20.4s, v0.4s, v3.4s
               	str	q20, [sp, #0x70]
               	sqdmulh	v20.2s, v6.2s, v7.2s
               	str	d20, [sp, #0x198]
               	sqrdmulh	v20.2s, v6.2s, v7.2s
               	str	d20, [sp, #0x1a0]
               	mov	v20.16b, v23.16b
               	sqrdmlah	v20.2s, v6.2s, v7.2s
               	str	d20, [sp, #0x1a8]
               	sqrdmlsh	v23.2s, v6.2s, v7.2s
               	str	d23, [sp, #0x1b0]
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
               	mov	v4.16b, v21.16b
               	sqdmlal2	v4.2d, v0.4s, v3.4s
               	str	q4, [sp, #0xe0]
               	mov	v4.16b, v21.16b
               	sqdmlsl	v4.2d, v6.2s, v7.2s
               	str	q4, [sp, #0xf0]
               	smov	x3, v1.h[0]
               	smov	x4, v2.h[0]
               	sxth	x5, w3
               	sxth	x4, w4
               	mov	x3, #0x0                // =0
               	fmov	d4, x3
               	mov	v4.h[0], w5
               	fmov	d5, x3
               	mov	v5.h[0], w4
               	sqdmulh	v4.4h, v4.4h, v5.4h
               	smov	x4, v4.h[0]
               	sxth	x4, w4
               	strh	w4, [sp, #0x1b8]
               	smov	x4, v19.h[1]
               	smov	x5, v1.h[1]
               	smov	x12, v2.h[1]
               	sxth	x4, w4
               	sxth	x5, w5
               	sxth	x12, w12
               	fmov	d4, x3
               	mov	v4.h[0], w4
               	fmov	d5, x3
               	mov	v5.h[0], w5
               	fmov	d6, x3
               	mov	v6.h[0], w12
               	sqrdmlah	v4.4h, v5.4h, v6.4h
               	smov	x4, v4.h[0]
               	sxth	x4, w4
               	strh	w4, [sp, #0x1c0]
               	smov	x4, v0.s[0]
               	smov	x5, v3.s[0]
               	fmov	s4, w4
               	fmov	s5, w5
               	sqrdmulh	v4.2s, v4.2s, v5.2s
               	smov	x4, v4.s[0]
               	str	w4, [sp, #0x1c8]
               	smov	x4, v1.h[2]
               	smov	x5, v2.h[2]
               	sxth	x4, w4
               	sxth	x5, w5
               	fmov	d4, x3
               	mov	v4.h[0], w4
               	fmov	d5, x3
               	mov	v5.h[0], w5
               	sqdmull	v4.4s, v4.4h, v5.4h
               	smov	x4, v4.s[0]
               	str	w4, [sp, #0x1d0]
               	smov	x4, v0.s[1]
               	smov	x5, v1.h[3]
               	smov	x12, v2.h[3]
               	sxth	x5, w5
               	sxth	x12, w12
               	fmov	s1, w4
               	fmov	d2, x3
               	mov	v2.h[0], w5
               	fmov	d4, x3
               	mov	v4.h[0], w12
               	sqdmlsl	v1.4s, v2.4h, v4.4h
               	smov	x4, v1.s[0]
               	str	w4, [sp, #0x1d8]
               	smov	x4, v0.s[2]
               	smov	x5, v3.s[2]
               	fmov	s1, w4
               	fmov	s2, w5
               	sqdmull	v1.2d, v1.2s, v2.2s
               	mov	x3, v1.d[0]
               	str	x3, [sp, #0x1e0]
               	mov	x4, v21.d[0]
               	smov	x5, v0.s[3]
               	smov	x12, v3.s[3]
               	mov	x3, #0x0                // =0
               	fmov	d0, x4
               	fmov	s1, w5
               	fmov	s2, w12
               	sqdmlal	v0.2d, v1.2s, v2.2s
               	mov	x4, v0.d[0]
               	str	x4, [sp, #0x1e8]
               	mov	x12, sp
               	ldr	x4, [x0, #0x18]
               	ldrb	w5, [x12, x3]
               	eor	x4, x4, x5
               	mul	x4, x4, x1
               	str	x4, [x0, #0x18]
               	add	x3, x3, #0x1
               	cmp	w3, #0x10
               	b.lo	<addr>
               	add	x4, sp, #0x10
               	mov	x3, #0x0                // =0
               	ldr	x5, [x0, #0x18]
               	ldrb	w12, [x4, x3]
               	eor	x5, x5, x12
               	mul	x5, x5, x1
               	str	x5, [x0, #0x18]
               	add	x3, x3, #0x1
               	cmp	w3, #0x10
               	b.lo	<addr>
               	add	x4, sp, #0x20
               	mov	x3, #0x0                // =0
               	ldr	x5, [x0, #0x18]
               	ldrb	w12, [x4, x3]
               	eor	x5, x5, x12
               	mul	x5, x5, x1
               	str	x5, [x0, #0x18]
               	add	x3, x3, #0x1
               	cmp	w3, #0x10
               	b.lo	<addr>
               	add	x4, sp, #0x30
               	mov	x3, #0x0                // =0
               	ldr	x5, [x0, #0x18]
               	ldrb	w12, [x4, x3]
               	eor	x5, x5, x12
               	mul	x5, x5, x1
               	str	x5, [x0, #0x18]
               	add	x3, x3, #0x1
               	cmp	w3, #0x10
               	b.lo	<addr>
               	add	x4, sp, #0x178
               	mov	x3, #0x0                // =0
               	ldr	x5, [x0, #0x18]
               	ldrb	w12, [x4, x3]
               	eor	x5, x5, x12
               	mul	x5, x5, x1
               	str	x5, [x0, #0x18]
               	add	x3, x3, #0x1
               	cmp	w3, #0x8
               	b.lo	<addr>
               	add	x4, sp, #0x180
               	mov	x3, #0x0                // =0
               	ldr	x5, [x0, #0x18]
               	ldrb	w12, [x4, x3]
               	eor	x5, x5, x12
               	mul	x5, x5, x1
               	str	x5, [x0, #0x18]
               	add	x3, x3, #0x1
               	cmp	w3, #0x8
               	b.lo	<addr>
               	add	x4, sp, #0x188
               	mov	x3, #0x0                // =0
               	ldr	x5, [x0, #0x18]
               	ldrb	w12, [x4, x3]
               	eor	x5, x5, x12
               	mul	x5, x5, x1
               	str	x5, [x0, #0x18]
               	add	x3, x3, #0x1
               	cmp	w3, #0x8
               	b.lo	<addr>
               	add	x4, sp, #0x190
               	mov	x3, #0x0                // =0
               	ldr	x5, [x0, #0x18]
               	ldrb	w12, [x4, x3]
               	eor	x5, x5, x12
               	mul	x5, x5, x1
               	str	x5, [x0, #0x18]
               	add	x3, x3, #0x1
               	cmp	w3, #0x8
               	b.lo	<addr>
               	add	x4, sp, #0x40
               	mov	x3, #0x0                // =0
               	ldr	x5, [x0, #0x18]
               	ldrb	w12, [x4, x3]
               	eor	x5, x5, x12
               	mul	x5, x5, x1
               	str	x5, [x0, #0x18]
               	add	x3, x3, #0x1
               	cmp	w3, #0x10
               	b.lo	<addr>
               	add	x4, sp, #0x50
               	mov	x3, #0x0                // =0
               	ldr	x5, [x0, #0x18]
               	ldrb	w12, [x4, x3]
               	eor	x5, x5, x12
               	mul	x5, x5, x1
               	str	x5, [x0, #0x18]
               	add	x3, x3, #0x1
               	cmp	w3, #0x10
               	b.lo	<addr>
               	add	x4, sp, #0x60
               	mov	x3, #0x0                // =0
               	ldr	x5, [x0, #0x18]
               	ldrb	w12, [x4, x3]
               	eor	x5, x5, x12
               	mul	x5, x5, x1
               	str	x5, [x0, #0x18]
               	add	x3, x3, #0x1
               	cmp	w3, #0x10
               	b.lo	<addr>
               	add	x4, sp, #0x70
               	mov	x3, #0x0                // =0
               	ldr	x5, [x0, #0x18]
               	ldrb	w12, [x4, x3]
               	eor	x5, x5, x12
               	mul	x5, x5, x1
               	str	x5, [x0, #0x18]
               	add	x3, x3, #0x1
               	cmp	w3, #0x10
               	b.lo	<addr>
               	add	x4, sp, #0x198
               	mov	x3, #0x0                // =0
               	ldr	x5, [x0, #0x18]
               	ldrb	w12, [x4, x3]
               	eor	x5, x5, x12
               	mul	x5, x5, x1
               	str	x5, [x0, #0x18]
               	add	x3, x3, #0x1
               	cmp	w3, #0x8
               	b.lo	<addr>
               	add	x4, sp, #0x1a0
               	mov	x3, #0x0                // =0
               	ldr	x5, [x0, #0x18]
               	ldrb	w12, [x4, x3]
               	eor	x5, x5, x12
               	mul	x5, x5, x1
               	str	x5, [x0, #0x18]
               	add	x3, x3, #0x1
               	cmp	w3, #0x8
               	b.lo	<addr>
               	add	x4, sp, #0x1a8
               	mov	x3, #0x0                // =0
               	ldr	x5, [x0, #0x18]
               	ldrb	w12, [x4, x3]
               	eor	x5, x5, x12
               	mul	x5, x5, x1
               	str	x5, [x0, #0x18]
               	add	x3, x3, #0x1
               	cmp	w3, #0x8
               	b.lo	<addr>
               	add	x4, sp, #0x1b0
               	mov	x3, #0x0                // =0
               	ldr	x5, [x0, #0x18]
               	ldrb	w12, [x4, x3]
               	eor	x5, x5, x12
               	mul	x5, x5, x1
               	str	x5, [x0, #0x18]
               	add	x3, x3, #0x1
               	cmp	w3, #0x8
               	b.lo	<addr>
               	add	x4, sp, #0x80
               	mov	x3, #0x0                // =0
               	ldr	x5, [x0, #0x18]
               	ldrb	w12, [x4, x3]
               	eor	x5, x5, x12
               	mul	x5, x5, x1
               	str	x5, [x0, #0x18]
               	add	x3, x3, #0x1
               	cmp	w3, #0x10
               	b.lo	<addr>
               	add	x4, sp, #0x90
               	mov	x3, #0x0                // =0
               	ldr	x5, [x0, #0x18]
               	ldrb	w12, [x4, x3]
               	eor	x5, x5, x12
               	mul	x5, x5, x1
               	str	x5, [x0, #0x18]
               	add	x3, x3, #0x1
               	cmp	w3, #0x10
               	b.lo	<addr>
               	add	x4, sp, #0xa0
               	mov	x3, #0x0                // =0
               	ldr	x5, [x0, #0x18]
               	ldrb	w12, [x4, x3]
               	eor	x5, x5, x12
               	mul	x5, x5, x1
               	str	x5, [x0, #0x18]
               	add	x3, x3, #0x1
               	cmp	w3, #0x10
               	b.lo	<addr>
               	add	x4, sp, #0xb0
               	mov	x3, #0x0                // =0
               	ldr	x5, [x0, #0x18]
               	ldrb	w12, [x4, x3]
               	eor	x5, x5, x12
               	mul	x5, x5, x1
               	str	x5, [x0, #0x18]
               	add	x3, x3, #0x1
               	cmp	w3, #0x10
               	b.lo	<addr>
               	add	x4, sp, #0xc0
               	mov	x3, #0x0                // =0
               	ldr	x5, [x0, #0x18]
               	ldrb	w12, [x4, x3]
               	eor	x5, x5, x12
               	mul	x5, x5, x1
               	str	x5, [x0, #0x18]
               	add	x3, x3, #0x1
               	cmp	w3, #0x10
               	b.lo	<addr>
               	add	x4, sp, #0xd0
               	mov	x3, #0x0                // =0
               	ldr	x5, [x0, #0x18]
               	ldrb	w12, [x4, x3]
               	eor	x5, x5, x12
               	mul	x5, x5, x1
               	str	x5, [x0, #0x18]
               	add	x3, x3, #0x1
               	cmp	w3, #0x10
               	b.lo	<addr>
               	add	x4, sp, #0xe0
               	mov	x3, #0x0                // =0
               	ldr	x5, [x0, #0x18]
               	ldrb	w12, [x4, x3]
               	eor	x5, x5, x12
               	mul	x5, x5, x1
               	str	x5, [x0, #0x18]
               	add	x3, x3, #0x1
               	cmp	w3, #0x10
               	b.lo	<addr>
               	add	x4, sp, #0xf0
               	mov	x3, #0x0                // =0
               	ldr	x5, [x0, #0x18]
               	ldrb	w12, [x4, x3]
               	eor	x5, x5, x12
               	mul	x5, x5, x1
               	str	x5, [x0, #0x18]
               	add	x3, x3, #0x1
               	cmp	w3, #0x10
               	b.lo	<addr>
               	add	x4, sp, #0x1b8
               	mov	x3, #0x0                // =0
               	ldr	x5, [x0, #0x18]
               	ldrb	w12, [x4, x3]
               	eor	x5, x5, x12
               	mul	x5, x5, x1
               	str	x5, [x0, #0x18]
               	add	x3, x3, #0x1
               	cmp	w3, #0x2
               	b.lo	<addr>
               	add	x4, sp, #0x1c0
               	mov	x3, #0x0                // =0
               	ldr	x5, [x0, #0x18]
               	ldrb	w12, [x4, x3]
               	eor	x5, x5, x12
               	mul	x5, x5, x1
               	str	x5, [x0, #0x18]
               	add	x3, x3, #0x1
               	cmp	w3, #0x2
               	b.lo	<addr>
               	add	x4, sp, #0x1c8
               	mov	x3, #0x0                // =0
               	ldr	x5, [x0, #0x18]
               	ldrb	w12, [x4, x3]
               	eor	x5, x5, x12
               	mul	x5, x5, x1
               	str	x5, [x0, #0x18]
               	add	x3, x3, #0x1
               	cmp	w3, #0x4
               	b.lo	<addr>
               	add	x4, sp, #0x1d0
               	mov	x3, #0x0                // =0
               	ldr	x5, [x0, #0x18]
               	ldrb	w12, [x4, x3]
               	eor	x5, x5, x12
               	mul	x5, x5, x1
               	str	x5, [x0, #0x18]
               	add	x3, x3, #0x1
               	cmp	w3, #0x4
               	b.lo	<addr>
               	add	x4, sp, #0x1d8
               	mov	x3, #0x0                // =0
               	ldr	x5, [x0, #0x18]
               	ldrb	w12, [x4, x3]
               	eor	x5, x5, x12
               	mul	x5, x5, x1
               	str	x5, [x0, #0x18]
               	add	x3, x3, #0x1
               	cmp	w3, #0x4
               	b.lo	<addr>
               	add	x4, sp, #0x1e0
               	mov	x3, #0x0                // =0
               	ldr	x5, [x0, #0x18]
               	ldrb	w12, [x4, x3]
               	eor	x5, x5, x12
               	mul	x5, x5, x1
               	str	x5, [x0, #0x18]
               	add	x3, x3, #0x1
               	cmp	w3, #0x8
               	b.lo	<addr>
               	add	x4, sp, #0x1e8
               	mov	x3, #0x0                // =0
               	ldr	x5, [x0, #0x18]
               	ldrb	w12, [x4, x3]
               	eor	x5, x5, x12
               	mul	x5, x5, x1
               	str	x5, [x0, #0x18]
               	add	x3, x3, #0x1
               	cmp	w3, #0x8
               	b.lo	<addr>
               	add	x13, x13, #0x1
               	cmp	w13, #0x3e8
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	mov	x17, #0x20e8            // =8424
               	movk	x17, #0xcdc, lsl #16
               	movk	x17, #0xdce2, lsl #32
               	movk	x17, #0xf4e1, lsl #48
               	cmp	x0, x17
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, eq
               	add	sp, sp, #0x1f0
               	ldp	x29, x30, [sp], #0x10
               	ret
