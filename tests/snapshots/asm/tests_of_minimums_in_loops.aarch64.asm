
tests_of_minimums_in_loops.aarch64:	file format elf64-littleaarch64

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

<mixed>:
               	cmp	x0, x1
               	b.ge	<addr>
               	mov	x2, x0
               	mov	x3, x1
               	cmp	x2, x1
               	cset	x4, ls
               	cmp	x2, x1
               	cset	x5, le
               	lsl	x5, x5, #1
               	cmp	x3, x0
               	cset	x6, ge
               	orr	x5, x5, x6, lsl #2
               	cmp	x2, x1
               	cset	x6, lt
               	orr	x5, x5, x6, lsl #3
               	cmp	x3, x0
               	cset	x6, ne
               	orr	x5, x5, x6, lsl #4
               	orr	x4, x4, x5
               	orr	x5, x4, #0x20
               	cmp	w2, w1
               	csel	x1, x5, x4, le
               	orr	x2, x1, #0x40
               	cmp	w3, w0
               	csel	x0, x2, x1, hs
               	ret
               	cmp	x0, x1
               	b.le	<addr>
               	mov	x2, x1
               	mov	x3, x0
               	b	<addr>
               	mov	x2, x1
               	b	<addr>

<mixed_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x30
               	str	x0, [sp]
               	str	x1, [sp, #0x10]
               	ldr	x0, [sp]
               	ldr	x1, [sp, #0x10]
               	cmp	x0, x1
               	b.ge	<addr>
               	ldr	x0, [sp]
               	str	x0, [sp, #0x20]
               	ldr	x0, [sp]
               	ldr	x1, [sp, #0x10]
               	cmp	x0, x1
               	b.le	<addr>
               	ldr	x0, [sp]
               	str	x0, [sp, #0x28]
               	ldr	x0, [sp, #0x20]
               	ldr	x1, [sp, #0x10]
               	cmp	x0, x1
               	cset	x0, ls
               	ldr	x1, [sp, #0x20]
               	ldr	x2, [sp, #0x10]
               	cmp	x1, x2
               	cset	x1, le
               	lsl	x1, x1, #1
               	ldr	x2, [sp, #0x28]
               	ldr	x3, [sp]
               	cmp	x2, x3
               	cset	x2, ge
               	orr	x1, x1, x2, lsl #2
               	ldr	x2, [sp, #0x20]
               	ldr	x3, [sp, #0x10]
               	cmp	x2, x3
               	cset	x2, lt
               	orr	x1, x1, x2, lsl #3
               	ldr	x2, [sp, #0x28]
               	ldr	x3, [sp]
               	cmp	x2, x3
               	cset	x2, ne
               	orr	x1, x1, x2, lsl #4
               	orr	x0, x0, x1
               	ldr	x1, [sp, #0x20]
               	ldr	x2, [sp, #0x10]
               	orr	x3, x0, #0x20
               	cmp	w1, w2
               	csel	x0, x3, x0, le
               	ldr	x1, [sp, #0x28]
               	ldr	x2, [sp]
               	orr	x3, x0, #0x40
               	cmp	w1, w2
               	csel	x0, x3, x0, hs
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0x10]
               	b	<addr>
               	ldr	x0, [sp, #0x10]
               	b	<addr>

<steps>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x4, x0
               	mov	x3, sp
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x3]
               	mov	x0, #0x0                // =0
               	mov	x1, x0
               	sxth	x2, w0
               	cmp	w2, w4
               	b.ge	<addr>
               	and	x0, x2, #0x1
               	ldr	x0, [x3, x0, lsl #3]
               	br	x0
               	add	x1, x1, #0x2
               	add	x0, x2, #0x1
               	sxth	x2, w0
               	cmp	w2, w4
               	b.lt	<addr>
               	b	<addr>
               	add	x1, x1, #0x1
               	add	x0, x2, #0x1
               	sxth	x2, w0
               	cmp	w2, w4
               	b.lt	<addr>
               	mov	x0, x1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x20, x21, [sp, #-0x40]!
               	stp	x22, x23, [sp, #0x10]
               	str	x24, [sp, #0x20]
               	stp	x29, x30, [sp, #0x30]
               	add	x29, sp, #0x30
               	mov	x20, #0x0               // =0
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x30]
               	cbz	x0, <addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x20, #0x1               // =1
               	mov	x21, #0x0               // =0
               	b	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x64
               	b.ge	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x17, #0x999a            // =39322
               	movk	x17, #0x1999, lsl #16
               	mul	x1, x21, x17
               	lsr	x1, x1, #32
               	ldr	x22, [x0, x1, lsl #3]
               	mov	x2, #0xa                // =10
               	msub	x1, x1, x2, x21
               	ldr	x23, [x0, x1, lsl #3]
               	mov	x0, x22
               	mov	x1, x23
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x22
               	mov	x1, x23
               	bl	<addr>
               	cmp	w24, w0
               	b.eq	<addr>
               	add	x20, x20, #0x1
               	mov	x0, x22
               	mov	x1, x23
               	bl	<addr>
               	mov	x3, x0
               	mov	x1, x22
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	b	<addr>
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	cbz	w0, <addr>
               	add	x20, x20, #0x1
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	mov	x2, x0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	cmp	w0, #0x2
               	b.eq	<addr>
               	add	x20, x20, #0x1
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	mov	x2, x0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x1, #0x1                // =1
               	bl	<addr>
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	cmp	w0, #0x3
               	b.eq	<addr>
               	add	x20, x20, #0x1
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	mov	x2, x0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x1, #0x2                // =2
               	bl	<addr>
               	mov	x0, #0x3                // =3
               	bl	<addr>
               	cmp	w0, #0x5
               	b.eq	<addr>
               	add	x20, x20, #0x1
               	mov	x0, #0x3                // =3
               	bl	<addr>
               	mov	x2, x0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x1, #0x3                // =3
               	bl	<addr>
               	mov	x0, #0x4                // =4
               	bl	<addr>
               	cmp	w0, #0x6
               	b.eq	<addr>
               	add	x20, x20, #0x1
               	mov	x0, #0x4                // =4
               	bl	<addr>
               	mov	x2, x0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x1, #0x4                // =4
               	bl	<addr>
               	mov	x0, #0x5                // =5
               	bl	<addr>
               	cmp	w0, #0x8
               	b.eq	<addr>
               	add	x20, x20, #0x1
               	mov	x0, #0x5                // =5
               	bl	<addr>
               	mov	x2, x0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x1, #0x5                // =5
               	bl	<addr>
               	cmp	w20, #0x0
               	cset	x0, ne
               	ldp	x29, x30, [sp, #0x30]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x40
               	ret
