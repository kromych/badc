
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
               	sub	x2, x29, #0x80
               	sub	x3, x29, #0x40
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
               	sub	x3, x29, #0x40
               	ldur	x0, [x29, #-0x40]
               	rev	x0, x0
               	mov	x17, #0x5360            // =21344
               	movk	x17, #0x3946, lsl #16
               	movk	x17, #0x1f2c, lsl #32
               	movk	x17, #0x512, lsl #48
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldur	w0, [x29, #-0x40]
               	mov	x17, #0x1205            // =4613
               	movk	x17, #0x2c1f, lsl #16
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	sub	x4, x29, #0x80
               	mov	x0, #0x201              // =513
               	movk	x0, #0x403, lsl #16
               	movk	x0, #0x605, lsl #32
               	movk	x0, #0x807, lsl #48
               	stur	x0, [x29, #-0x80]
               	ldurb	w0, [x29, #-0x80]
               	cmp	w0, #0x1
               	b.ne	<addr>
               	ldurb	w0, [x29, #-0x79]
               	cmp	w0, #0x8
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldur	x0, [x29, #-0x40]
               	rev	x0, x0
               	ldur	w1, [x29, #-0x40]
               	add	x0, x0, x1
               	mov	x17, #0x708             // =1800
               	movk	x17, #0x506, lsl #16
               	movk	x17, #0x304, lsl #32
               	movk	x17, #0x102, lsl #48
               	eor	x0, x0, x17
               	rev	x0, x0
               	stur	x0, [x29, #-0x80]
               	ldur	x0, [x29, #-0x78]
               	rev	x0, x0
               	ldur	x1, [x29, #-0x38]
               	rev	x1, x1
               	ldur	w2, [x29, #-0x3c]
               	add	x1, x1, x2
               	eor	x0, x0, x1
               	rev	x0, x0
               	stur	x0, [x29, #-0x78]
               	ldur	x0, [x29, #-0x70]
               	rev	x0, x0
               	ldur	x1, [x29, #-0x30]
               	rev	x1, x1
               	ldur	w2, [x29, #-0x38]
               	add	x1, x1, x2
               	eor	x0, x0, x1
               	rev	x0, x0
               	stur	x0, [x29, #-0x70]
               	ldur	x0, [x29, #-0x68]
               	rev	x0, x0
               	ldur	x1, [x29, #-0x28]
               	rev	x1, x1
               	ldur	w2, [x29, #-0x34]
               	add	x1, x1, x2
               	eor	x0, x0, x1
               	rev	x0, x0
               	stur	x0, [x29, #-0x68]
               	ldur	x0, [x29, #-0x60]
               	rev	x0, x0
               	ldur	x1, [x29, #-0x20]
               	rev	x1, x1
               	ldur	w2, [x29, #-0x30]
               	add	x1, x1, x2
               	eor	x0, x0, x1
               	rev	x0, x0
               	stur	x0, [x29, #-0x60]
               	ldur	x0, [x29, #-0x58]
               	rev	x0, x0
               	ldur	x1, [x29, #-0x18]
               	rev	x1, x1
               	ldur	w2, [x29, #-0x2c]
               	add	x1, x1, x2
               	eor	x0, x0, x1
               	rev	x0, x0
               	stur	x0, [x29, #-0x58]
               	ldur	x0, [x29, #-0x50]
               	rev	x0, x0
               	ldur	x1, [x29, #-0x10]
               	rev	x1, x1
               	ldur	w2, [x29, #-0x28]
               	add	x1, x1, x2
               	eor	x0, x0, x1
               	rev	x0, x0
               	stur	x0, [x29, #-0x50]
               	ldur	x0, [x29, #-0x48]
               	rev	x0, x0
               	ldur	x1, [x29, #-0x8]
               	rev	x1, x1
               	ldur	w2, [x29, #-0x24]
               	add	x1, x1, x2
               	eor	x0, x0, x1
               	rev	x0, x0
               	stur	x0, [x29, #-0x48]
               	ldur	x0, [x29, #-0x80]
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
