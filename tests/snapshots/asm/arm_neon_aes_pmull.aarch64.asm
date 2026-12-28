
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
               	ubfx	x6, x5, #4, #1
               	eor	x1, x0, x6
               	ubfx	x2, x5, #5, #1
               	eor	x1, x1, x2
               	ubfx	x3, x5, #6, #1
               	eor	x4, x1, x3
               	lsr	x1, x5, #7
               	eor	x4, x4, x1
               	eor	x7, x4, #0x1
               	ubfx	x4, x5, #1, #1
               	eor	x2, x4, x2
               	eor	x2, x2, x3
               	eor	x2, x2, x1
               	eor	x2, x2, x0
               	eor	x2, x2, #0x1
               	orr	x7, x7, x2, lsl #1
               	ubfx	x2, x5, #2, #1
               	eor	x3, x2, x3
               	eor	x3, x3, x1
               	eor	x3, x3, x0
               	eor	x3, x3, x4
               	orr	x7, x7, x3, lsl #2
               	ubfx	x3, x5, #3, #1
               	eor	x1, x3, x1
               	eor	x1, x1, x0
               	eor	x1, x1, x4
               	eor	x1, x1, x2
               	orr	x4, x7, x1, lsl #3
               	eor	x0, x6, x0
               	ubfx	x1, x5, #1, #1
               	eor	x0, x0, x1
               	eor	x0, x0, x2
               	eor	x0, x0, x3
               	orr	x4, x4, x0, lsl #4
               	ubfx	x0, x5, #5, #1
               	eor	x1, x0, x1
               	eor	x1, x1, x2
               	eor	x2, x1, x3
               	ubfx	x1, x5, #4, #1
               	eor	x2, x2, x1
               	eor	x2, x2, #0x1
               	orr	x4, x4, x2, lsl #5
               	ubfx	x2, x5, #6, #1
               	ubfx	x6, x5, #2, #1
               	eor	x6, x2, x6
               	eor	x3, x6, x3
               	eor	x3, x3, x1
               	eor	x3, x3, x0
               	eor	x3, x3, #0x1
               	orr	x3, x4, x3, lsl #6
               	ubfx	x4, x5, #3, #1
               	eor	x4, x4, x5, lsr #7
               	eor	x1, x4, x1
               	eor	x0, x1, x0
               	eor	x0, x0, x2
               	orr	x0, x3, x0, lsl #7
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
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	mov	x0, #0x5                // =5
               	strb	w0, [sp]
               	mov	x0, #0x2a               // =42
               	strb	w0, [sp, #0x1]
               	mov	x0, #0x4f               // =79
               	strb	w0, [sp, #0x2]
               	mov	x0, #0x74               // =116
               	strb	w0, [sp, #0x3]
               	mov	x0, #0x99               // =153
               	strb	w0, [sp, #0x4]
               	mov	x0, #0xbe               // =190
               	strb	w0, [sp, #0x5]
               	mov	x0, #0xe3               // =227
               	strb	w0, [sp, #0x6]
               	mov	x0, #0x8                // =8
               	strb	w0, [sp, #0x7]
               	mov	x0, #0x2d               // =45
               	strb	w0, [sp, #0x8]
               	mov	x0, #0x52               // =82
               	strb	w0, [sp, #0x9]
               	mov	x0, #0x77               // =119
               	strb	w0, [sp, #0xa]
               	mov	x0, #0x9c               // =156
               	strb	w0, [sp, #0xb]
               	mov	x0, #0xc1               // =193
               	strb	w0, [sp, #0xc]
               	mov	x0, #0xe6               // =230
               	strb	w0, [sp, #0xd]
               	mov	x16, #0xaea5            // =44709
               	movk	x16, #0x84b3, lsl #16
               	movk	x16, #0x9289, lsl #32
               	movk	x16, #0xe8e7, lsl #48
               	dup	v0.2d, x16
               	mov	x0, #0xb                // =11
               	strb	w0, [sp, #0xe]
               	mov	x16, #0xc6fd            // =50941
               	movk	x16, #0xdccb, lsl #16
               	movk	x16, #0x2a21, lsl #32
               	movk	x16, #0x3f, lsl #48
               	fmov	d1, x16
               	mov	x0, #0x30               // =48
               	strb	w0, [sp, #0xf]
               	mov	v16.16b, v0.16b
               	mov	v16.d[1], v1.d[0]
               	str	q16, [sp, #0x30]
               	mov	x0, #0xa0               // =160
               	bl	<addr>
               	and	x0, x0, #0xff
               	strb	w0, [sp, #0x20]
               	mov	x0, #0x71               // =113
               	strb	w0, [sp, #0x21]
               	mov	x0, #0xbc               // =188
               	bl	<addr>
               	and	x0, x0, #0xff
               	strb	w0, [sp, #0x22]
               	mov	x0, #0x4                // =4
               	strb	w0, [sp, #0x23]
               	mov	x0, #0x10               // =16
               	bl	<addr>
               	and	x0, x0, #0xff
               	strb	w0, [sp, #0x24]
               	mov	x0, #0x94               // =148
               	bl	<addr>
               	and	x0, x0, #0xff
               	strb	w0, [sp, #0x25]
               	mov	x0, #0x34               // =52
               	bl	<addr>
               	and	x0, x0, #0xff
               	strb	w0, [sp, #0x26]
               	mov	x0, #0xf0               // =240
               	bl	<addr>
               	and	x0, x0, #0xff
               	strb	w0, [sp, #0x27]
               	mov	x0, #0xd0               // =208
               	bl	<addr>
               	and	x0, x0, #0xff
               	strb	w0, [sp, #0x28]
               	mov	x0, #0x4b               // =75
               	strb	w0, [sp, #0x29]
               	mov	x0, #0xfc               // =252
               	bl	<addr>
               	and	x0, x0, #0xff
               	strb	w0, [sp, #0x2a]
               	mov	x0, #0xe0               // =224
               	bl	<addr>
               	and	x0, x0, #0xff
               	strb	w0, [sp, #0x2b]
               	mov	x0, #0xe0               // =224
               	bl	<addr>
               	and	x0, x0, #0xff
               	strb	w0, [sp, #0x2c]
               	mov	x0, #0x84               // =132
               	bl	<addr>
               	and	x0, x0, #0xff
               	strb	w0, [sp, #0x2d]
               	mov	x0, #0x4                // =4
               	bl	<addr>
               	and	x0, x0, #0xff
               	strb	w0, [sp, #0x2e]
               	mov	x0, #0x9                // =9
               	strb	w0, [sp, #0x2f]
               	ldr	q0, [sp]
               	ldr	q17, [sp, #0x30]
               	aese	v0.16b, v17.16b
               	str	q0, [sp, #0x10]
               	add	x0, sp, #0x10
               	add	x1, sp, #0x20
               	mov	x2, #0x10               // =16
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	movi	v0.2d, #0000000000000000
               	ldr	q1, [sp]
               	aese	v1.16b, v0.16b
               	mov	v16.16b, v1.16b
               	aesd	v16.16b, v0.16b
               	mov	v0.16b, v16.16b
               	str	q0, [sp, #0x10]
               	add	x0, sp, #0x10
               	mov	x1, sp
               	mov	x2, #0x10               // =16
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	q0, [sp]
               	aesmc	v0.16b, v0.16b
               	aesimc	v0.16b, v0.16b
               	str	q0, [sp, #0x10]
               	add	x0, sp, #0x10
               	mov	x1, sp
               	mov	x2, #0x10               // =16
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	q0, [sp]
               	aesmc	v0.16b, v0.16b
               	str	q0, [sp, #0x10]
               	ldrb	w0, [sp]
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
               	and	x0, x0, #0xff
               	add	x4, x4, #0x1
               	cmp	w4, #0x8
               	b.lt	<addr>
               	ldrb	w0, [sp, #0x1]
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
               	and	x0, x0, #0xff
               	add	x5, x5, #0x1
               	cmp	w5, #0x8
               	b.lt	<addr>
               	eor	x0, x2, x3
               	ldrb	w1, [sp, #0x2]
               	eor	x0, x0, x1
               	ldrb	w1, [sp, #0x3]
               	eor	x0, x0, x1
               	ldrb	w1, [sp, #0x10]
               	cmp	w1, w0
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x1]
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
               	and	x0, x0, #0xff
               	add	x4, x4, #0x1
               	cmp	w4, #0x8
               	b.lt	<addr>
               	ldrb	w0, [sp, #0x2]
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
               	and	x0, x0, #0xff
               	add	x5, x5, #0x1
               	cmp	w5, #0x8
               	b.lt	<addr>
               	eor	x0, x2, x3
               	ldrb	w1, [sp, #0x3]
               	eor	x0, x0, x1
               	ldrb	w1, [sp]
               	eor	x0, x0, x1
               	ldrb	w1, [sp, #0x11]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2]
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
               	and	x0, x0, #0xff
               	add	x4, x4, #0x1
               	cmp	w4, #0x8
               	b.lt	<addr>
               	ldrb	w0, [sp, #0x3]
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
               	and	x0, x0, #0xff
               	add	x5, x5, #0x1
               	cmp	w5, #0x8
               	b.lt	<addr>
               	eor	x0, x2, x3
               	ldrb	w1, [sp]
               	eor	x0, x0, x1
               	ldrb	w1, [sp, #0x1]
               	eor	x0, x0, x1
               	ldrb	w1, [sp, #0x12]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x3]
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
               	and	x0, x0, #0xff
               	add	x4, x4, #0x1
               	cmp	w4, #0x8
               	b.lt	<addr>
               	ldrb	w0, [sp]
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
               	and	x0, x0, #0xff
               	add	x5, x5, #0x1
               	cmp	w5, #0x8
               	b.lt	<addr>
               	eor	x0, x2, x3
               	ldrb	w1, [sp, #0x1]
               	eor	x0, x0, x1
               	ldrb	w1, [sp, #0x2]
               	eor	x0, x0, x1
               	ldrb	w1, [sp, #0x13]
               	cmp	w1, w0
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
               	mov	x16, #0xbeef            // =48879
               	movk	x16, #0xdead, lsl #16
               	movk	x16, #0xface, lsl #32
               	movk	x16, #0xf00d, lsl #48
               	fmov	d0, x16
               	mov	x16, #0xdef1            // =57073
               	movk	x16, #0x9abc, lsl #16
               	movk	x16, #0x5678, lsl #32
               	movk	x16, #0x1234, lsl #48
               	fmov	d1, x16
               	pmull	v0.1q, v0.1d, v1.1d
               	mov	x0, v0.d[0]
               	mov	x3, v0.d[1]
               	cmp	x0, x2
               	b.ne	<addr>
               	cmp	x3, x1
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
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
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2a               // =42
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
