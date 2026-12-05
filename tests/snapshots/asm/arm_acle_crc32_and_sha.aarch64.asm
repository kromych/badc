
arm_acle_crc32_and_sha.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x250
               	mov	x0, #0x0                // =0
               	mov	x1, #0x3d               // =61
               	mov	x2, #0x25               // =37
               	sub	x3, x29, #0x80
               	cmp	x1, #0x20
               	b.lt	<addr>
               	and	x0, x1, #0xfffffffffffffff0
               	sub	x4, x29, #0x80
               	mov	x1, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	mov	x5, #0x1                // =1
               	mov	v0.b[1], w5
               	mov	x5, #0x2                // =2
               	mov	v0.b[2], w5
               	mov	x5, #0x3                // =3
               	mov	v0.b[3], w5
               	mov	x5, #0x4                // =4
               	mov	v0.b[4], w5
               	mov	x5, #0x5                // =5
               	mov	v0.b[5], w5
               	mov	x5, #0x6                // =6
               	mov	v0.b[6], w5
               	mov	x5, #0x7                // =7
               	mov	v0.b[7], w5
               	mov	x5, #0x8                // =8
               	mov	v0.b[8], w5
               	mov	x5, #0x9                // =9
               	mov	v0.b[9], w5
               	mov	x5, #0xa                // =10
               	mov	v0.b[10], w5
               	mov	x5, #0xb                // =11
               	mov	v0.b[11], w5
               	mov	x5, #0xc                // =12
               	mov	v0.b[12], w5
               	mov	x5, #0xd                // =13
               	mov	v0.b[13], w5
               	mov	x5, #0xe                // =14
               	mov	v0.b[14], w5
               	mov	x5, #0xf                // =15
               	mov	v0.b[15], w5
               	movi	v1.16b, #0x10
               	movi	v2.16b, #0x25
               	movi	v3.16b, #0xb
               	movi	v4.2d, #0xffffffffffffffff
               	mul	v5.16b, v0.16b, v2.16b
               	add	v5.16b, v5.16b, v3.16b
               	and	v5.16b, v5.16b, v4.16b
               	add	x5, x4, x1
               	str	q5, [x5]
               	add	v0.16b, v0.16b, v1.16b
               	add	x1, x1, #0x10
               	cmp	x1, x0
               	b.ne	<addr>
               	cmp	w0, #0x3d
               	b.ge	<addr>
               	mul	x1, x0, x2
               	add	x1, x1, #0xb
               	and	x1, x1, #0xff
               	strb	w1, [x3, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3d
               	b.lt	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x2, #0xffffffff         // =4294967295
               	mov	x0, #0x8320             // =33568
               	movk	x0, #0xedb8, lsl #16
               	mov	x1, #0x0                // =0
               	ldrb	w4, [x3, x1]
               	eor	x2, x2, x4
               	and	x4, x2, #0x1
               	neg	x4, x4
               	and	x4, x4, x0
               	eor	x2, x4, x2, lsr #1
               	and	x4, x2, #0x1
               	neg	x4, x4
               	and	x4, x4, x0
               	eor	x2, x4, x2, lsr #1
               	and	x4, x2, #0x1
               	neg	x4, x4
               	and	x4, x4, x0
               	eor	x2, x4, x2, lsr #1
               	and	x4, x2, #0x1
               	neg	x4, x4
               	and	x4, x4, x0
               	eor	x2, x4, x2, lsr #1
               	and	x4, x2, #0x1
               	neg	x4, x4
               	and	x4, x4, x0
               	eor	x2, x4, x2, lsr #1
               	and	x4, x2, #0x1
               	neg	x4, x4
               	and	x4, x4, x0
               	eor	x2, x4, x2, lsr #1
               	and	x4, x2, #0x1
               	neg	x4, x4
               	and	x4, x4, x0
               	eor	x2, x4, x2, lsr #1
               	and	x4, x2, #0x1
               	neg	x4, x4
               	and	x4, x4, x0
               	eor	x2, x4, x2, lsr #1
               	add	x1, x1, #0x1
               	cmp	w1, #0x9
               	b.lt	<addr>
               	mov	x17, #0xc6d9            // =50905
               	movk	x17, #0x340b, lsl #16
               	cmp	w2, w17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x250
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x2, #0xffffffff         // =4294967295
               	mov	x0, #0x3b78             // =15224
               	movk	x0, #0x82f6, lsl #16
               	mov	x1, #0x0                // =0
               	ldrb	w4, [x3, x1]
               	eor	x2, x2, x4
               	and	x4, x2, #0x1
               	neg	x4, x4
               	and	x4, x4, x0
               	eor	x2, x4, x2, lsr #1
               	and	x4, x2, #0x1
               	neg	x4, x4
               	and	x4, x4, x0
               	eor	x2, x4, x2, lsr #1
               	and	x4, x2, #0x1
               	neg	x4, x4
               	and	x4, x4, x0
               	eor	x2, x4, x2, lsr #1
               	and	x4, x2, #0x1
               	neg	x4, x4
               	and	x4, x4, x0
               	eor	x2, x4, x2, lsr #1
               	and	x4, x2, #0x1
               	neg	x4, x4
               	and	x4, x4, x0
               	eor	x2, x4, x2, lsr #1
               	and	x4, x2, #0x1
               	neg	x4, x4
               	and	x4, x4, x0
               	eor	x2, x4, x2, lsr #1
               	and	x4, x2, #0x1
               	neg	x4, x4
               	and	x4, x4, x0
               	eor	x2, x4, x2, lsr #1
               	and	x4, x2, #0x1
               	neg	x4, x4
               	and	x4, x4, x0
               	eor	x2, x4, x2, lsr #1
               	add	x1, x1, #0x1
               	cmp	w1, #0x9
               	b.lt	<addr>
               	mov	x17, #0x6d7c            // =28028
               	movk	x17, #0x1cf9, lsl #16
               	cmp	w2, w17
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x250
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x3, #0x0                // =0
               	mov	x0, #0x3b78             // =15224
               	movk	x0, #0x82f6, lsl #16
               	mov	x1, #0x8320             // =33568
               	movk	x1, #0xedb8, lsl #16
               	sub	x7, x29, #0xd8
               	sub	x10, x29, #0xd0
               	sub	x11, x29, #0xc8
               	sub	x8, x29, #0xa8
               	sub	x12, x29, #0x88
               	sub	x4, x29, #0x80
               	sub	x13, x29, #0x8
               	mov	x5, #0xffffffff         // =4294967295
               	mov	x2, x4
               	mov	x6, x3
               	cmp	w6, #0x8
               	b.lt	<addr>
               	ldr	x16, [x2]
               	str	x16, [x7]
               	mov	w5, w5
               	ldr	x9, [x2]
               	crc32x	w5, w5, x9
               	sub	x6, x6, #0x8
               	add	x2, x2, #0x8
               	cmp	w6, #0x8
               	b.ge	<addr>
               	cmp	w6, #0x4
               	b.lt	<addr>
               	ldr	w16, [x2]
               	str	w16, [x10]
               	mov	w5, w5
               	ldr	w9, [x2]
               	crc32w	w5, w5, w9
               	add	x2, x2, #0x4
               	sub	x6, x6, #0x4
               	cmp	w6, #0x2
               	b.lt	<addr>
               	ldrh	w16, [x2]
               	strh	w16, [x11]
               	mov	w5, w5
               	ldrh	w9, [x2]
               	crc32h	w5, w5, w9
               	add	x2, x2, #0x2
               	sub	x6, x6, #0x2
               	cbz	x6, <addr>
               	mov	w5, w5
               	ldrb	w2, [x2]
               	crc32b	w5, w5, w2
               	mov	x6, #0xffffffff         // =4294967295
               	mov	x2, #0x0                // =0
               	cmp	w2, w3
               	b.ge	<addr>
               	ldrb	w9, [x4, x2]
               	eor	x6, x6, x9
               	and	x9, x6, #0x1
               	neg	x9, x9
               	and	x9, x9, x1
               	eor	x6, x9, x6, lsr #1
               	and	x9, x6, #0x1
               	neg	x9, x9
               	and	x9, x9, x1
               	eor	x6, x9, x6, lsr #1
               	and	x9, x6, #0x1
               	neg	x9, x9
               	and	x9, x9, x1
               	eor	x6, x9, x6, lsr #1
               	and	x9, x6, #0x1
               	neg	x9, x9
               	and	x9, x9, x1
               	eor	x6, x9, x6, lsr #1
               	and	x9, x6, #0x1
               	neg	x9, x9
               	and	x9, x9, x1
               	eor	x6, x9, x6, lsr #1
               	and	x9, x6, #0x1
               	neg	x9, x9
               	and	x9, x9, x1
               	eor	x6, x9, x6, lsr #1
               	and	x9, x6, #0x1
               	neg	x9, x9
               	and	x9, x9, x1
               	eor	x6, x9, x6, lsr #1
               	and	x9, x6, #0x1
               	neg	x9, x9
               	and	x9, x9, x1
               	eor	x6, x9, x6, lsr #1
               	add	x2, x2, #0x1
               	cmp	w2, w3
               	b.lt	<addr>
               	cmp	w5, w6
               	b.ne	<addr>
               	mov	x5, #0xffffffff         // =4294967295
               	mov	x2, x4
               	mov	x6, x3
               	cmp	w6, #0x8
               	b.lt	<addr>
               	ldr	x16, [x2]
               	str	x16, [x8]
               	mov	w5, w5
               	ldr	x9, [x2]
               	crc32cx	w5, w5, x9
               	sub	x6, x6, #0x8
               	add	x2, x2, #0x8
               	cmp	w6, #0x8
               	b.ge	<addr>
               	cmp	w6, #0x4
               	b.lt	<addr>
               	ldr	w16, [x2]
               	str	w16, [x12]
               	mov	w5, w5
               	ldr	w9, [x2]
               	crc32cw	w5, w5, w9
               	add	x2, x2, #0x4
               	sub	x6, x6, #0x4
               	cmp	w6, #0x2
               	b.lt	<addr>
               	ldrh	w16, [x2]
               	strh	w16, [x13]
               	mov	w5, w5
               	ldrh	w9, [x2]
               	crc32ch	w5, w5, w9
               	add	x2, x2, #0x2
               	sub	x6, x6, #0x2
               	cbz	x6, <addr>
               	mov	w5, w5
               	ldrb	w2, [x2]
               	crc32cb	w5, w5, w2
               	mov	x6, #0xffffffff         // =4294967295
               	mov	x2, #0x0                // =0
               	cmp	w2, w3
               	b.ge	<addr>
               	ldrb	w9, [x4, x2]
               	eor	x6, x6, x9
               	and	x9, x6, #0x1
               	neg	x9, x9
               	and	x9, x9, x0
               	eor	x6, x9, x6, lsr #1
               	and	x9, x6, #0x1
               	neg	x9, x9
               	and	x9, x9, x0
               	eor	x6, x9, x6, lsr #1
               	and	x9, x6, #0x1
               	neg	x9, x9
               	and	x9, x9, x0
               	eor	x6, x9, x6, lsr #1
               	and	x9, x6, #0x1
               	neg	x9, x9
               	and	x9, x9, x0
               	eor	x6, x9, x6, lsr #1
               	and	x9, x6, #0x1
               	neg	x9, x9
               	and	x9, x9, x0
               	eor	x6, x9, x6, lsr #1
               	and	x9, x6, #0x1
               	neg	x9, x9
               	and	x9, x9, x0
               	eor	x6, x9, x6, lsr #1
               	and	x9, x6, #0x1
               	neg	x9, x9
               	and	x9, x9, x0
               	eor	x6, x9, x6, lsr #1
               	and	x9, x6, #0x1
               	neg	x9, x9
               	and	x9, x9, x0
               	eor	x6, x9, x6, lsr #1
               	add	x2, x2, #0x1
               	cmp	w2, w3
               	b.lt	<addr>
               	cmp	w5, w6
               	b.ne	<addr>
               	add	x3, x3, #0x5
               	cmp	w3, #0x3d
               	b.le	<addr>
               	mov	x16, #0x6               // =6
               	rbit	w0, w16
               	mov	x17, #0x60000000        // =1610612736
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x250
               	ldp	x29, x30, [sp], #0x10
               	ret
               	sub	x0, x29, #0xb8
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	w16, [x1, #0x10]
               	str	w16, [x0, #0x10]
               	sub	x11, x29, #0x40
               	mov	x3, #0x0                // =0
               	mov	x0, #0x6380             // =25472
               	movk	x0, #0x6162, lsl #16
               	stur	xzr, [x29, #-0x38]
               	stur	xzr, [x29, #-0x30]
               	stur	xzr, [x29, #-0x28]
               	stur	xzr, [x29, #-0x20]
               	stur	xzr, [x29, #-0x18]
               	stur	xzr, [x29, #-0x10]
               	mov	x1, #0x1800000000       // =103079215104
               	stur	x0, [x29, #-0x40]
               	stur	x1, [x29, #-0x8]
               	ldur	q0, [x29, #-0xb8]
               	mov	x2, #0xe1f0             // =57840
               	movk	x2, #0xc3d2, lsl #16
               	mov	x6, #0x3334             // =13108
               	movk	x6, #0x3333, lsl #16
               	adrp	x7, <addr>
               	add	x7, x7, <lo12>
               	sub	x12, x29, #0x100
               	sub	x13, x29, #0x110
               	sub	x8, x29, #0xf0
               	sub	x9, x29, #0x100
               	sub	x5, x29, #0x110
               	sub	x1, x29, #0x250
               	mov	x0, x3
               	b	<addr>
               	ldr	q0, [x2]
               	add	x0, x0, #0x1
               	mov	x2, x4
               	cmp	w0, #0x14
               	b.ge	<addr>
               	add	x4, x1, x0, lsl #4
               	cmp	w0, #0x4
               	b.ge	<addr>
               	lsl	x10, x0, #2
               	add	x10, x11, x10, lsl #2
               	ldp	x16, x17, [x10]
               	stp	x16, x17, [x5]
               	mov	x10, x5
               	ldp	x16, x17, [x10]
               	stp	x16, x17, [x4]
               	mul	x10, x0, x6
               	lsr	x10, x10, #32
               	ldr	w10, [x7, x10, lsl #2]
               	dup	v1.4s, w10
               	ldr	q2, [x4]
               	add	v1.4s, v2.4s, v1.4s
               	mov	w4, v0.s[0]
               	ror	w4, w4, #0x2
               	cmp	w0, #0x5
               	b.ge	<addr>
               	fmov	s2, w2
               	sha1c	q0, s2, v1.4s
               	stur	q0, [x29, #-0xf0]
               	mov	x2, x8
               	b	<addr>
               	cmp	w0, #0xa
               	b.lt	<addr>
               	cmp	w0, #0xf
               	b.ge	<addr>
               	fmov	s2, w2
               	sha1m	q0, s2, v1.4s
               	str	q0, [sp, #0x140]
               	mov	x2, x13
               	b	<addr>
               	fmov	s2, w2
               	sha1p	q0, s2, v1.4s
               	stur	q0, [x29, #-0x100]
               	mov	x2, x12
               	b	<addr>
               	sub	x10, x0, #0x4
               	add	x10, x1, x10, lsl #4
               	sub	x14, x0, #0x3
               	add	x14, x1, x14, lsl #4
               	sub	x15, x0, #0x2
               	add	x15, x1, x15, lsl #4
               	ldr	q1, [x10]
               	ldr	q2, [x14]
               	ldr	q3, [x15]
               	sha1su0	v1.4s, v2.4s, v3.4s
               	sub	x10, x0, #0x1
               	add	x10, x1, x10, lsl #4
               	ldr	q2, [x10]
               	sha1su1	v1.4s, v2.4s
               	stur	q1, [x29, #-0x100]
               	mov	x10, x9
               	b	<addr>
               	ldur	q1, [x29, #-0xb8]
               	add	v0.4s, v0.4s, v1.4s
               	stur	q0, [x29, #-0x98]
               	ldur	w0, [x29, #-0xa8]
               	add	x0, x2, x0
               	stur	w0, [x29, #-0x88]
               	sub	x0, x29, #0x98
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x14               // =20
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x250
               	ldp	x29, x30, [sp], #0x10
               	ret
               	sub	x0, x29, #0xc0
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x7, x29, #0x40
               	mov	x0, #0x0                // =0
               	mov	x1, #0x6380             // =25472
               	movk	x1, #0x6162, lsl #16
               	stur	xzr, [x29, #-0x38]
               	stur	xzr, [x29, #-0x30]
               	stur	xzr, [x29, #-0x28]
               	stur	xzr, [x29, #-0x20]
               	stur	xzr, [x29, #-0x18]
               	stur	xzr, [x29, #-0x10]
               	mov	x2, #0x1800000000       // =103079215104
               	stur	x1, [x29, #-0x40]
               	stur	x2, [x29, #-0x8]
               	ldur	q1, [x29, #-0xc0]
               	ldur	q0, [x29, #-0xb0]
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	sub	x5, x29, #0x100
               	sub	x3, x29, #0x110
               	sub	x1, x29, #0x250
               	b	<addr>
               	ldp	x16, x17, [x6]
               	stp	x16, x17, [x2]
               	lsl	x6, x0, #2
               	add	x6, x4, x6, lsl #2
               	ldr	q2, [x6]
               	ldr	q3, [x2]
               	add	v2.4s, v3.4s, v2.4s
               	mov	v3.16b, v1.16b
               	sha256h	q3, q0, v2.4s
               	sha256h2	q0, q1, v2.4s
               	add	x0, x0, #0x1
               	mov	v1.16b, v3.16b
               	cmp	w0, #0x10
               	b.ge	<addr>
               	add	x2, x1, x0, lsl #4
               	cmp	w0, #0x4
               	b.ge	<addr>
               	lsl	x6, x0, #2
               	add	x6, x7, x6, lsl #2
               	ldp	x16, x17, [x6]
               	stp	x16, x17, [x3]
               	mov	x6, x3
               	b	<addr>
               	sub	x6, x0, #0x4
               	add	x6, x1, x6, lsl #4
               	sub	x8, x0, #0x3
               	add	x8, x1, x8, lsl #4
               	ldr	q2, [x6]
               	ldr	q3, [x8]
               	sha256su0	v2.4s, v3.4s
               	sub	x6, x0, #0x2
               	add	x6, x1, x6, lsl #4
               	sub	x8, x0, #0x1
               	add	x8, x1, x8, lsl #4
               	ldr	q3, [x6]
               	ldr	q4, [x8]
               	sha256su1	v2.4s, v3.4s, v4.4s
               	stur	q2, [x29, #-0x100]
               	mov	x6, x5
               	b	<addr>
               	ldur	q2, [x29, #-0xc0]
               	add	v1.4s, v1.4s, v2.4s
               	stur	q1, [x29, #-0xa0]
               	ldur	q1, [x29, #-0xb0]
               	add	v0.4s, v0.4s, v1.4s
               	stur	q0, [x29, #-0x90]
               	sub	x0, x29, #0xa0
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x20               // =32
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x250
               	ldp	x29, x30, [sp], #0x10
               	ret
               	dmb	ish
               	isb
               	yield
               	mov	x0, #0x2a               // =42
               	add	sp, sp, #0x250
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x250
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x250
               	ldp	x29, x30, [sp], #0x10
               	ret
