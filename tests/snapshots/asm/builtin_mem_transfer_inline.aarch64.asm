
builtin_mem_transfer_inline.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x420
               	mov	x0, #0xcdef             // =52719
               	movk	x0, #0x89ab, lsl #16
               	movk	x0, #0x4567, lsl #32
               	movk	x0, #0x123, lsl #48
               	mov	x1, #0x3210             // =12816
               	movk	x1, #0x7654, lsl #16
               	movk	x1, #0xba98, lsl #32
               	movk	x1, #0xfedc, lsl #48
               	str	x0, [sp, #0x8]
               	str	x1, [sp, #0x10]
               	mov	x0, #0xbeef             // =48879
               	movk	x0, #0xdead, lsl #16
               	movk	x0, #0x5a, lsl #32
               	str	x0, [sp, #0x18]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x3344             // =13124
               	movk	x1, #0x1122, lsl #16
               	stur	w1, [x0, #0x1]
               	mov	x1, #0x3345             // =13125
               	movk	x1, #0x1122, lsl #16
               	str	w1, [x0, #0x8]
               	mov	x1, #0x3346             // =13126
               	movk	x1, #0x1122, lsl #16
               	stur	w1, [x0, #0xf]
               	mov	x1, #0x3347             // =13127
               	movk	x1, #0x1122, lsl #16
               	stur	w1, [x0, #0x16]
               	mov	x1, #0x3348             // =13128
               	movk	x1, #0x1122, lsl #16
               	stur	w1, [x0, #0x1d]
               	ldrb	w1, [sp, #0x1c]
               	dup	v0.16b, w1
               	str	q0, [x0]
               	cmp	w1, #0x5a
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x420
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [x0, #0x1]
               	cmp	w0, #0x5a
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrb	w1, [x0, #0x2]
               	cmp	w1, #0x5a
               	b.ne	<addr>
               	ldrb	w1, [x0, #0x3]
               	cmp	w1, #0x5a
               	b.ne	<addr>
               	ldrb	w1, [x0, #0x4]
               	cmp	w1, #0x5a
               	b.ne	<addr>
               	ldrb	w1, [x0, #0x5]
               	cmp	w1, #0x5a
               	b.ne	<addr>
               	ldrb	w1, [x0, #0x6]
               	cmp	w1, #0x5a
               	b.ne	<addr>
               	ldrb	w1, [x0, #0x7]
               	cmp	w1, #0x5a
               	b.ne	<addr>
               	ldrb	w1, [x0, #0x8]
               	cmp	w1, #0x5a
               	b.ne	<addr>
               	ldrb	w1, [x0, #0x9]
               	cmp	w1, #0x5a
               	b.ne	<addr>
               	ldrb	w1, [x0, #0xa]
               	cmp	w1, #0x5a
               	b.ne	<addr>
               	ldrb	w1, [x0, #0xb]
               	cmp	w1, #0x5a
               	b.ne	<addr>
               	ldrb	w1, [x0, #0xc]
               	cmp	w1, #0x5a
               	b.ne	<addr>
               	ldrb	w1, [x0, #0xd]
               	cmp	w1, #0x5a
               	b.ne	<addr>
               	ldrb	w1, [x0, #0xe]
               	cmp	w1, #0x5a
               	b.ne	<addr>
               	ldrb	w1, [x0, #0xf]
               	cmp	w1, #0x5a
               	b.ne	<addr>
               	mov	x1, #0x0                // =0
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	strb	w1, [x0, x1]
               	add	x3, x1, #0x1
               	strb	w3, [x2, x3]
               	add	x3, x1, #0x2
               	strb	w3, [x2, x3]
               	add	x3, x1, #0x3
               	strb	w3, [x2, x3]
               	add	x1, x1, #0x4
               	cmp	w1, #0x18
               	b.lt	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x0, x1, #0x4
               	mov	x2, #0x10               // =16
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrb	w1, [x0, #0x4]
               	cbz	w1, <addr>
               	mov	x0, #0xd                // =13
               	add	sp, sp, #0x420
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w1, [x0, #0x5]
               	cmp	w1, #0x1
               	b.ne	<addr>
               	ldrb	w1, [x0, #0x6]
               	cmp	w1, #0x2
               	b.ne	<addr>
               	ldrb	w1, [x0, #0x7]
               	cmp	w1, #0x3
               	b.ne	<addr>
               	ldrb	w1, [x0, #0x8]
               	cmp	w1, #0x4
               	b.ne	<addr>
               	ldrb	w1, [x0, #0x9]
               	cmp	w1, #0x5
               	b.ne	<addr>
               	ldrb	w1, [x0, #0xa]
               	cmp	w1, #0x6
               	b.ne	<addr>
               	ldrb	w1, [x0, #0xb]
               	cmp	w1, #0x7
               	b.ne	<addr>
               	ldrb	w1, [x0, #0xc]
               	cmp	w1, #0x8
               	b.ne	<addr>
               	ldrb	w1, [x0, #0xd]
               	cmp	w1, #0x9
               	b.ne	<addr>
               	ldrb	w1, [x0, #0xe]
               	cmp	w1, #0xa
               	b.ne	<addr>
               	ldrb	w1, [x0, #0xf]
               	cmp	w1, #0xb
               	b.ne	<addr>
               	ldrb	w1, [x0, #0x10]
               	cmp	w1, #0xc
               	b.ne	<addr>
               	ldrb	w1, [x0, #0x11]
               	cmp	w1, #0xd
               	b.ne	<addr>
               	ldrb	w0, [x0, #0x12]
               	cmp	w0, #0xe
               	b.ne	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldrb	w0, [x1, #0x13]
               	cmp	w0, #0xf
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	strb	w0, [x1, x0]
               	add	x2, x0, #0x1
               	strb	w2, [x1, x2]
               	add	x2, x0, #0x2
               	strb	w2, [x1, x2]
               	add	x2, x0, #0x3
               	strb	w2, [x1, x2]
               	add	x0, x0, #0x4
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, x0, #0x4
               	mov	x2, #0x10               // =16
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrb	w1, [x0]
               	cmp	w1, #0x4
               	b.eq	<addr>
               	mov	x0, #0xe                // =14
               	add	sp, sp, #0x420
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w1, [x0, #0x1]
               	cmp	w1, #0x5
               	b.ne	<addr>
               	ldrb	w1, [x0, #0x2]
               	cmp	w1, #0x6
               	b.ne	<addr>
               	ldrb	w1, [x0, #0x3]
               	cmp	w1, #0x7
               	b.ne	<addr>
               	ldrb	w1, [x0, #0x4]
               	cmp	w1, #0x8
               	b.ne	<addr>
               	ldrb	w1, [x0, #0x5]
               	cmp	w1, #0x9
               	b.ne	<addr>
               	ldrb	w1, [x0, #0x6]
               	cmp	w1, #0xa
               	b.ne	<addr>
               	ldrb	w1, [x0, #0x7]
               	cmp	w1, #0xb
               	b.ne	<addr>
               	ldrb	w1, [x0, #0x8]
               	cmp	w1, #0xc
               	b.ne	<addr>
               	ldrb	w1, [x0, #0x9]
               	cmp	w1, #0xd
               	b.ne	<addr>
               	ldrb	w1, [x0, #0xa]
               	cmp	w1, #0xe
               	b.ne	<addr>
               	ldrb	w1, [x0, #0xb]
               	cmp	w1, #0xf
               	b.ne	<addr>
               	ldrb	w1, [x0, #0xc]
               	cmp	w1, #0x10
               	b.ne	<addr>
               	ldrb	w1, [x0, #0xd]
               	cmp	w1, #0x11
               	b.ne	<addr>
               	ldrb	w0, [x0, #0xe]
               	cmp	w0, #0x12
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrb	w0, [x0, #0xf]
               	cmp	w0, #0x13
               	b.ne	<addr>
               	mov	x1, #0x200              // =512
               	sub	x2, x29, #0x400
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
               	movi	v2.16b, #0x3
               	movi	v3.2d, #0xffffffffffffffff
               	mul	v4.16b, v0.16b, v2.16b
               	and	v4.16b, v4.16b, v3.16b
               	add	x3, x2, x0
               	str	q4, [x3]
               	add	v0.16b, v0.16b, v1.16b
               	add	x0, x0, #0x10
               	cmp	x0, x1
               	b.ne	<addr>
               	sub	x0, x29, #0x200
               	sub	x1, x29, #0x400
               	mov	x2, #0x200              // =512
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	sub	x1, x29, #0x200
               	ldrb	w2, [x1, x0]
               	add	x3, x0, x0, lsl #1
               	and	x3, x3, #0xff
               	cmp	w2, w3
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x200
               	b.lt	<addr>
               	sub	x0, x29, #0x200
               	mov	x1, #0x0                // =0
               	mov	x2, #0x18               // =24
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	sub	x1, x29, #0x200
               	ldrb	w2, [x1, x0]
               	cbnz	w2, <addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lo	<addr>
               	ldrb	w0, [sp, #0x238]
               	cmp	w0, #0x48
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x420
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	str	x0, [sp, #0x18]
               	mov	x1, #0xcdef             // =52719
               	movk	x1, #0x89ab, lsl #16
               	movk	x1, #0x4567, lsl #32
               	movk	x1, #0x123, lsl #48
               	str	x1, [sp, #0x8]
               	mov	x1, #0x3210             // =12816
               	movk	x1, #0x7654, lsl #16
               	movk	x1, #0xba98, lsl #32
               	movk	x1, #0xfedc, lsl #48
               	str	x1, [sp, #0x10]
               	add	sp, sp, #0x420
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x420
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x420
               	ldp	x29, x30, [sp], #0x10
               	ret
