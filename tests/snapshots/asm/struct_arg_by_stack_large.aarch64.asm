
struct_arg_by_stack_large.aarch64:	file format elf64-littleaarch64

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

<check_24584>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	mov	x16, #0x6               // =6
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x16, x16, #0x1
               	b.ne	<addr>
               	sub	sp, sp, #0x10
               	add	x2, sp, #0x8
               	mov	x16, x2
               	mov	x17, #0x6000            // =24576
               	add	x17, x1, x17
               	ldp	x9, x10, [x1], #0x10
               	stp	x9, x10, [x16], #0x10
               	cmp	x1, x17
               	b.ne	<addr>
               	ldr	x9, [x1]
               	str	x9, [x16]
               	mov	x0, #0x0                // =0
               	mov	x1, #0x7                // =7
               	mov	x4, #0x6008             // =24584
               	mov	x3, x0
               	ldrb	w5, [x2, x0]
               	mul	x6, x0, x1
               	add	x6, x6, #0x4
               	and	x6, x6, #0xff
               	cmp	w5, w6
               	cset	x5, ne
               	add	x5, x3, x5
               	add	x3, x0, #0x1
               	ldrb	w6, [x2, x3]
               	mul	x3, x3, x1
               	add	x3, x3, #0x4
               	and	x3, x3, #0xff
               	cmp	w6, w3
               	cset	x3, ne
               	add	x5, x5, x3
               	add	x3, x0, #0x2
               	ldrb	w6, [x2, x3]
               	mul	x3, x3, x1
               	add	x3, x3, #0x4
               	and	x3, x3, #0xff
               	cmp	w6, w3
               	cset	x3, ne
               	add	x5, x5, x3
               	add	x3, x0, #0x3
               	ldrb	w6, [x2, x3]
               	mul	x3, x3, x1
               	add	x3, x3, #0x4
               	and	x3, x3, #0xff
               	cmp	w6, w3
               	cset	x3, ne
               	add	x3, x5, x3
               	add	x0, x0, #0x4
               	cmp	w0, w4
               	b.lo	<addr>
               	add	x0, sp, #0x8
               	ldrb	w1, [sp, #0x8]
               	eor	x1, x1, #0xff
               	strb	w1, [sp, #0x8]
               	mov	x17, #0x6007            // =24583
               	add	x0, x0, x17
               	ldrb	w1, [x0]
               	eor	x1, x1, #0xff
               	strb	w1, [x0]
               	mov	x0, x3
               	add	sp, sp, #0x6, lsl #12   // =0x6000
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	mov	x16, #0x6               // =6
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x16, x16, #0x1
               	b.ne	<addr>
               	sub	sp, sp, #0x800
               	str	x20, [sp]
               	mov	x1, #0x100              // =256
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	mov	x3, #0x1                // =1
               	mov	v0.b[1], w3
               	mov	x3, #0x2                // =2
               	mov	v0.b[2], w3
               	mov	x3, #0x3                // =3
               	mov	v0.b[3], w3
               	mov	x3, #0x4                // =4
               	mov	v0.b[4], w3
               	mov	x3, #0x5                // =5
               	mov	v0.b[5], w3
               	mov	x3, #0x6                // =6
               	mov	v0.b[6], w3
               	mov	x3, #0x7                // =7
               	mov	v0.b[7], w3
               	mov	x3, #0x8                // =8
               	mov	v0.b[8], w3
               	mov	x3, #0x9                // =9
               	mov	v0.b[9], w3
               	mov	x3, #0xa                // =10
               	mov	v0.b[10], w3
               	mov	x3, #0xb                // =11
               	mov	v0.b[11], w3
               	mov	x3, #0xc                // =12
               	mov	v0.b[12], w3
               	mov	x3, #0xd                // =13
               	mov	v0.b[13], w3
               	mov	x3, #0xe                // =14
               	mov	v0.b[14], w3
               	mov	x3, #0xf                // =15
               	mov	v0.b[15], w3
               	movi	v1.16b, #0x10
               	movi	v2.16b, #0x7
               	movi	v3.16b, #0x1
               	movi	v4.2d, #0xffffffffffffffff
               	mul	v5.16b, v0.16b, v2.16b
               	add	v5.16b, v5.16b, v3.16b
               	and	v5.16b, v5.16b, v4.16b
               	add	x3, x2, x0
               	str	q5, [x3]
               	add	v0.16b, v0.16b, v1.16b
               	add	x0, x0, #0x10
               	cmp	x0, x1
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	mov	x1, #0x12c              // =300
               	mov	x2, #0x7                // =7
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	cmp	w1, #0x20
               	b.lo	<addr>
               	and	x0, x1, #0xfffffffffffffff0
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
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
               	movi	v2.16b, #0x7
               	movi	v3.16b, #0x2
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
               	cmp	w0, #0x12c
               	b.hs	<addr>
               	mul	x1, x0, x2
               	add	x1, x1, #0x2
               	and	x1, x1, #0xff
               	strb	w1, [x3, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x12c
               	b.lo	<addr>
               	mov	x0, #0x0                // =0
               	mov	x1, #0x3e9              // =1001
               	mov	x2, #0x7                // =7
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	cmp	w1, #0x20
               	b.lo	<addr>
               	and	x0, x1, #0xfffffffffffffff0
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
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
               	movi	v2.16b, #0x7
               	movi	v3.16b, #0x3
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
               	cmp	w0, #0x3e9
               	b.hs	<addr>
               	mul	x1, x0, x2
               	add	x1, x1, #0x3
               	and	x1, x1, #0xff
               	strb	w1, [x3, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3e9
               	b.lo	<addr>
               	mov	x0, #0x0                // =0
               	mov	x2, #0x6008             // =24584
               	mov	x3, #0x7                // =7
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	cmp	w2, #0x20
               	b.lo	<addr>
               	and	x0, x2, #0xfffffffffffffff0
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	mov	x6, #0x1                // =1
               	mov	v0.b[1], w6
               	mov	x6, #0x2                // =2
               	mov	v0.b[2], w6
               	mov	x6, #0x3                // =3
               	mov	v0.b[3], w6
               	mov	x6, #0x4                // =4
               	mov	v0.b[4], w6
               	mov	x6, #0x5                // =5
               	mov	v0.b[5], w6
               	mov	x6, #0x6                // =6
               	mov	v0.b[6], w6
               	mov	x6, #0x7                // =7
               	mov	v0.b[7], w6
               	mov	x6, #0x8                // =8
               	mov	v0.b[8], w6
               	mov	x6, #0x9                // =9
               	mov	v0.b[9], w6
               	mov	x6, #0xa                // =10
               	mov	v0.b[10], w6
               	mov	x6, #0xb                // =11
               	mov	v0.b[11], w6
               	mov	x6, #0xc                // =12
               	mov	v0.b[12], w6
               	mov	x6, #0xd                // =13
               	mov	v0.b[13], w6
               	mov	x6, #0xe                // =14
               	mov	v0.b[14], w6
               	mov	x6, #0xf                // =15
               	mov	v0.b[15], w6
               	movi	v1.16b, #0x10
               	movi	v2.16b, #0x7
               	movi	v3.16b, #0x4
               	movi	v4.2d, #0xffffffffffffffff
               	mul	v5.16b, v0.16b, v2.16b
               	add	v5.16b, v5.16b, v3.16b
               	and	v5.16b, v5.16b, v4.16b
               	add	x6, x5, x1
               	str	q5, [x6]
               	add	v0.16b, v0.16b, v1.16b
               	add	x1, x1, #0x10
               	cmp	x1, x0
               	b.ne	<addr>
               	cmp	w0, w2
               	b.hs	<addr>
               	mul	x1, x0, x3
               	add	x1, x1, #0x4
               	and	x1, x1, #0xff
               	strb	w1, [x4, x0]
               	add	x0, x0, #0x1
               	cmp	w0, w2
               	b.lo	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x0, sp, #0x308
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldp	x16, x17, [x1, #0x40]
               	stp	x16, x17, [x0, #0x40]
               	ldp	x16, x17, [x1, #0x50]
               	stp	x16, x17, [x0, #0x50]
               	ldp	x16, x17, [x1, #0x60]
               	stp	x16, x17, [x0, #0x60]
               	ldp	x16, x17, [x1, #0x70]
               	stp	x16, x17, [x0, #0x70]
               	ldp	x16, x17, [x1, #0x80]
               	stp	x16, x17, [x0, #0x80]
               	ldp	x16, x17, [x1, #0x90]
               	stp	x16, x17, [x0, #0x90]
               	ldp	x16, x17, [x1, #0xa0]
               	stp	x16, x17, [x0, #0xa0]
               	ldp	x16, x17, [x1, #0xb0]
               	stp	x16, x17, [x0, #0xb0]
               	ldp	x16, x17, [x1, #0xc0]
               	stp	x16, x17, [x0, #0xc0]
               	ldp	x16, x17, [x1, #0xd0]
               	stp	x16, x17, [x0, #0xd0]
               	ldp	x16, x17, [x1, #0xe0]
               	stp	x16, x17, [x0, #0xe0]
               	ldp	x16, x17, [x1, #0xf0]
               	stp	x16, x17, [x0, #0xf0]
               	add	x1, sp, #0x6f8
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	ldp	x16, x17, [x0, #0x40]
               	stp	x16, x17, [x1, #0x40]
               	ldp	x16, x17, [x0, #0x50]
               	stp	x16, x17, [x1, #0x50]
               	ldp	x16, x17, [x0, #0x60]
               	stp	x16, x17, [x1, #0x60]
               	ldp	x16, x17, [x0, #0x70]
               	stp	x16, x17, [x1, #0x70]
               	ldp	x16, x17, [x0, #0x80]
               	stp	x16, x17, [x1, #0x80]
               	ldp	x16, x17, [x0, #0x90]
               	stp	x16, x17, [x1, #0x90]
               	ldp	x16, x17, [x0, #0xa0]
               	stp	x16, x17, [x1, #0xa0]
               	ldp	x16, x17, [x0, #0xb0]
               	stp	x16, x17, [x1, #0xb0]
               	ldp	x16, x17, [x0, #0xc0]
               	stp	x16, x17, [x1, #0xc0]
               	ldp	x16, x17, [x0, #0xd0]
               	stp	x16, x17, [x1, #0xd0]
               	ldp	x16, x17, [x0, #0xe0]
               	stp	x16, x17, [x1, #0xe0]
               	ldp	x16, x17, [x0, #0xf0]
               	stp	x16, x17, [x1, #0xf0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0x7                // =7
               	mov	x3, x0
               	ldrb	w4, [x1, x0]
               	mul	x5, x0, x2
               	add	x5, x5, #0x1
               	and	x5, x5, #0xff
               	cmp	w4, w5
               	cset	x4, ne
               	add	x4, x3, x4
               	add	x3, x0, #0x1
               	ldrb	w5, [x1, x3]
               	mul	x3, x3, x2
               	add	x3, x3, #0x1
               	and	x3, x3, #0xff
               	cmp	w5, w3
               	cset	x3, ne
               	add	x4, x4, x3
               	add	x3, x0, #0x2
               	ldrb	w5, [x1, x3]
               	mul	x3, x3, x2
               	add	x3, x3, #0x1
               	and	x3, x3, #0xff
               	cmp	w5, w3
               	cset	x3, ne
               	add	x4, x4, x3
               	add	x3, x0, #0x3
               	ldrb	w5, [x1, x3]
               	mul	x3, x3, x2
               	add	x3, x3, #0x1
               	and	x3, x3, #0xff
               	cmp	w5, w3
               	cset	x3, ne
               	add	x3, x4, x3
               	add	x0, x0, #0x4
               	cmp	w0, #0x100
               	b.lo	<addr>
               	ldrb	w0, [sp, #0x6f8]
               	eor	x0, x0, #0xff
               	strb	w0, [sp, #0x6f8]
               	ldrb	w0, [sp, #0x7f7]
               	eor	x0, x0, #0xff
               	strb	w0, [sp, #0x7f7]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x0, sp, #0x2d8
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldp	x16, x17, [x1, #0x40]
               	stp	x16, x17, [x0, #0x40]
               	ldp	x16, x17, [x1, #0x50]
               	stp	x16, x17, [x0, #0x50]
               	ldp	x16, x17, [x1, #0x60]
               	stp	x16, x17, [x0, #0x60]
               	ldp	x16, x17, [x1, #0x70]
               	stp	x16, x17, [x0, #0x70]
               	ldp	x16, x17, [x1, #0x80]
               	stp	x16, x17, [x0, #0x80]
               	ldp	x16, x17, [x1, #0x90]
               	stp	x16, x17, [x0, #0x90]
               	ldp	x16, x17, [x1, #0xa0]
               	stp	x16, x17, [x0, #0xa0]
               	ldp	x16, x17, [x1, #0xb0]
               	stp	x16, x17, [x0, #0xb0]
               	ldp	x16, x17, [x1, #0xc0]
               	stp	x16, x17, [x0, #0xc0]
               	ldp	x16, x17, [x1, #0xd0]
               	stp	x16, x17, [x0, #0xd0]
               	ldp	x16, x17, [x1, #0xe0]
               	stp	x16, x17, [x0, #0xe0]
               	ldp	x16, x17, [x1, #0xf0]
               	stp	x16, x17, [x0, #0xf0]
               	ldp	x16, x17, [x1, #0x100]
               	stp	x16, x17, [x0, #0x100]
               	ldp	x16, x17, [x1, #0x110]
               	stp	x16, x17, [x0, #0x110]
               	ldr	x16, [x1, #0x120]
               	str	x16, [x0, #0x120]
               	ldr	w16, [x1, #0x128]
               	str	w16, [x0, #0x128]
               	add	x1, sp, #0x6c8
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	ldp	x16, x17, [x0, #0x40]
               	stp	x16, x17, [x1, #0x40]
               	ldp	x16, x17, [x0, #0x50]
               	stp	x16, x17, [x1, #0x50]
               	ldp	x16, x17, [x0, #0x60]
               	stp	x16, x17, [x1, #0x60]
               	ldp	x16, x17, [x0, #0x70]
               	stp	x16, x17, [x1, #0x70]
               	ldp	x16, x17, [x0, #0x80]
               	stp	x16, x17, [x1, #0x80]
               	ldp	x16, x17, [x0, #0x90]
               	stp	x16, x17, [x1, #0x90]
               	ldp	x16, x17, [x0, #0xa0]
               	stp	x16, x17, [x1, #0xa0]
               	ldp	x16, x17, [x0, #0xb0]
               	stp	x16, x17, [x1, #0xb0]
               	ldp	x16, x17, [x0, #0xc0]
               	stp	x16, x17, [x1, #0xc0]
               	ldp	x16, x17, [x0, #0xd0]
               	stp	x16, x17, [x1, #0xd0]
               	ldp	x16, x17, [x0, #0xe0]
               	stp	x16, x17, [x1, #0xe0]
               	ldp	x16, x17, [x0, #0xf0]
               	stp	x16, x17, [x1, #0xf0]
               	ldp	x16, x17, [x0, #0x100]
               	stp	x16, x17, [x1, #0x100]
               	ldp	x16, x17, [x0, #0x110]
               	stp	x16, x17, [x1, #0x110]
               	ldr	x16, [x0, #0x120]
               	str	x16, [x1, #0x120]
               	ldr	w16, [x0, #0x128]
               	str	w16, [x1, #0x128]
               	mov	x0, #0x0                // =0
               	mov	x2, #0x7                // =7
               	mov	x4, x0
               	ldrb	w5, [x1, x0]
               	mul	x6, x0, x2
               	add	x6, x6, #0x2
               	and	x6, x6, #0xff
               	cmp	w5, w6
               	cset	x5, ne
               	add	x5, x4, x5
               	add	x4, x0, #0x1
               	ldrb	w6, [x1, x4]
               	mul	x4, x4, x2
               	add	x4, x4, #0x2
               	and	x4, x4, #0xff
               	cmp	w6, w4
               	cset	x4, ne
               	add	x5, x5, x4
               	add	x4, x0, #0x2
               	ldrb	w6, [x1, x4]
               	mul	x4, x4, x2
               	add	x4, x4, #0x2
               	and	x4, x4, #0xff
               	cmp	w6, w4
               	cset	x4, ne
               	add	x5, x5, x4
               	add	x4, x0, #0x3
               	ldrb	w6, [x1, x4]
               	mul	x4, x4, x2
               	add	x4, x4, #0x2
               	and	x4, x4, #0xff
               	cmp	w6, w4
               	cset	x4, ne
               	add	x4, x5, x4
               	add	x0, x0, #0x4
               	cmp	w0, #0x12c
               	b.lo	<addr>
               	ldrb	w0, [sp, #0x6c8]
               	eor	x0, x0, #0xff
               	strb	w0, [sp, #0x6c8]
               	ldrb	w0, [sp, #0x7f3]
               	eor	x0, x0, #0xff
               	strb	w0, [sp, #0x7f3]
               	add	x6, x3, x4
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x0, sp, #0x18
               	mov	x16, x0
               	add	x17, x1, #0x3e0
               	ldp	x9, x10, [x1], #0x10
               	stp	x9, x10, [x16], #0x10
               	cmp	x1, x17
               	b.ne	<addr>
               	ldr	x9, [x1]
               	str	x9, [x16]
               	ldrb	w9, [x1, #0x8]
               	strb	w9, [x16, #0x8]
               	add	x2, sp, #0x408
               	mov	x16, x2
               	add	x17, x0, #0x3e0
               	ldp	x9, x10, [x0], #0x10
               	stp	x9, x10, [x16], #0x10
               	cmp	x0, x17
               	b.ne	<addr>
               	ldr	x9, [x0]
               	str	x9, [x16]
               	ldrb	w9, [x0, #0x8]
               	strb	w9, [x16, #0x8]
               	mov	x0, #0x0                // =0
               	mov	x3, #0x7                // =7
               	mov	x1, x0
               	ldrb	w4, [x2, x0]
               	mul	x5, x0, x3
               	add	x5, x5, #0x3
               	and	x5, x5, #0xff
               	cmp	w4, w5
               	cset	x4, ne
               	add	x1, x1, x4
               	add	x0, x0, #0x1
               	cmp	w0, #0x3e9
               	b.lo	<addr>
               	ldrb	w0, [sp, #0x408]
               	eor	x0, x0, #0xff
               	strb	w0, [sp, #0x408]
               	ldrb	w0, [sp, #0x7f0]
               	eor	x0, x0, #0xff
               	strb	w0, [sp, #0x7f0]
               	add	x20, x6, x1
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0x7f8
               	mov	x16, x1
               	mov	x17, #0x6000            // =24576
               	add	x17, x0, x17
               	ldp	x9, x10, [x0], #0x10
               	stp	x9, x10, [x16], #0x10
               	cmp	x0, x17
               	b.ne	<addr>
               	ldr	x9, [x0]
               	str	x9, [x16]
               	mov	x0, #0x4                // =4
               	mov	x2, #0x5                // =5
               	bl	<addr>
               	add	x6, x20, x0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x0, sp, #0x18
               	mov	x16, x0
               	add	x17, x1, #0x3e0
               	ldp	x9, x10, [x1], #0x10
               	stp	x9, x10, [x16], #0x10
               	cmp	x1, x17
               	b.ne	<addr>
               	ldr	x9, [x1]
               	str	x9, [x16]
               	ldrb	w9, [x1, #0x8]
               	strb	w9, [x16, #0x8]
               	add	x2, sp, #0x408
               	mov	x16, x2
               	add	x17, x0, #0x3e0
               	ldp	x9, x10, [x0], #0x10
               	stp	x9, x10, [x16], #0x10
               	cmp	x0, x17
               	b.ne	<addr>
               	ldr	x9, [x0]
               	str	x9, [x16]
               	ldrb	w9, [x0, #0x8]
               	strb	w9, [x16, #0x8]
               	mov	x0, #0x0                // =0
               	mov	x3, #0x7                // =7
               	mov	x1, x0
               	ldrb	w4, [x2, x0]
               	mul	x5, x0, x3
               	add	x5, x5, #0x3
               	and	x5, x5, #0xff
               	cmp	w4, w5
               	cset	x4, ne
               	add	x1, x1, x4
               	add	x0, x0, #0x1
               	cmp	w0, #0x3e9
               	b.lo	<addr>
               	ldrb	w0, [sp, #0x408]
               	eor	x0, x0, #0xff
               	strb	w0, [sp, #0x408]
               	ldrb	w0, [sp, #0x7f0]
               	eor	x0, x0, #0xff
               	strb	w0, [sp, #0x7f0]
               	add	x7, x6, x1
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x7                // =7
               	mov	x0, #0x0                // =0
               	mov	x3, x0
               	ldrb	w4, [x1, x0]
               	mul	x5, x0, x2
               	add	x5, x5, #0x1
               	and	x5, x5, #0xff
               	cmp	w4, w5
               	cset	x4, ne
               	add	x4, x3, x4
               	add	x3, x0, #0x1
               	ldrb	w5, [x1, x3]
               	mul	x3, x3, x2
               	add	x3, x3, #0x1
               	and	x3, x3, #0xff
               	cmp	w5, w3
               	cset	x3, ne
               	add	x4, x4, x3
               	add	x3, x0, #0x2
               	ldrb	w5, [x1, x3]
               	mul	x3, x3, x2
               	add	x3, x3, #0x1
               	and	x3, x3, #0xff
               	cmp	w5, w3
               	cset	x3, ne
               	add	x4, x4, x3
               	add	x3, x0, #0x3
               	ldrb	w5, [x1, x3]
               	mul	x3, x3, x2
               	add	x3, x3, #0x1
               	and	x3, x3, #0xff
               	cmp	w5, w3
               	cset	x3, ne
               	add	x3, x4, x3
               	add	x0, x0, #0x4
               	cmp	w0, #0x100
               	b.lo	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x7                // =7
               	mov	x0, #0x0                // =0
               	mov	x4, x0
               	ldrb	w5, [x1, x0]
               	mul	x6, x0, x2
               	add	x6, x6, #0x2
               	and	x6, x6, #0xff
               	cmp	w5, w6
               	cset	x5, ne
               	add	x5, x4, x5
               	add	x4, x0, #0x1
               	ldrb	w6, [x1, x4]
               	mul	x4, x4, x2
               	add	x4, x4, #0x2
               	and	x4, x4, #0xff
               	cmp	w6, w4
               	cset	x4, ne
               	add	x5, x5, x4
               	add	x4, x0, #0x2
               	ldrb	w6, [x1, x4]
               	mul	x4, x4, x2
               	add	x4, x4, #0x2
               	and	x4, x4, #0xff
               	cmp	w6, w4
               	cset	x4, ne
               	add	x5, x5, x4
               	add	x4, x0, #0x3
               	ldrb	w6, [x1, x4]
               	mul	x4, x4, x2
               	add	x4, x4, #0x2
               	and	x4, x4, #0xff
               	cmp	w6, w4
               	cset	x4, ne
               	add	x4, x5, x4
               	add	x0, x0, #0x4
               	cmp	w0, #0x12c
               	b.lo	<addr>
               	add	x0, x3, x4
               	add	x8, x7, x0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x7                // =7
               	mov	x0, #0x0                // =0
               	mov	x3, x0
               	ldrb	w4, [x1, x0]
               	mul	x5, x0, x2
               	add	x5, x5, #0x3
               	and	x5, x5, #0xff
               	cmp	w4, w5
               	cset	x4, ne
               	add	x3, x3, x4
               	add	x0, x0, #0x1
               	cmp	w0, #0x3e9
               	b.lo	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x7                // =7
               	mov	x5, #0x6008             // =24584
               	mov	x0, #0x0                // =0
               	mov	x4, x0
               	ldrb	w6, [x1, x0]
               	mul	x7, x0, x2
               	add	x7, x7, #0x4
               	and	x7, x7, #0xff
               	cmp	w6, w7
               	cset	x6, ne
               	add	x6, x4, x6
               	add	x4, x0, #0x1
               	ldrb	w7, [x1, x4]
               	mul	x4, x4, x2
               	add	x4, x4, #0x4
               	and	x4, x4, #0xff
               	cmp	w7, w4
               	cset	x4, ne
               	add	x6, x6, x4
               	add	x4, x0, #0x2
               	ldrb	w7, [x1, x4]
               	mul	x4, x4, x2
               	add	x4, x4, #0x4
               	and	x4, x4, #0xff
               	cmp	w7, w4
               	cset	x4, ne
               	add	x6, x6, x4
               	add	x4, x0, #0x3
               	ldrb	w7, [x1, x4]
               	mul	x4, x4, x2
               	add	x4, x4, #0x4
               	and	x4, x4, #0xff
               	cmp	w7, w4
               	cset	x4, ne
               	add	x4, x6, x4
               	add	x0, x0, #0x4
               	cmp	w0, w5
               	b.lo	<addr>
               	add	x0, x3, x4
               	add	x0, x8, x0
               	cmp	w0, #0x0
               	cset	x0, ne
               	ldr	x20, [sp]
               	add	sp, sp, #0x6, lsl #12   // =0x6000
               	add	sp, sp, #0x800
               	ldp	x29, x30, [sp], #0x10
               	ret
