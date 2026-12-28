
vectorized_loop_reads_frame_arrays.aarch64:	file format elf64-littleaarch64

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

<sum>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x320
               	mov	x6, x0
               	mov	x0, #0x0                // =0
               	add	x4, sp, #0x8
               	add	x5, sp, #0x110
               	mov	x2, x0
               	lsl	x3, x2, #3
               	add	x7, x4, x3
               	add	x3, x1, x3
               	ldr	x3, [x3]
               	str	x3, [x7]
               	add	x3, x2, #0x1
               	add	x7, x1, x3, lsl #3
               	ldr	x7, [x7]
               	str	x7, [x5, x2, lsl #3]
               	mov	x2, x3
               	cmp	w2, #0x21
               	b.lt	<addr>
               	add	x3, sp, #0x218
               	add	x4, sp, #0x8
               	add	x5, sp, #0x110
               	mov	x1, #0x0                // =0
               	mov	x2, #0x21               // =33
               	cmp	x2, #0x4
               	b.lt	<addr>
               	and	x1, x2, #0xfffffffffffffffe
               	lsl	x7, x1, #3
               	mov	x2, #0x0                // =0
               	dup	v1.2d, x6
               	ldr	q0, [x4, x2]
               	ldr	q2, [x5, x2]
               	eor	v2.16b, v0.16b, v2.16b
               	and	v2.16b, v1.16b, v2.16b
               	eor	v0.16b, v0.16b, v2.16b
               	str	q0, [x3, x2]
               	add	x2, x2, #0x10
               	cmp	x2, x7
               	b.ne	<addr>
               	cmp	w1, #0x21
               	b.ge	<addr>
               	ldr	x2, [x4, x1, lsl #3]
               	ldr	x7, [x5, x1, lsl #3]
               	eor	x7, x2, x7
               	and	x7, x6, x7
               	eor	x2, x2, x7
               	str	x2, [x3, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x21
               	b.lt	<addr>
               	mov	x1, #0x0                // =0
               	add	x0, x0, x0, lsl #1
               	ldr	x2, [x3, x1, lsl #3]
               	add	x0, x0, x2
               	add	x1, x1, #0x1
               	cmp	w1, #0x21
               	b.lt	<addr>
               	add	sp, sp, #0x320
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x20, x21, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	mov	x20, #0x0               // =0
               	mov	x1, #0x7                // =7
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, x20
               	mul	x3, x0, x1
               	add	x3, x3, #0x1
               	str	x3, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x22
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x21, x20
               	add	x2, x21, x21, lsl #1
               	ldr	x3, [x1, x0, lsl #3]
               	add	x21, x2, x3
               	add	x2, x20, x20, lsl #1
               	add	x0, x0, #0x1
               	ldr	x3, [x1, x0, lsl #3]
               	add	x20, x2, x3
               	cmp	w0, #0x21
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	cmp	x0, x21
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x20
               	ret
               	mov	x0, #-0x1               // =-1
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	cmp	x0, x20
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x20
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x20
               	ret
