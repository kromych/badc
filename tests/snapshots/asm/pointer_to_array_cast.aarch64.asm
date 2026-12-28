
pointer_to_array_cast.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x30
               	mov	x1, sp
               	mov	x0, #0x0                // =0
               	mov	x16, #0x10000           // =65536
               	movk	x16, #0x2, lsl #32
               	movk	x16, #0x3, lsl #48
               	dup	v0.2d, x16
               	mov	x16, #0x4               // =4
               	movk	x16, #0x5, lsl #16
               	movk	x16, #0x6, lsl #32
               	movk	x16, #0x7, lsl #48
               	fmov	d1, x16
               	mov	v0.d[1], v1.d[0]
               	movi	v1.8h, #0x8
               	movi	v2.8h, #0x3
               	mul	v3.8h, v0.8h, v2.8h
               	str	q3, [x1, x0]
               	add	v0.8h, v0.8h, v1.8h
               	add	x0, x0, #0x10
               	cmp	x0, #0x30
               	b.ne	<addr>
               	mov	x0, sp
               	add	x1, x0, #0x10
               	sub	x0, x1, x0
               	cmp	x0, #0x10
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsh	x0, [sp, #0x14]
               	cmp	w0, #0x1e
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsh	x0, [sp, #0xc]
               	cmp	w0, #0x12
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
