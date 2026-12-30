
arm_acle_crc32_and_sha.aarch64:	file format elf64-littleaarch64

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

<sha256_abc>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x180
               	add	x7, sp, #0x140
               	mov	x0, #0x0                // =0
               	mov	x1, #0x6380             // =25472
               	movk	x1, #0x6162, lsl #16
               	stp	xzr, xzr, [sp, #0x148]
               	stp	xzr, xzr, [sp, #0x158]
               	stp	xzr, xzr, [sp, #0x168]
               	mov	x2, #0x1800000000       // =103079215104
               	str	x1, [sp, #0x140]
               	str	x2, [sp, #0x178]
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldp	q1, q0, [x1]
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	add	x5, sp, #0x110
               	add	x3, sp, #0x100
               	mov	x1, sp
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
               	str	q2, [sp, #0x110]
               	mov	x6, x5
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	q2, [x0]
               	add	v1.4s, v1.4s, v2.4s
               	str	q1, [sp, #0x120]
               	ldr	q2, [x0, #0x10]
               	add	v0.4s, v0.4s, v2.4s
               	str	q0, [sp, #0x130]
               	mov	x0, v1.d[0]
               	mov	x17, #0x16bf            // =5823
               	movk	x17, #0xba78, lsl #16
               	movk	x17, #0xcfea, lsl #32
               	movk	x17, #0x8f01, lsl #48
               	eor	x0, x0, x17
               	mov	x1, v1.d[1]
               	mov	x17, #0x40de            // =16606
               	movk	x17, #0x4141, lsl #16
               	movk	x17, #0x2223, lsl #32
               	movk	x17, #0x5dae, lsl #48
               	eor	x1, x1, x17
               	orr	x0, x0, x1
               	mov	x1, v0.d[0]
               	mov	x17, #0x61a3            // =24995
               	movk	x17, #0xb003, lsl #16
               	movk	x17, #0x7a9c, lsl #32
               	movk	x17, #0x9617, lsl #48
               	eor	x1, x1, x17
               	orr	x0, x0, x1
               	mov	x1, v0.d[1]
               	mov	x17, #0xff61            // =65377
               	movk	x17, #0xb410, lsl #16
               	movk	x17, #0x15ad, lsl #32
               	movk	x17, #0xf200, lsl #48
               	eor	x1, x1, x17
               	orr	x0, x0, x1
               	cmp	x0, #0x0
               	cset	x0, ne
               	cmp	w0, #0x0
               	cset	x0, eq
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x210
               	mov	x0, #0x30               // =48
               	add	x2, sp, #0x190
               	mov	x1, #0x0                // =0
               	adrp	x16, <addr>
               	ldr	q0, [x16, #0x160]
               	movi	v1.16b, #0x10
               	movi	v2.16b, #0x25
               	movi	v3.16b, #0xb
               	mul	v4.16b, v0.16b, v2.16b
               	add	v4.16b, v4.16b, v3.16b
               	str	q4, [x2, x1]
               	add	v0.16b, v0.16b, v1.16b
               	add	x1, x1, #0x10
               	cmp	x1, #0x30
               	b.ne	<addr>
               	cmp	w0, #0x3d
               	b.ge	<addr>
               	add	x1, sp, #0x190
               	mov	x17, #0x25              // =37
               	mul	x2, x0, x17
               	add	x2, x2, #0xb
               	strb	w2, [x1, x0]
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
               	add	sp, sp, #0x210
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
               	add	sp, sp, #0x210
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x3, #0x0                // =0
               	mov	x0, #0x3b78             // =15224
               	movk	x0, #0x82f6, lsl #16
               	mov	x1, #0x8320             // =33568
               	movk	x1, #0xedb8, lsl #16
               	add	x4, sp, #0x190
               	mov	x5, #0xffffffff         // =4294967295
               	mov	x6, x4
               	mov	x2, x3
               	cmp	w2, #0x8
               	b.lt	<addr>
               	ldr	x7, [x6]
               	mov	w5, w5
               	crc32x	w5, w5, x7
               	sub	x2, x2, #0x8
               	add	x6, x6, #0x8
               	cmp	w2, #0x8
               	b.ge	<addr>
               	cmp	w2, #0x4
               	b.lt	<addr>
               	ldr	w7, [x6]
               	mov	w5, w5
               	crc32w	w5, w5, w7
               	add	x6, x6, #0x4
               	sub	x2, x2, #0x4
               	cmp	w2, #0x2
               	b.lt	<addr>
               	ldrh	w7, [x6]
               	mov	w5, w5
               	crc32h	w5, w5, w7
               	add	x6, x6, #0x2
               	sub	x2, x2, #0x2
               	cbz	x2, <addr>
               	mov	w2, w5
               	ldrb	w5, [x6]
               	crc32b	w5, w2, w5
               	mov	x6, #0xffffffff         // =4294967295
               	mov	x2, #0x0                // =0
               	cmp	w2, w3
               	b.ge	<addr>
               	ldrb	w7, [x4, x2]
               	eor	x6, x6, x7
               	and	x7, x6, #0x1
               	neg	x7, x7
               	and	x7, x7, x1
               	eor	x6, x7, x6, lsr #1
               	and	x7, x6, #0x1
               	neg	x7, x7
               	and	x7, x7, x1
               	eor	x6, x7, x6, lsr #1
               	and	x7, x6, #0x1
               	neg	x7, x7
               	and	x7, x7, x1
               	eor	x6, x7, x6, lsr #1
               	and	x7, x6, #0x1
               	neg	x7, x7
               	and	x7, x7, x1
               	eor	x6, x7, x6, lsr #1
               	and	x7, x6, #0x1
               	neg	x7, x7
               	and	x7, x7, x1
               	eor	x6, x7, x6, lsr #1
               	and	x7, x6, #0x1
               	neg	x7, x7
               	and	x7, x7, x1
               	eor	x6, x7, x6, lsr #1
               	and	x7, x6, #0x1
               	neg	x7, x7
               	and	x7, x7, x1
               	eor	x6, x7, x6, lsr #1
               	and	x7, x6, #0x1
               	neg	x7, x7
               	and	x7, x7, x1
               	eor	x6, x7, x6, lsr #1
               	add	x2, x2, #0x1
               	cmp	w2, w3
               	b.lt	<addr>
               	cmp	w5, w6
               	b.ne	<addr>
               	mov	x5, #0xffffffff         // =4294967295
               	mov	x6, x4
               	mov	x2, x3
               	cmp	w2, #0x8
               	b.lt	<addr>
               	ldr	x7, [x6]
               	mov	w5, w5
               	crc32cx	w5, w5, x7
               	sub	x2, x2, #0x8
               	add	x6, x6, #0x8
               	cmp	w2, #0x8
               	b.ge	<addr>
               	cmp	w2, #0x4
               	b.lt	<addr>
               	ldr	w7, [x6]
               	mov	w5, w5
               	crc32cw	w5, w5, w7
               	add	x6, x6, #0x4
               	sub	x2, x2, #0x4
               	cmp	w2, #0x2
               	b.lt	<addr>
               	ldrh	w7, [x6]
               	mov	w5, w5
               	crc32ch	w5, w5, w7
               	add	x6, x6, #0x2
               	sub	x2, x2, #0x2
               	cbz	x2, <addr>
               	mov	w2, w5
               	ldrb	w5, [x6]
               	crc32cb	w5, w2, w5
               	mov	x6, #0xffffffff         // =4294967295
               	mov	x2, #0x0                // =0
               	cmp	w2, w3
               	b.ge	<addr>
               	ldrb	w7, [x4, x2]
               	eor	x6, x6, x7
               	and	x7, x6, #0x1
               	neg	x7, x7
               	and	x7, x7, x0
               	eor	x6, x7, x6, lsr #1
               	and	x7, x6, #0x1
               	neg	x7, x7
               	and	x7, x7, x0
               	eor	x6, x7, x6, lsr #1
               	and	x7, x6, #0x1
               	neg	x7, x7
               	and	x7, x7, x0
               	eor	x6, x7, x6, lsr #1
               	and	x7, x6, #0x1
               	neg	x7, x7
               	and	x7, x7, x0
               	eor	x6, x7, x6, lsr #1
               	and	x7, x6, #0x1
               	neg	x7, x7
               	and	x7, x7, x0
               	eor	x6, x7, x6, lsr #1
               	and	x7, x6, #0x1
               	neg	x7, x7
               	and	x7, x7, x0
               	eor	x6, x7, x6, lsr #1
               	and	x7, x6, #0x1
               	neg	x7, x7
               	and	x7, x7, x0
               	eor	x6, x7, x6, lsr #1
               	and	x7, x6, #0x1
               	neg	x7, x7
               	and	x7, x7, x0
               	eor	x6, x7, x6, lsr #1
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
               	add	sp, sp, #0x210
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x11, sp, #0x1d0
               	mov	x3, #0x0                // =0
               	mov	x0, #0x6380             // =25472
               	movk	x0, #0x6162, lsl #16
               	stp	xzr, xzr, [sp, #0x1d8]
               	stp	xzr, xzr, [sp, #0x1e8]
               	str	xzr, [sp, #0x1f8]
               	str	xzr, [sp, #0x200]
               	mov	x1, #0x1800000000       // =103079215104
               	str	x0, [sp, #0x1d0]
               	str	x1, [sp, #0x208]
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	q0, [x0]
               	mov	x2, #0xe1f0             // =57840
               	movk	x2, #0xc3d2, lsl #16
               	mov	x6, #0x3334             // =13108
               	movk	x6, #0x3333, lsl #16
               	adrp	x7, <addr>
               	add	x7, x7, <lo12>
               	add	x12, sp, #0x150
               	add	x13, sp, #0x140
               	add	x8, sp, #0x160
               	add	x9, sp, #0x150
               	add	x5, sp, #0x140
               	mov	x1, sp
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
               	str	q0, [sp, #0x160]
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
               	str	q0, [sp, #0x150]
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
               	str	q1, [sp, #0x150]
               	mov	x10, x9
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	q1, [x0]
               	add	v0.4s, v0.4s, v1.4s
               	stur	q0, [x29, #-0x98]
               	mov	x17, #0xe1f0            // =57840
               	movk	x17, #0xc3d2, lsl #16
               	add	x0, x2, x17
               	str	w0, [sp, #0x188]
               	mov	x1, v0.d[0]
               	mov	x17, #0x3e36            // =15926
               	movk	x17, #0xa999, lsl #16
               	movk	x17, #0x816a, lsl #32
               	movk	x17, #0x4706, lsl #48
               	eor	x1, x1, x17
               	mov	x2, v0.d[1]
               	mov	x17, #0x2571            // =9585
               	movk	x17, #0xba3e, lsl #16
               	movk	x17, #0xc26c, lsl #32
               	movk	x17, #0x7850, lsl #48
               	eor	x2, x2, x17
               	orr	x1, x1, x2
               	mov	w0, w0
               	mov	x17, #0xd89d            // =55453
               	movk	x17, #0x9cd0, lsl #16
               	eor	x0, x0, x17
               	orr	x0, x1, x0
               	cbz	x0, <addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x210
               	ldp	x29, x30, [sp], #0x10
               	ret
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x210
               	ldp	x29, x30, [sp], #0x10
               	ret
               	dmb	ish
               	isb
               	yield
               	mov	x0, #0x2a               // =42
               	add	sp, sp, #0x210
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x210
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x210
               	ldp	x29, x30, [sp], #0x10
               	ret
