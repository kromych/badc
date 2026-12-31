
loop_idiom_transfer.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x40
               	mov	x1, sp
               	mov	x0, #0x7f7f7f7f7f7f7f7f // =9187201950435737471
               	str	x0, [sp]
               	str	x0, [sp, #0x8]
               	stp	x0, x0, [sp, #0x10]
               	stp	x0, x0, [sp, #0x20]
               	stp	x0, x0, [sp, #0x30]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x1, x0]
               	cmp	w2, #0x7f
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x40
               	b.lt	<addr>
               	mov	x1, sp
               	mov	x0, #0x7f7f7f7f7f7f7f7f // =9187201950435737471
               	str	x0, [sp]
               	str	x0, [sp, #0x8]
               	stp	x0, x0, [sp, #0x10]
               	stp	x0, x0, [sp, #0x20]
               	stp	x0, x0, [sp, #0x30]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x1, x0]
               	cmp	w2, #0x7f
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x40
               	b.lt	<addr>
               	mov	x0, #0x7f7f7f7f7f7f7f7f // =9187201950435737471
               	str	x0, [sp]
               	str	x0, [sp, #0x8]
               	stp	x0, x0, [sp, #0x10]
               	stp	x0, x0, [sp, #0x20]
               	stp	x0, x0, [sp, #0x30]
               	mov	x0, #0x505              // =1285
               	movk	x0, #0x505, lsl #16
               	str	w0, [sp, #0x4]
               	str	w0, [sp, #0x8]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x0, #-0x1               // =-1
               	str	x0, [x1, #0x28]
               	str	x0, [x1, #0x30]
               	str	x0, [x1, #0x38]
               	stp	xzr, xzr, [x1]
               	stp	xzr, xzr, [x1, #0x10]
               	str	xzr, [x1, #0x20]
               	mov	x0, #0x0                // =0
               	ldrsw	x2, [x1, x0, lsl #2]
               	cmp	w0, #0xa
               	mov	x17, #-0x1              // =-1
               	csel	x3, xzr, x17, lt
               	cmp	w2, w3
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q0, [x16]
               	movi	v1.16b, #0x10
               	movi	v2.16b, #0x1
               	movi	v3.2d, #0000000000000000
               	add	v4.16b, v0.16b, v2.16b
               	str	q4, [x1, x0]
               	str	q3, [x2, x0]
               	add	v0.16b, v0.16b, v1.16b
               	add	x0, x0, #0x10
               	cmp	x0, #0x40
               	b.ne	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldr	x16, [x0, #0x20]
               	str	x16, [x2, #0x20]
               	mov	x1, #0x0                // =0
               	mov	x0, x1
               	ldrb	w3, [x2, x0]
               	add	x4, x0, #0x1
               	cmp	w0, #0x28
               	csel	x4, x4, x1, lt
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x40
               	b.lt	<addr>
               	mov	x0, sp
               	stp	xzr, xzr, [x0]
               	stp	xzr, xzr, [x0, #0x10]
               	stp	xzr, xzr, [x0, #0x20]
               	stp	xzr, xzr, [x0, #0x30]
               	mov	x0, #0x101010101010101  // =72340172838076673
               	str	x0, [sp]
               	mov	x0, #0x1                // =1
               	strb	w0, [sp, #0x8]
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
