
builtin_mem_transfer_inline.aarch64:	file format elf64-littleaarch64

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

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x410
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x0, #0x3344             // =13124
               	movk	x0, #0x1122, lsl #16
               	stur	w0, [x1, #0x1]
               	mov	x0, #0x3345             // =13125
               	movk	x0, #0x1122, lsl #16
               	str	w0, [x1, #0x8]
               	mov	x0, #0x3346             // =13126
               	movk	x0, #0x1122, lsl #16
               	stur	w0, [x1, #0xf]
               	mov	x0, #0x3347             // =13127
               	movk	x0, #0x1122, lsl #16
               	stur	w0, [x1, #0x16]
               	mov	x0, #0x3348             // =13128
               	movk	x0, #0x1122, lsl #16
               	stur	w0, [x1, #0x1d]
               	mov	x0, #0x5a5a             // =23130
               	movk	x0, #0x5a5a, lsl #16
               	movk	x0, #0x5a5a, lsl #32
               	movk	x0, #0x5a5a, lsl #48
               	str	x0, [x1]
               	str	x0, [x1, #0x8]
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
               	ldr	q0, [x0]
               	stur	q0, [x0, #0x4]
               	ldrb	w1, [x0, #0x4]
               	cbz	w1, <addr>
               	mov	x0, #0xd                // =13
               	add	sp, sp, #0x410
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
               	ldrb	w1, [x0, #0x12]
               	cmp	w1, #0xe
               	b.ne	<addr>
               	ldrb	w1, [x0, #0x13]
               	cmp	w1, #0xf
               	b.ne	<addr>
               	mov	x1, #0x0                // =0
               	strb	w1, [x0, x1]
               	add	x2, x1, #0x1
               	strb	w2, [x0, x2]
               	add	x2, x1, #0x2
               	strb	w2, [x0, x2]
               	add	x2, x1, #0x3
               	strb	w2, [x0, x2]
               	add	x1, x1, #0x4
               	cmp	w1, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldur	q0, [x0, #0x4]
               	str	q0, [x0]
               	ldrb	w1, [x0]
               	cmp	w1, #0x4
               	b.eq	<addr>
               	mov	x0, #0xe                // =14
               	add	sp, sp, #0x410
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
               	ldrb	w1, [x0, #0xe]
               	cmp	w1, #0x12
               	b.ne	<addr>
               	ldrb	w0, [x0, #0xf]
               	cmp	w0, #0x13
               	b.ne	<addr>
               	add	x1, sp, #0x10
               	mov	x0, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q0, [x16]
               	movi	v1.16b, #0x10
               	movi	v2.16b, #0x3
               	mul	v3.16b, v0.16b, v2.16b
               	str	q3, [x1, x0]
               	add	v0.16b, v0.16b, v1.16b
               	add	x0, x0, #0x10
               	cmp	x0, #0x200
               	b.ne	<addr>
               	add	x1, sp, #0x210
               	str	x1, [sp, #0x8]
               	mov	x0, x1
               	add	x1, sp, #0x10
               	mov	x2, #0x200              // =512
               	bl	<addr>
               	ldr	x1, [sp, #0x8]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x1, x0]
               	add	x3, x0, x0, lsl #1
               	and	x3, x3, #0xff
               	cmp	w2, w3
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x200
               	b.lt	<addr>
               	add	x1, sp, #0x210
               	stp	xzr, xzr, [x1]
               	str	xzr, [x1, #0x10]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x1, x0]
               	cbnz	w2, <addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lo	<addr>
               	ldrb	w0, [sp, #0x228]
               	cmp	w0, #0x48
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x410
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x410
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x410
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x410
               	ldp	x29, x30, [sp], #0x10
               	ret
