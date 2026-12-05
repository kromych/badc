
vector_register_chain.aarch64:	file format elf64-littleaarch64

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

<block_sum>:
               	ldrb	w1, [x0]
               	ldrb	w2, [x0, #0x1]
               	add	x1, x1, x2
               	ldrb	w2, [x0, #0x2]
               	add	x1, x1, x2
               	ldrb	w2, [x0, #0x3]
               	add	x1, x1, x2
               	ldrb	w2, [x0, #0x4]
               	add	x1, x1, x2
               	ldrb	w2, [x0, #0x5]
               	add	x1, x1, x2
               	ldrb	w2, [x0, #0x6]
               	add	x1, x1, x2
               	ldrb	w2, [x0, #0x7]
               	add	x1, x1, x2
               	ldrb	w2, [x0, #0x8]
               	add	x1, x1, x2
               	ldrb	w2, [x0, #0x9]
               	add	x1, x1, x2
               	ldrb	w2, [x0, #0xa]
               	add	x1, x1, x2
               	ldrb	w2, [x0, #0xb]
               	add	x1, x1, x2
               	ldrb	w2, [x0, #0xc]
               	add	x1, x1, x2
               	ldrb	w2, [x0, #0xd]
               	add	x1, x1, x2
               	ldrb	w2, [x0, #0xe]
               	add	x1, x1, x2
               	ldrb	w0, [x0, #0xf]
               	add	x0, x1, x0
               	ret

<syndrome>:
               	stp	x20, x21, [sp, #-0x70]!
               	stp	x22, x23, [sp, #0x10]
               	str	x24, [sp, #0x20]
               	stp	x29, x30, [sp, #0x60]
               	add	x29, sp, #0x60
               	mov	x21, x2
               	mov	x24, x4
               	mov	x23, x3
               	movi	v3.16b, #0x1d
               	mov	x20, #0x0               // =0
               	str	q3, [sp, #0x50]
               	mov	x22, x20
               	ldr	x0, [x21, #0x18]
               	add	x0, x0, x20
               	ldr	q0, [x0]
               	mov	x0, #0x2                // =2
               	mov	v1.16b, v0.16b
               	ldr	x1, [x21, x0, lsl #3]
               	add	x1, x1, x20
               	ldr	q2, [x1]
               	eor	v1.16b, v1.16b, v2.16b
               	sshr	v4.16b, v0.16b, #0x7
               	shl	v0.16b, v0.16b, #0x1
               	and	v4.16b, v4.16b, v3.16b
               	eor	v0.16b, v0.16b, v4.16b
               	eor	v0.16b, v0.16b, v2.16b
               	sub	x0, x0, #0x1
               	cmp	w0, #0x0
               	b.ge	<addr>
               	ldr	x0, [x21, #0x18]
               	add	x0, x0, x20
               	str	q0, [sp, #0x40]
               	str	q1, [sp, #0x30]
               	bl	<addr>
               	ldr	q3, [sp, #0x50]
               	ldr	q0, [sp, #0x40]
               	ldr	q1, [sp, #0x30]
               	add	x0, x22, x0
               	add	x1, x23, x20
               	str	q1, [x1]
               	add	x1, x24, x20
               	str	q0, [x1]
               	mov	x1, v0.d[0]
               	and	x1, x1, #0xff
               	add	x22, x0, x1
               	add	x20, x20, #0x10
               	cmp	w20, #0x30
               	b.lt	<addr>
               	mov	x0, x22
               	ldp	x29, x30, [sp, #0x60]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x70
               	ret

<main>:
               	stp	x20, x21, [sp, #-0xd0]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x29, x30, [sp, #0xc0]
               	add	x29, sp, #0xc0
               	mov	x4, #0x0                // =0
               	mov	x5, #0xb                // =11
               	mov	x6, #0x30               // =48
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	sub	x8, x29, #0x80
               	movi	v19.2d, #0000000000000000
               	movi	v1.16b, #0x10
               	movi	v2.16b, #0x25
               	movi	v3.16b, #0x5
               	movi	v4.2d, #0xffffffffffffffff
               	mul	x0, x4, x6
               	add	x1, x7, x0
               	str	x1, [x8, x4, lsl #3]
               	mov	x2, #0x30               // =48
               	mov	x0, #0x0                // =0
               	mov	x3, #0x1                // =1
               	mov	v0.16b, v19.16b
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
               	add	x3, x4, #0x3
               	dup	v5.16b, w3
               	mul	x3, x4, x5
               	dup	v6.16b, w3
               	mul	v7.16b, v0.16b, v5.16b
               	mul	v7.16b, v7.16b, v2.16b
               	add	v7.16b, v7.16b, v6.16b
               	add	v7.16b, v7.16b, v3.16b
               	and	v7.16b, v7.16b, v4.16b
               	add	x3, x1, x0
               	str	q7, [x3]
               	add	v0.16b, v0.16b, v1.16b
               	add	x0, x0, #0x10
               	cmp	x0, x2
               	b.ne	<addr>
               	add	x4, x4, #0x1
               	cmp	w4, #0x4
               	b.lt	<addr>
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	sub	x6, x29, #0x60
               	sub	x7, x29, #0x30
               	add	x8, x3, #0x90
               	add	x4, x3, #0x60
               	add	x5, x3, #0x30
               	mov	x0, x1
               	ldrb	w2, [x8, x0]
               	ldrb	w9, [x4, x0]
               	eor	x9, x2, x9
               	tst	x2, #0x80
               	mov	x16, #0x1d              // =29
               	csel	x10, x16, x1, ne
               	eor	x2, x10, x2, lsl #1
               	and	x2, x2, #0xff
               	ldrb	w10, [x4, x0]
               	eor	x2, x2, x10
               	ldrb	w10, [x5, x0]
               	eor	x9, x9, x10
               	tst	x2, #0x80
               	mov	x16, #0x1d              // =29
               	csel	x10, x16, x1, ne
               	eor	x2, x10, x2, lsl #1
               	and	x2, x2, #0xff
               	ldrb	w10, [x5, x0]
               	eor	x2, x2, x10
               	ldrb	w10, [x3, x0]
               	eor	x9, x9, x10
               	tst	x2, #0x80
               	mov	x16, #0x1d              // =29
               	csel	x10, x16, x1, ne
               	eor	x2, x10, x2, lsl #1
               	and	x2, x2, #0xff
               	ldrb	w10, [x3, x0]
               	eor	x2, x2, x10
               	strb	w9, [x6, x0]
               	strb	w2, [x7, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x30
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x90
               	bl	<addr>
               	ldurb	w1, [x29, #-0x30]
               	add	x20, x0, x1
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x90
               	add	x0, x0, #0x10
               	bl	<addr>
               	ldurb	w1, [x29, #-0x20]
               	add	x0, x0, x1
               	add	x20, x20, x0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x90
               	add	x0, x0, #0x20
               	bl	<addr>
               	sub	x22, x29, #0x30
               	ldurb	w1, [x29, #-0x10]
               	add	x0, x0, x1
               	add	x23, x20, x0
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	adrp	x21, <page>
               	add	x21, x21, <lo12>
               	mov	x3, x20
               	mov	x4, x21
               	mov	x0, #0x4                // =4
               	mov	x1, #0x30               // =48
               	sub	x2, x29, #0x80
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	sub	x2, x29, #0x60
               	ldrb	w3, [x20, x1]
               	ldrb	w4, [x2, x1]
               	cmp	w3, w4
               	b.ne	<addr>
               	ldrb	w3, [x21, x1]
               	ldrb	w4, [x22, x1]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x30
               	b.lt	<addr>
               	cmp	w0, w23
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp, #0xc0]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xd0
               	ret
               	mov	x0, #0x0                // =0
               	mov	x1, #0x7                // =7
               	mov	x2, #0x5556             // =21846
               	movk	x2, #0x5555, lsl #16
               	sub	x3, x29, #0xa0
               	sub	x4, x29, #0x90
               	sub	x5, x29, #0x40
               	mul	x6, x0, x1
               	add	x6, x6, #0x1
               	strb	w6, [x3, x0]
               	mul	x6, x0, x2
               	lsr	x6, x6, #32
               	add	x6, x6, x6, lsl #1
               	sub	x6, x0, x6
               	mov	x7, #0xf                // =15
               	sub	x7, x7, x0
               	cmp	w6, #0x0
               	mov	x17, #0xc8              // =200
               	csel	x6, x7, x17, ne
               	strb	w6, [x4, x0]
               	add	x6, x0, #0xa0
               	strb	w6, [x5, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	sub	x2, x29, #0x10
               	sub	x6, x29, #0x40
               	ldur	q0, [x29, #-0x40]
               	sub	x7, x29, #0xa0
               	ldur	q1, [x29, #-0xa0]
               	sub	x3, x29, #0x90
               	ldur	q2, [x29, #-0x90]
               	tbx	v0.16b, { v1.16b }, v2.16b
               	stur	q0, [x29, #-0x10]
               	mov	x0, #0x0                // =0
               	ldrb	w4, [x2, x0]
               	ldrb	w1, [x3, x0]
               	cmp	w1, #0x10
               	b.ge	<addr>
               	ldrb	w1, [x7, x1]
               	cmp	w4, w1
               	b.eq	<addr>
               	b	<addr>
               	ldrb	w1, [x6, x0]
               	cmp	w4, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, #0x2a               // =42
               	ldp	x29, x30, [sp, #0xc0]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xd0
               	ret
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp, #0xc0]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xd0
               	ret
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0xc0]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xd0
               	ret
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0xc0]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xd0
               	ret
