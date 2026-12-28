
fenv_rounding_and_exceptions.aarch64:	file format elf64-littleaarch64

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

<f>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x1, x0
               	str	s0, [sp, #0x8]
               	ldr	w2, [sp, #0x8]
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>

<main>:
               	str	d8, [sp, #-0xe0]!
               	stp	x20, x21, [sp, #0x10]
               	stp	x22, x23, [sp, #0x20]
               	stp	x29, x30, [sp, #0xd0]
               	add	x29, sp, #0xd0
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	mov	x20, #0x0               // =0
               	b	<addr>
               	mov	x0, x21
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	fmov	d0, #0.25000000
               	fmov	d1, #2.50000000
               	fmov	d2, #-0.25000000
               	adrp	x0, <page>
               	ldr	d3, [x0, #0x10]
               	adrp	x1, <page>
               	ldr	d4, [x1, #0x18]
               	fdiv	d3, d3, d4
               	ldr	d4, [x0, #0x10]
               	fneg	d4, d4
               	ldr	d5, [x1, #0x18]
               	fdiv	d4, d4, d5
               	ldr	d5, [x0, #0x10]
               	ldr	d6, [x1, #0x18]
               	fdiv	d5, d5, d6
               	ldr	d6, [x0, #0x10]
               	ldr	d7, [x1, #0x18]
               	fdiv	d6, d6, d7
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x4
               	b.ge	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldrsw	x0, [x0, x20, lsl #2]
               	bl	<addr>
               	mov	x21, x0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x22, [x0, x20, lsl #3]
               	bl	<addr>
               	sxtw	x0, w0
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldrsw	x1, [x1, x20, lsl #2]
               	cmp	x0, x1
               	cset	x3, eq
               	mov	x1, x22
               	mov	x2, x21
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	adrp	x21, <page>
               	ldr	d0, [x21, #0x10]
               	adrp	x22, <page>
               	ldr	d1, [x22, #0x18]
               	fdiv	d0, d0, d1
               	fmov	x2, d0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x23, <addr>
               	add	x23, x23, <lo12>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	mov	x0, x23
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	ldr	d0, [x21, #0x10]
               	fneg	d0, d0
               	ldr	d1, [x22, #0x18]
               	fdiv	d0, d0, d1
               	fmov	x2, d0
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	mov	x0, x22
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	mov	x0, x23
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x21, <page>
               	ldr	d0, [x21, #0x10]
               	mov	x16, #0x3c30000000000000 // =4336966441157787648
               	fmov	d1, x16
               	fadd	d0, d0, d1
               	fmov	x2, d0
               	mov	x0, x22
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	mov	x0, x22
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	ldr	d0, [x21, #0x10]
               	ldr	d1, [x21, #0x10]
               	fsub	d0, d0, d1
               	fmov	x2, d0
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	mov	x0, x22
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	d0, [x0, #0xf0]
               	ldr	d1, [x0, #0xf0]
               	fneg	d1, d1
               	fadd	d0, d0, d1
               	fmov	x2, d0
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	mov	x0, x21
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x22, <page>
               	ldr	d0, [x22, #0x20]
               	fmov	d8, #2.00000000
               	fmul	d0, d0, d8
               	fmov	x2, d0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	mov	x0, x21
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	ldr	d0, [x22, #0x20]
               	fneg	d0, d0
               	fmul	d0, d0, d8
               	fmov	x2, d0
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	mov	x0, x22
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x20]
               	ldr	d1, [x0, #0x20]
               	mov	x16, #0x3c90000000000000 // =4363988038922010624
               	fmov	d2, x16
               	fmadd	d0, d1, d2, d0
               	fmov	x2, d0
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	mov	x0, x22
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x21, <page>
               	ldr	d0, [x21, #0x30]
               	fmov	d8, #0.50000000
               	fmul	d0, d0, d8
               	fmov	x2, d0
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	mov	x0, x22
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	ldr	d0, [x21, #0x30]
               	fneg	d0, d0
               	fmul	d0, d0, d8
               	fmov	x2, d0
               	mov	x0, x22
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	mov	x0, x21
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x50]
               	ldr	d1, [x0, #0x50]
               	fmul	d0, d0, d1
               	mov	x16, #0x170000000000000 // =103582791429521408
               	fmov	d1, x16
               	fmul	d0, d0, d1
               	fmov	x2, d0
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	mov	x0, x22
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	mov	x0, x21
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x28]
               	adrp	x0, <page>
               	ldr	d1, [x0, #0x18]
               	fdiv	d0, d0, d1
               	fmov	x2, d0
               	mov	x0, x22
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	mov	x0, x21
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x48]
               	mov	x16, #0x1               // =1
               	fmov	d1, x16
               	fsub	d0, d0, d1
               	fmov	x2, d0
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	mov	x0, x22
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	mov	x0, x21
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x18]
               	fsqrt	d0, d0
               	fmov	x2, d0
               	mov	x0, x22
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	mov	x0, x21
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x10]
               	fmov	d1, #3.00000000
               	fdiv	d0, d0, d1
               	adrp	x1, <page>
               	ldr	d1, [x1, #0x18]
               	ldr	d2, [x0, #0x10]
               	fneg	d2, d2
               	fmadd	d0, d0, d1, d2
               	fmov	x2, d0
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	mov	x0, x22
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	mov	x0, x21
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x48]
               	fmov	d1, #0.12500000
               	adrp	x0, <page>
               	ldr	d2, [x0, #0x30]
               	fmadd	d0, d0, d1, d2
               	fmov	x2, d0
               	mov	x0, x22
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x22, <page>
               	ldr	s0, [x22, #0x78]
               	adrp	x21, <page>
               	ldr	s1, [x21, #0x7c]
               	fdiv	s0, s0, s1
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	s0, [x0, #0x80]
               	ldr	s1, [x21, #0x7c]
               	fmul	s0, s0, s1
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	s0, [x0, #0x84]
               	ldr	s1, [x21, #0x7c]
               	fdiv	s0, s0, s1
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	ldr	s0, [x21, #0x7c]
               	fsqrt	s0, s0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	ldr	s0, [x22, #0x78]
               	adrp	x0, <page>
               	ldr	s1, [x0, #0x7c]
               	fdiv	s0, s0, s1
               	ldr	s1, [x0, #0x7c]
               	ldr	s2, [x22, #0x78]
               	fneg	s2, s2
               	fmadd	s0, s0, s1, s2
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xa8]
               	scvtf	s0, x0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	adrp	x21, <page>
               	ldr	x0, [x21, #0x98]
               	scvtf	d0, x0
               	fmov	x2, d0
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	mov	x0, x22
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x23, <addr>
               	add	x23, x23, <lo12>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	mov	x0, x23
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	ldr	x0, [x21, #0x98]
               	scvtf	s0, x0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ucvtf	d0, x0
               	fmov	x2, d0
               	mov	x0, x22
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	mov	x0, x23
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x21, <page>
               	ldr	d0, [x21, #0x58]
               	fcvt	s0, d0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x20]
               	fcvt	s0, d0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x28]
               	fcvt	s0, d0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	ldr	d0, [x21, #0x58]
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x7, sp, #0x30
               	ldr	q0, [x7]
               	bl	<addr>
               	fmov	x2, d0
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	mov	x0, x22
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	ldr	d0, [x21, #0x58]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x21, sp, #0x40
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x10]
               	bl	<addr>
               	str	q0, [sp, #0x50]
               	add	x7, sp, #0x50
               	ldr	q0, [x21]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	add	x7, sp, #0x60
               	ldr	q0, [x7]
               	bl	<addr>
               	fmov	x2, d0
               	mov	x0, x22
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	mov	x0, x21
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x38]
               	fcvtzs	x2, d0
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	mov	x0, x22
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	mov	x0, x21
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x60]
               	fcvtzs	x2, d0
               	mov	x0, x22
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	mov	x0, x21
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x38]
               	bl	<addr>
               	fmov	x2, d0
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	mov	x0, x22
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	mov	x0, x21
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x40]
               	bl	<addr>
               	fmov	x2, d0
               	mov	x0, x22
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	mov	x0, x21
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x22, <page>
               	ldr	d0, [x22, #0x40]
               	bl	<addr>
               	fmov	x2, d0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	mov	x0, x21
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	s0, [x0, #0x90]
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	ldr	d0, [x22, #0x40]
               	bl	<addr>
               	mov	x2, x0
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x38]
               	bl	<addr>
               	mov	x2, x0
               	mov	x0, x21
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	mov	x0, x21
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	s0, [x0, #0x90]
               	bl	<addr>
               	mov	x2, x0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x68]
               	adrp	x0, <page>
               	ldr	d1, [x0, #0x70]
               	fmul	d0, d0, d1
               	fmov	x2, d0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x28]
               	mov	x16, #0x3fefffffffffffff // =4607182418800017407
               	fmov	d1, x16
               	fmul	d0, d0, d1
               	fmov	x2, d0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	s0, [x0, #0x88]
               	adrp	x0, <page>
               	ldr	s1, [x0, #0x8c]
               	fmul	s0, s0, s1
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x400000           // =4194304
               	bl	<addr>
               	mov	x0, #0x10               // =16
               	bl	<addr>
               	add	x0, sp, #0x70
               	bl	<addr>
               	mov	x1, x0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	add	x0, sp, #0x70
               	bl	<addr>
               	mov	x20, x0
               	bl	<addr>
               	sxtw	x0, w0
               	mov	x17, #0x400000          // =4194304
               	cmp	x0, x17
               	cset	x2, eq
               	mov	x1, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	add	x0, sp, #0x70
               	bl	<addr>
               	mov	x20, x0
               	bl	<addr>
               	sxtw	x0, w0
               	mov	x17, #0x400000          // =4194304
               	cmp	x0, x17
               	cset	x2, eq
               	mov	x1, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	add	x0, sp, #0x70
               	bl	<addr>
               	mov	x1, x0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	mov	x0, #0x3                // =3
               	bl	<addr>
               	add	x0, sp, #0x78
               	mov	x1, #0x2                // =2
               	bl	<addr>
               	mov	x1, x0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	add	x0, sp, #0x78
               	mov	x1, #0x1f               // =31
               	bl	<addr>
               	mov	x1, x0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	mov	x0, #0x10               // =16
               	bl	<addr>
               	mov	x0, #-0x1               // =-1
               	bl	<addr>
               	mov	x20, x0
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x0
               	cset	x2, eq
               	mov	x1, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	mov	x0, #-0x1               // =-1
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x0
               	cset	x20, ne
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x0
               	cset	x2, eq
               	mov	x1, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x1, #0x1                // =1
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	mov	x0, #0x4                // =4
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x1, #0x2                // =2
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	mov	x0, #0x8                // =8
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x1, #0x3                // =3
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	mov	x0, #0x10               // =16
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x1, #0x4                // =4
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	movk	x0, #0x7ff0, lsl #48
               	str	x0, [sp, #0x78]
               	add	x1, sp, #0xc8
               	str	x0, [x1]
               	ldr	d0, [sp, #0xc8]
               	adrp	x0, <page>
               	ldr	d1, [x0, #0x10]
               	fadd	d0, d0, d1
               	str	d0, [sp, #0x80]
               	ldr	d0, [sp, #0x80]
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	ldr	d0, [sp, #0xc8]
               	ldr	d1, [sp, #0xc8]
               	fcmp	d0, d1
               	cset	x0, eq
               	str	w0, [sp, #0x88]
               	ldrsw	x1, [sp, #0x88]
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	d0, [x0, #0xf0]
               	ldr	d1, [x0, #0xf0]
               	fdiv	d0, d0, d1
               	str	d0, [sp, #0x90]
               	ldr	d0, [sp, #0x90]
               	adrp	x0, <page>
               	ldr	d1, [x0, #0x10]
               	fcmpe	d0, d1
               	cset	x0, mi
               	str	w0, [sp, #0x98]
               	ldr	d0, [sp, #0x90]
               	ldr	d1, [sp, #0x90]
               	fcmp	d0, d1
               	cset	x0, ne
               	str	w0, [sp, #0xa0]
               	ldrsw	x1, [sp, #0x98]
               	ldrsw	x2, [sp, #0xa0]
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x10]
               	adrp	x0, <page>
               	ldr	d1, [x0, #0xf0]
               	fdiv	d0, d0, d1
               	str	d0, [sp, #0xa8]
               	ldr	d0, [sp, #0xa8]
               	fmov	x2, d0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	ldr	d0, [sp, #0xa8]
               	ldr	d1, [sp, #0xa8]
               	fsub	d0, d0, d1
               	str	d0, [sp, #0xb0]
               	ldr	d0, [sp, #0xb0]
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x10]
               	fneg	d0, d0
               	fsqrt	d0, d0
               	str	d0, [sp, #0xb8]
               	ldr	d0, [sp, #0xb8]
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x20]
               	fmov	d1, #0.50000000
               	fmul	d0, d0, d1
               	fcvtzs	x0, d0
               	str	x0, [sp, #0xc0]
               	ldr	x0, [sp, #0xc0]
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	tbz	w0, #0x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	tbz	w0, #0x1, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	tbz	w0, #0x2, <addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	tbz	w0, #0x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	tbz	w0, #0x4, <addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	cbz	w0, <addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0xd0]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0xe0
               	ret
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	b	<addr>
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	b	<addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	b	<addr>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	b	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	b	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	b	<addr>
