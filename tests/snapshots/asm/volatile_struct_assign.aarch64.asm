
volatile_struct_assign.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x10
               	mov	x0, #0x3                // =3
               	movk	x0, #0x4, lsl #32
               	stur	x0, [x29, #-0x10]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldur	w1, [x29, #-0x10]
               	str	w1, [x0]
               	ldur	w2, [x29, #-0xc]
               	str	w2, [x0, #0x4]
               	cmp	w1, #0x3
               	b.ne	<addr>
               	mov	x1, x2
               	cmp	w1, #0x4
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0x5                // =5
               	mov	x2, #0x5                // =5
               	movk	x2, #0x6, lsl #32
               	mov	x3, #0x6                // =6
               	str	x2, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	w1, [x0]
               	str	w3, [x0, #0x4]
               	ldrsw	x1, [x0]
               	cmp	w1, #0x5
               	b.ne	<addr>
               	ldrsw	x0, [x0, #0x4]
               	cmp	w0, #0x6
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	sub	x0, x29, #0x8
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldur	w0, [x29, #-0x8]
               	ldur	w1, [x29, #-0x4]
               	cmp	w0, #0x7
               	b.ne	<addr>
               	cmp	w1, #0x8
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0x400              // =1024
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
               	mov	x1, #0x4243             // =16963
               	movk	x1, #0xf, lsl #16
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mul	x3, x0, x1
               	sub	x3, x3, #0x5
               	str	x3, [x2, x0, lsl #3]
               	add	x3, x0, #0x1
               	mul	x4, x3, x1
               	sub	x4, x4, #0x5
               	str	x4, [x2, x3, lsl #3]
               	add	x3, x0, #0x2
               	mul	x4, x3, x1
               	sub	x4, x4, #0x5
               	str	x4, [x2, x3, lsl #3]
               	add	x3, x0, #0x3
               	mul	x4, x3, x1
               	sub	x4, x4, #0x5
               	str	x4, [x2, x3, lsl #3]
               	add	x0, x0, #0x4
               	cmp	w0, #0x100
               	b.lt	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	mov	x0, #0x0                // =0
               	add	x4, x2, x0
               	ldrb	w4, [x4]
               	add	x5, x3, x0
               	strb	w4, [x5]
               	add	x0, x0, #0x1
               	cmp	w0, #0x400
               	b.lo	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	add	x3, x2, x0
               	ldrb	w3, [x3]
               	add	x4, x1, x0
               	strb	w3, [x4]
               	add	x0, x0, #0x1
               	cmp	w0, #0x400
               	b.lo	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x0, #0x0                // =0
               	add	x5, x2, x0
               	ldr	x5, [x5]
               	add	x6, x4, x0
               	str	x5, [x6]
               	add	x0, x0, #0x8
               	cmp	w0, #0x800
               	b.lo	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	add	x4, x2, x0
               	ldr	x4, [x4]
               	add	x5, x3, x0
               	str	x4, [x5]
               	add	x0, x0, #0x8
               	cmp	w0, #0x800
               	b.lo	<addr>
               	mov	x0, #0x0                // =0
               	mov	x4, #0x7                // =7
               	ldrb	w2, [x1, x0]
               	mul	x3, x0, x4
               	add	x3, x3, #0x1
               	and	x3, x3, #0xff
               	cmp	w2, w3
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x400
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	mov	x1, #0x4243             // =16963
               	movk	x1, #0xf, lsl #16
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	ldr	x3, [x2, x0, lsl #3]
               	mul	x4, x0, x1
               	sub	x4, x4, #0x5
               	cmp	x3, x4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x100
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
