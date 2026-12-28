
vector_parts_of_wider_vectors.aarch64:	file format elf64-littleaarch64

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

<lo>:
               	ld1	{ v0.d }[0], [x0]
               	ldr	x0, [x0, #0x8]
               	mov	v0.d[1], x0
               	ret

<hi>:
               	ldr	x1, [x0, #0x10]
               	fmov	d0, x1
               	ldr	x0, [x0, #0x18]
               	mov	v0.d[1], x0
               	ret

<swapped>:
               	ldr	x1, [x0, #0x8]
               	fmov	d0, x1
               	ld1	{ v0.d }[1], [x0]
               	ret

<mixed>:
               	ld1	{ v0.d }[0], [x0]
               	ldr	x0, [x0, #0x18]
               	mov	v0.d[1], x0
               	ret

<top>:
               	mov	d0, v0.d[1]
               	ret

<bottom>:
               	ret

<upper>:
               	mov	d0, v0.d[1]
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xb0
               	mov	x0, #0x64               // =100
               	str	x0, [sp, #0xa8]
               	ldr	x0, [sp, #0xa8]
               	mov	x1, sp
               	str	x0, [sp]
               	ldr	x0, [sp, #0xa8]
               	add	x0, x0, #0x1
               	str	x0, [sp, #0x8]
               	ldr	x0, [sp, #0xa8]
               	add	x0, x0, #0x2
               	str	x0, [sp, #0x10]
               	ldr	x0, [sp, #0xa8]
               	add	x0, x0, #0x3
               	str	x0, [sp, #0x18]
               	add	x0, sp, #0x20
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	bl	<addr>
               	mov	x0, v0.d[0]
               	cmp	x0, #0x64
               	b.ne	<addr>
               	mov	x0, v0.d[1]
               	cmp	x0, #0x65
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, sp
               	add	x0, sp, #0x40
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	bl	<addr>
               	mov	x0, v0.d[0]
               	cmp	x0, #0x66
               	b.ne	<addr>
               	mov	x0, v0.d[1]
               	cmp	x0, #0x67
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, sp
               	add	x0, sp, #0x60
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	bl	<addr>
               	mov	x0, v0.d[0]
               	cmp	x0, #0x65
               	b.ne	<addr>
               	mov	x0, v0.d[1]
               	cmp	x0, #0x64
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, sp
               	add	x0, sp, #0x80
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	bl	<addr>
               	mov	x0, v0.d[0]
               	cmp	x0, #0x64
               	b.ne	<addr>
               	mov	x0, v0.d[1]
               	cmp	x0, #0x67
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0xa8]
               	mov	x7, sp
               	str	w0, [sp]
               	ldr	x0, [sp, #0xa8]
               	lsl	x0, x0, #1
               	str	w0, [sp, #0x4]
               	ldr	x0, [sp, #0xa8]
               	add	x0, x0, x0, lsl #1
               	str	w0, [sp, #0x8]
               	ldr	x0, [sp, #0xa8]
               	lsl	x0, x0, #2
               	str	w0, [sp, #0xc]
               	ldr	q0, [x7]
               	bl	<addr>
               	smov	x0, v0.s[0]
               	cmp	x0, #0x12c
               	b.ne	<addr>
               	smov	x0, v0.s[1]
               	cmp	x0, #0x190
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x7, sp
               	ldr	q0, [x7]
               	bl	<addr>
               	smov	x0, v0.s[0]
               	cmp	x0, #0x64
               	b.ne	<addr>
               	smov	x0, v0.s[1]
               	cmp	x0, #0xc8
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	mov	x1, sp
               	ldr	x2, [sp, #0xa8]
               	add	x2, x2, x0
               	and	x2, x2, #0xff
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x7, sp
               	ldr	q0, [x7]
               	bl	<addr>
               	add	x1, sp, #0xa0
               	str	d0, [sp, #0xa0]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x1, x0]
               	ldr	x3, [sp, #0xa8]
               	add	x3, x3, #0x8
               	add	x3, x3, x0
               	and	x3, x3, #0xff
               	cmp	w2, w3
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
