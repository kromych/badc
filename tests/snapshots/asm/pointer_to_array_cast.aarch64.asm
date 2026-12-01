
pointer_to_array_cast.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x30
               	mov	x1, #0x30               // =48
               	sub	x2, x29, #0x30
               	mov	x0, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	mov	x3, #0x1                // =1
               	mov	v0.h[1], w3
               	mov	x3, #0x2                // =2
               	mov	v0.h[2], w3
               	mov	x3, #0x3                // =3
               	mov	v0.h[3], w3
               	mov	x3, #0x4                // =4
               	mov	v0.h[4], w3
               	mov	x3, #0x5                // =5
               	mov	v0.h[5], w3
               	mov	x3, #0x6                // =6
               	mov	v0.h[6], w3
               	mov	x3, #0x7                // =7
               	mov	v0.h[7], w3
               	movi	v1.8h, #0x8
               	movi	v2.8h, #0x3
               	mul	v3.8h, v0.8h, v2.8h
               	add	x3, x2, x0
               	str	q3, [x3]
               	add	v0.8h, v0.8h, v1.8h
               	add	x0, x0, #0x10
               	cmp	x0, x1
               	b.ne	<addr>
               	sub	x0, x29, #0x30
               	add	x1, x0, #0x10
               	sub	x0, x1, x0
               	cmp	x0, #0x10
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldursh	x0, [x29, #-0x1c]
               	cmp	w0, #0x1e
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldursh	x0, [x29, #-0x24]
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
