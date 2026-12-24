
inline_byte_access_leaf.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x80
               	mov	x1, #0x40               // =64
               	mov	x2, sp
               	add	x3, sp, #0x40
               	mov	x0, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	mov	x4, #0x1                // =1
               	mov	v0.b[1], w4
               	mov	x4, #0x2                // =2
               	mov	v0.b[2], w4
               	mov	x4, #0x3                // =3
               	mov	v0.b[3], w4
               	mov	x4, #0x4                // =4
               	mov	v0.b[4], w4
               	mov	x4, #0x5                // =5
               	mov	v0.b[5], w4
               	mov	x4, #0x6                // =6
               	mov	v0.b[6], w4
               	mov	x4, #0x7                // =7
               	mov	v0.b[7], w4
               	mov	x4, #0x8                // =8
               	mov	v0.b[8], w4
               	mov	x4, #0x9                // =9
               	mov	v0.b[9], w4
               	mov	x4, #0xa                // =10
               	mov	v0.b[10], w4
               	mov	x4, #0xb                // =11
               	mov	v0.b[11], w4
               	mov	x4, #0xc                // =12
               	mov	v0.b[12], w4
               	mov	x4, #0xd                // =13
               	mov	v0.b[13], w4
               	mov	x4, #0xe                // =14
               	mov	v0.b[14], w4
               	mov	x4, #0xf                // =15
               	mov	v0.b[15], w4
               	movi	v2.16b, #0x10
               	movi	v3.16b, #0x7
               	movi	v4.16b, #0x1
               	movi	v1.2d, #0xffffffffffffffff
               	movi	v5.16b, #0xd
               	movi	v6.16b, #0x5
               	mul	v7.16b, v0.16b, v3.16b
               	add	v7.16b, v7.16b, v4.16b
               	and	v7.16b, v7.16b, v1.16b
               	add	x4, x2, x0
               	str	q7, [x4]
               	mul	v7.16b, v0.16b, v5.16b
               	add	v7.16b, v7.16b, v6.16b
               	and	v7.16b, v7.16b, v1.16b
               	add	x4, x3, x0
               	str	q7, [x4]
               	add	v0.16b, v0.16b, v2.16b
               	add	x0, x0, #0x10
               	cmp	x0, x1
               	b.ne	<addr>
               	add	x3, sp, #0x40
               	ldr	x0, [sp, #0x40]
               	rev	x1, x0
               	mov	x17, #0x5360            // =21344
               	movk	x17, #0x3946, lsl #16
               	movk	x17, #0x1f2c, lsl #32
               	movk	x17, #0x512, lsl #48
               	cmp	x1, x17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	w1, [sp, #0x40]
               	mov	x17, #0x1205            // =4613
               	movk	x17, #0x2c1f, lsl #16
               	cmp	w1, w17
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x4, sp
               	mov	x2, #0x201              // =513
               	movk	x2, #0x403, lsl #16
               	movk	x2, #0x605, lsl #32
               	movk	x2, #0x807, lsl #48
               	str	x2, [sp]
               	ldrb	w2, [sp]
               	cmp	w2, #0x1
               	b.ne	<addr>
               	ldrb	w2, [sp, #0x7]
               	cmp	w2, #0x8
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	rev	x0, x0
               	add	x0, x0, x1
               	mov	x17, #0x708             // =1800
               	movk	x17, #0x506, lsl #16
               	movk	x17, #0x304, lsl #32
               	movk	x17, #0x102, lsl #48
               	eor	x0, x0, x17
               	rev	x0, x0
               	str	x0, [sp]
               	ldr	x0, [sp, #0x8]
               	rev	x0, x0
               	ldr	x1, [sp, #0x48]
               	rev	x1, x1
               	ldr	w2, [sp, #0x44]
               	add	x1, x1, x2
               	eor	x0, x0, x1
               	rev	x0, x0
               	str	x0, [sp, #0x8]
               	ldr	x0, [sp, #0x10]
               	rev	x0, x0
               	ldr	x1, [sp, #0x50]
               	rev	x1, x1
               	ldr	w2, [sp, #0x48]
               	add	x1, x1, x2
               	eor	x0, x0, x1
               	rev	x0, x0
               	str	x0, [sp, #0x10]
               	ldr	x0, [sp, #0x18]
               	rev	x0, x0
               	ldr	x1, [sp, #0x58]
               	rev	x1, x1
               	ldr	w2, [sp, #0x4c]
               	add	x1, x1, x2
               	eor	x0, x0, x1
               	rev	x0, x0
               	str	x0, [sp, #0x18]
               	ldr	x0, [sp, #0x20]
               	rev	x0, x0
               	ldr	x1, [sp, #0x60]
               	rev	x1, x1
               	ldr	w2, [sp, #0x50]
               	add	x1, x1, x2
               	eor	x0, x0, x1
               	rev	x0, x0
               	str	x0, [sp, #0x20]
               	ldr	x0, [sp, #0x28]
               	rev	x0, x0
               	ldr	x1, [sp, #0x68]
               	rev	x1, x1
               	ldr	w2, [sp, #0x54]
               	add	x1, x1, x2
               	eor	x0, x0, x1
               	rev	x0, x0
               	str	x0, [sp, #0x28]
               	ldr	x0, [sp, #0x30]
               	rev	x0, x0
               	ldr	x1, [sp, #0x70]
               	rev	x1, x1
               	ldr	w2, [sp, #0x58]
               	add	x1, x1, x2
               	eor	x0, x0, x1
               	rev	x0, x0
               	str	x0, [sp, #0x30]
               	ldr	x0, [sp, #0x38]
               	rev	x0, x0
               	ldr	x1, [sp, #0x78]
               	rev	x1, x1
               	ldr	w2, [sp, #0x5c]
               	add	x1, x1, x2
               	eor	x0, x0, x1
               	rev	x0, x0
               	str	x0, [sp, #0x38]
               	ldr	x0, [sp]
               	rev	x0, x0
               	mov	x17, #0x626d            // =25197
               	movk	x17, #0x6063, lsl #16
               	movk	x17, #0x1c28, lsl #32
               	movk	x17, #0x410, lsl #48
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x2, #0x1                // =1
               	mov	x1, #0x7                // =7
               	lsl	x0, x2, #3
               	mul	x5, x0, x1
               	add	x5, x5, #0x1
               	and	x5, x5, #0xff
               	add	x6, x0, #0x1
               	mul	x6, x6, x1
               	add	x6, x6, #0x1
               	and	x6, x6, #0xff
               	orr	x5, x6, x5, lsl #8
               	add	x6, x0, #0x2
               	mul	x6, x6, x1
               	add	x6, x6, #0x1
               	and	x6, x6, #0xff
               	orr	x5, x6, x5, lsl #8
               	add	x6, x0, #0x3
               	mul	x6, x6, x1
               	add	x6, x6, #0x1
               	and	x6, x6, #0xff
               	orr	x5, x6, x5, lsl #8
               	add	x6, x0, #0x4
               	mul	x6, x6, x1
               	add	x6, x6, #0x1
               	and	x6, x6, #0xff
               	orr	x5, x6, x5, lsl #8
               	add	x6, x0, #0x5
               	mul	x6, x6, x1
               	add	x6, x6, #0x1
               	and	x6, x6, #0xff
               	orr	x5, x6, x5, lsl #8
               	add	x6, x0, #0x6
               	mul	x6, x6, x1
               	add	x6, x6, #0x1
               	and	x6, x6, #0xff
               	orr	x5, x6, x5, lsl #8
               	add	x6, x0, #0x7
               	mul	x6, x6, x1
               	add	x6, x6, #0x1
               	and	x6, x6, #0xff
               	orr	x5, x6, x5, lsl #8
               	add	x6, x3, x0
               	ldr	x6, [x6]
               	rev	x6, x6
               	add	x7, x3, x2, lsl #2
               	ldr	w7, [x7]
               	add	x0, x4, x0
               	ldr	x0, [x0]
               	rev	x0, x0
               	add	x6, x6, x7
               	eor	x5, x5, x6
               	cmp	x0, x5
               	b.ne	<addr>
               	add	x2, x2, #0x1
               	cmp	w2, #0x8
               	b.lo	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
