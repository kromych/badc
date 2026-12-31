
arm_neon_aes_pmull.aarch64:	file format elf64-littleaarch64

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

<sbox>:
               	and	x6, x0, #0xff
               	cbnz	w6, <addr>
               	mov	x5, #0x0                // =0
               	and	x0, x5, #0x1
               	ubfx	x1, x5, #4, #1
               	eor	x8, x0, x1
               	ubfx	x2, x5, #5, #1
               	eor	x4, x8, x2
               	ubfx	x3, x5, #6, #1
               	eor	x6, x4, x3
               	lsr	x4, x5, #7
               	eor	x6, x6, x4
               	eor	x7, x6, #0x1
               	ubfx	x6, x5, #1, #1
               	eor	x9, x6, x2
               	eor	x10, x9, x3
               	eor	x10, x10, x4
               	eor	x10, x10, x0
               	eor	x10, x10, #0x1
               	orr	x11, x7, x10, lsl #1
               	ubfx	x7, x5, #2, #1
               	eor	x10, x7, x3
               	eor	x12, x10, x4
               	eor	x12, x12, x0
               	eor	x12, x12, x6
               	orr	x11, x11, x12, lsl #2
               	ubfx	x5, x5, #3, #1
               	eor	x4, x5, x4
               	eor	x0, x4, x0
               	eor	x0, x0, x6
               	eor	x0, x0, x7
               	orr	x0, x11, x0, lsl #3
               	eor	x6, x8, x6
               	eor	x6, x6, x7
               	eor	x6, x6, x5
               	orr	x0, x0, x6, lsl #4
               	eor	x6, x9, x7
               	eor	x6, x6, x5
               	eor	x6, x6, x1
               	eor	x6, x6, #0x1
               	orr	x0, x0, x6, lsl #5
               	eor	x5, x10, x5
               	eor	x5, x5, x1
               	eor	x5, x5, x2
               	eor	x5, x5, #0x1
               	orr	x0, x0, x5, lsl #6
               	eor	x1, x4, x1
               	eor	x1, x1, x2
               	eor	x1, x1, x3
               	orr	x0, x0, x1, lsl #7
               	ret
               	mov	x5, #0x1                // =1
               	mov	x2, #0x0                // =0
               	mov	x3, x2
               	mov	x4, x5
               	mov	x0, x6
               	mov	x1, x2
               	eor	x7, x1, x0
               	tst	x4, #0x1
               	csel	x1, x7, x1, ne
               	lsr	x4, x4, #1
               	tst	x0, #0x80
               	mov	x16, #0x1b              // =27
               	csel	x7, x16, x2, ne
               	eor	x0, x7, x0, lsl #1
               	and	x0, x0, #0xff
               	add	x3, x3, #0x1
               	cmp	w3, #0x8
               	b.lt	<addr>
               	cmp	w1, #0x1
               	b.eq	<addr>
               	add	x5, x5, #0x1
               	cmp	w5, #0x100
               	b.lt	<addr>
               	mov	x5, #0x0                // =0
               	b	<addr>

<main>:
               	stp	x20, x21, [sp, #-0x50]!
               	stp	x29, x30, [sp, #0x40]
               	add	x29, sp, #0x40
               	mov	x0, #0x5                // =5
               	mov	x1, #0x0                // =0
               	fmov	d0, x1
               	mov	v0.b[0], w0
               	mov	x0, #0x2a               // =42
               	mov	v0.b[1], w0
               	mov	x0, #0x4f               // =79
               	mov	v0.b[2], w0
               	mov	x0, #0x74               // =116
               	mov	v0.b[3], w0
               	mov	x0, #0x99               // =153
               	mov	v0.b[4], w0
               	mov	x0, #0xbe               // =190
               	mov	v0.b[5], w0
               	mov	x0, #0xe3               // =227
               	mov	v0.b[6], w0
               	mov	x0, #0x8                // =8
               	mov	v0.b[7], w0
               	mov	x0, #0x2d               // =45
               	mov	v1.16b, v0.16b
               	mov	v1.b[8], w0
               	mov	x0, #0x52               // =82
               	mov	v1.b[9], w0
               	mov	x0, #0x77               // =119
               	mov	v1.b[10], w0
               	mov	x0, #0x9c               // =156
               	mov	v1.b[11], w0
               	mov	x0, #0xc1               // =193
               	mov	v1.b[12], w0
               	mov	x0, #0xe6               // =230
               	mov	v1.b[13], w0
               	mov	x0, #0xb                // =11
               	mov	v1.b[14], w0
               	mov	x0, #0x30               // =48
               	mov	v16.16b, v1.16b
               	mov	v16.b[15], w0
               	str	q16, [sp, #0x30]
               	adrp	x16, <page>
               	ldr	q16, [x16, #0x10]
               	str	q16, [sp, #0x20]
               	str	q0, [sp, #0x10]
               	mov	x0, #0xa0               // =160
               	bl	<addr>
               	and	x0, x0, #0xffffffffffff00ff
               	mov	x17, #0x7100            // =28928
               	orr	x20, x0, x17
               	mov	x0, #0xbc               // =188
               	bl	<addr>
               	and	x1, x20, #0xffffffffff00ffff
               	orr	x0, x1, x0, lsl #16
               	and	x0, x0, #0xffffffff00ffffff
               	orr	x20, x0, #0x4000000
               	mov	x0, #0x10               // =16
               	bl	<addr>
               	and	x1, x20, #0xffffff00ffffffff
               	orr	x20, x1, x0, lsl #32
               	mov	x0, #0x94               // =148
               	bl	<addr>
               	and	x1, x20, #0xffff00ffffffffff
               	orr	x20, x1, x0, lsl #40
               	mov	x0, #0x34               // =52
               	bl	<addr>
               	and	x1, x20, #0xff00ffffffffffff
               	orr	x20, x1, x0, lsl #48
               	mov	x0, #0xf0               // =240
               	bl	<addr>
               	and	x1, x20, #0xffffffffffffff
               	orr	x20, x1, x0, lsl #56
               	mov	x0, #0xd0               // =208
               	bl	<addr>
               	and	x0, x0, #0xffffffffffff00ff
               	mov	x17, #0x4b00            // =19200
               	orr	x21, x0, x17
               	mov	x0, #0xfc               // =252
               	bl	<addr>
               	and	x1, x21, #0xffffffffff00ffff
               	orr	x21, x1, x0, lsl #16
               	mov	x0, #0xe0               // =224
               	bl	<addr>
               	and	x1, x21, #0xffffffff00ffffff
               	orr	x1, x1, x0, lsl #24
               	and	x1, x1, #0xffffff00ffffffff
               	orr	x21, x1, x0, lsl #32
               	mov	x0, #0x84               // =132
               	bl	<addr>
               	and	x1, x21, #0xffff00ffffffffff
               	orr	x21, x1, x0, lsl #40
               	mov	x0, #0x4                // =4
               	bl	<addr>
               	and	x1, x21, #0xff00ffffffffffff
               	orr	x0, x1, x0, lsl #48
               	and	x0, x0, #0xffffffffffffff
               	mov	x17, #0x900000000000000 // =648518346341351424
               	orr	x0, x0, x17
               	ldr	q16, [sp, #0x30]
               	ldr	q17, [sp, #0x20]
               	mov	v0.16b, v16.16b
               	aese	v0.16b, v17.16b
               	mov	x1, v0.d[0]
               	eor	x1, x1, x20
               	mov	x2, v0.d[1]
               	eor	x0, x2, x0
               	orr	x0, x1, x0
               	cbz	x0, <addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x40]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	movi	v0.2d, #0000000000000000
               	ldr	q1, [sp, #0x30]
               	mov	v2.16b, v1.16b
               	aese	v2.16b, v0.16b
               	mov	v16.16b, v2.16b
               	aesd	v16.16b, v0.16b
               	mov	v0.16b, v16.16b
               	mov	x0, v0.d[0]
               	ldr	q16, [sp, #0x10]
               	mov	x1, v16.d[0]
               	eor	x0, x0, x1
               	mov	x1, v0.d[1]
               	mov	x2, v1.d[1]
               	eor	x1, x1, x2
               	orr	x0, x0, x1
               	cbz	x0, <addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0x40]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	ldr	q0, [sp, #0x30]
               	aesmc	v1.16b, v0.16b
               	aesimc	v1.16b, v1.16b
               	mov	x0, v1.d[0]
               	ldr	q16, [sp, #0x10]
               	mov	x1, v16.d[0]
               	eor	x0, x0, x1
               	mov	x1, v1.d[1]
               	mov	x2, v0.d[1]
               	eor	x1, x1, x2
               	orr	x0, x0, x1
               	cbz	x0, <addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp, #0x40]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	ldr	q16, [sp, #0x30]
               	aesmc	v0.16b, v16.16b
               	mov	x0, #0x5                // =5
               	mov	x1, #0x2                // =2
               	mov	x3, #0x0                // =0
               	mov	x4, x3
               	mov	x2, x3
               	eor	x5, x2, x0
               	tst	x1, #0x1
               	csel	x2, x5, x2, ne
               	lsr	x1, x1, #1
               	tst	x0, #0x80
               	mov	x16, #0x1b              // =27
               	csel	x5, x16, x3, ne
               	eor	x0, x5, x0, lsl #1
               	add	x4, x4, #0x1
               	cmp	w4, #0x8
               	b.lt	<addr>
               	mov	x0, #0x2a               // =42
               	mov	x1, #0x3                // =3
               	mov	x4, #0x0                // =0
               	mov	x5, x4
               	mov	x3, x4
               	eor	x6, x3, x0
               	tst	x1, #0x1
               	csel	x3, x6, x3, ne
               	lsr	x1, x1, #1
               	tst	x0, #0x80
               	mov	x16, #0x1b              // =27
               	csel	x6, x16, x4, ne
               	eor	x0, x6, x0, lsl #1
               	add	x5, x5, #0x1
               	cmp	w5, #0x8
               	b.lt	<addr>
               	eor	x0, x2, x3
               	mov	x17, #0x4f              // =79
               	eor	x0, x0, x17
               	mov	x17, #0x74              // =116
               	eor	x0, x0, x17
               	umov	w1, v0.b[0]
               	and	x0, x0, #0xff
               	cmp	x1, x0
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp, #0x40]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	mov	x0, #0x2a               // =42
               	mov	x1, #0x2                // =2
               	mov	x3, #0x0                // =0
               	mov	x4, x3
               	mov	x2, x3
               	eor	x5, x2, x0
               	tst	x1, #0x1
               	csel	x2, x5, x2, ne
               	lsr	x1, x1, #1
               	tst	x0, #0x80
               	mov	x16, #0x1b              // =27
               	csel	x5, x16, x3, ne
               	eor	x0, x5, x0, lsl #1
               	add	x4, x4, #0x1
               	cmp	w4, #0x8
               	b.lt	<addr>
               	mov	x0, #0x4f               // =79
               	mov	x1, #0x3                // =3
               	mov	x4, #0x0                // =0
               	mov	x5, x4
               	mov	x3, x4
               	eor	x6, x3, x0
               	tst	x1, #0x1
               	csel	x3, x6, x3, ne
               	lsr	x1, x1, #1
               	tst	x0, #0x80
               	mov	x16, #0x1b              // =27
               	csel	x6, x16, x4, ne
               	eor	x0, x6, x0, lsl #1
               	add	x5, x5, #0x1
               	cmp	w5, #0x8
               	b.lt	<addr>
               	eor	x0, x2, x3
               	mov	x17, #0x74              // =116
               	eor	x0, x0, x17
               	mov	x17, #0x5               // =5
               	eor	x0, x0, x17
               	umov	w1, v0.b[1]
               	and	x0, x0, #0xff
               	cmp	x1, x0
               	b.ne	<addr>
               	mov	x0, #0x4f               // =79
               	mov	x1, #0x2                // =2
               	mov	x3, #0x0                // =0
               	mov	x4, x3
               	mov	x2, x3
               	eor	x5, x2, x0
               	tst	x1, #0x1
               	csel	x2, x5, x2, ne
               	lsr	x1, x1, #1
               	tst	x0, #0x80
               	mov	x16, #0x1b              // =27
               	csel	x5, x16, x3, ne
               	eor	x0, x5, x0, lsl #1
               	add	x4, x4, #0x1
               	cmp	w4, #0x8
               	b.lt	<addr>
               	mov	x0, #0x74               // =116
               	mov	x1, #0x3                // =3
               	mov	x4, #0x0                // =0
               	mov	x5, x4
               	mov	x3, x4
               	eor	x6, x3, x0
               	tst	x1, #0x1
               	csel	x3, x6, x3, ne
               	lsr	x1, x1, #1
               	tst	x0, #0x80
               	mov	x16, #0x1b              // =27
               	csel	x6, x16, x4, ne
               	eor	x0, x6, x0, lsl #1
               	add	x5, x5, #0x1
               	cmp	w5, #0x8
               	b.lt	<addr>
               	eor	x0, x2, x3
               	mov	x17, #0x5               // =5
               	eor	x0, x0, x17
               	mov	x17, #0x2a              // =42
               	eor	x0, x0, x17
               	umov	w1, v0.b[2]
               	and	x0, x0, #0xff
               	cmp	x1, x0
               	b.ne	<addr>
               	mov	x0, #0x74               // =116
               	mov	x1, #0x2                // =2
               	mov	x3, #0x0                // =0
               	mov	x4, x3
               	mov	x2, x3
               	eor	x5, x2, x0
               	tst	x1, #0x1
               	csel	x2, x5, x2, ne
               	lsr	x1, x1, #1
               	tst	x0, #0x80
               	mov	x16, #0x1b              // =27
               	csel	x5, x16, x3, ne
               	eor	x0, x5, x0, lsl #1
               	add	x4, x4, #0x1
               	cmp	w4, #0x8
               	b.lt	<addr>
               	mov	x0, #0x5                // =5
               	mov	x1, #0x3                // =3
               	mov	x4, #0x0                // =0
               	mov	x5, x4
               	mov	x3, x4
               	eor	x6, x3, x0
               	tst	x1, #0x1
               	csel	x3, x6, x3, ne
               	lsr	x1, x1, #1
               	tst	x0, #0x80
               	mov	x16, #0x1b              // =27
               	csel	x6, x16, x4, ne
               	eor	x0, x6, x0, lsl #1
               	add	x5, x5, #0x1
               	cmp	w5, #0x8
               	b.lt	<addr>
               	eor	x0, x2, x3
               	mov	x17, #0x2a              // =42
               	eor	x0, x0, x17
               	mov	x17, #0x4f              // =79
               	eor	x0, x0, x17
               	umov	w1, v0.b[3]
               	and	x0, x0, #0xff
               	cmp	x1, x0
               	b.ne	<addr>
               	mov	x3, #0xbeef             // =48879
               	movk	x3, #0xdead, lsl #16
               	movk	x3, #0xface, lsl #32
               	movk	x3, #0xf00d, lsl #48
               	mov	x4, #0xdef1             // =57073
               	movk	x4, #0x9abc, lsl #16
               	movk	x4, #0x5678, lsl #32
               	movk	x4, #0x1234, lsl #48
               	mov	x0, #0x0                // =0
               	mov	x1, x0
               	mov	x2, x0
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x40
               	b.ge	<addr>
               	lsr	x5, x4, x0
               	tbz	w5, #0x0, <addr>
               	lsl	x5, x3, x0
               	eor	x2, x2, x5
               	cbz	x0, <addr>
               	mov	x5, #0x40               // =64
               	sub	x5, x5, x0
               	lsr	x5, x3, x5
               	eor	x1, x1, x5
               	b	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16]
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x8]
               	pmull	v0.1q, v0.1d, v1.1d
               	mov	x0, v0.d[0]
               	mov	x3, v0.d[1]
               	cmp	x0, x2
               	b.ne	<addr>
               	cmp	x3, x1
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp, #0x40]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	mov	x16, #0x13              // =19
               	fmov	d0, x16
               	mov	x16, #0x11              // =17
               	fmov	d1, x16
               	pmull	v0.1q, v0.1d, v1.1d
               	mov	x0, v0.d[0]
               	mov	x1, v0.d[1]
               	cmp	x0, #0x123
               	b.ne	<addr>
               	cbz	x1, <addr>
               	mov	x0, #0x6                // =6
               	ldp	x29, x30, [sp, #0x40]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	mov	x0, #0x2a               // =42
               	ldp	x29, x30, [sp, #0x40]
               	ldp	x20, x21, [sp], #0x50
               	ret
