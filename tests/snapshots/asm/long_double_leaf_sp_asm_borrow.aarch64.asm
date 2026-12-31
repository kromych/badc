
long_double_leaf_sp_asm_borrow.aarch64:	file format elf64-littleaarch64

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

<narrow>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	mov	sp, sp
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	ldr	q0, [x7]
               	bl	<addr>
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret

<widen>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	sp, sp
               	bl	<addr>
               	stur	q0, [x29, #-0x10]
               	ldur	x1, [x29, #-0x10]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x1, [x0]
               	ldur	x1, [x29, #-0x8]
               	str	x1, [x0, #0x8]
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret

<narrows>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x80
               	mov	x0, #0x0                // =0
               	mov	x1, sp
               	add	x2, x1, x0, lsl #3
               	add	x3, x0, #0xb
               	str	x3, [x2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x9, #0x5b               // =91
               	mov	x10, #0x5c              // =92
               	mov	x11, #0x5d              // =93
               	mov	x12, #0x5e              // =94
               	mov	x13, #0x5f              // =95
               	mov	x14, #0x60              // =96
               	mov	x15, #0x61              // =97
               	bl	<addr>
               	adrp	x0, <page>
               	str	d0, [x0, #0x60]
               	mov	x2, sp
               	mov	x0, #0x0                // =0
               	mov	x1, x0
               	add	x3, x2, x0, lsl #3
               	ldr	x3, [x3]
               	add	x1, x1, x3
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, x1
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret

<widens>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x80
               	mov	x0, #0x0                // =0
               	mov	x1, sp
               	add	x2, x1, x0, lsl #3
               	add	x3, x0, #0xb
               	str	x3, [x2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x9, #0x5b               // =91
               	mov	x10, #0x5c              // =92
               	mov	x11, #0x5d              // =93
               	mov	x12, #0x5e              // =94
               	mov	x13, #0x5f              // =95
               	mov	x14, #0x60              // =96
               	mov	x15, #0x61              // =97
               	bl	<addr>
               	mov	x2, sp
               	mov	x0, #0x0                // =0
               	mov	x1, x0
               	add	x3, x2, x0, lsl #3
               	ldr	x3, [x3]
               	add	x1, x1, x3
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, x1
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	bl	<addr>
               	cmp	x0, #0x128
               	b.ne	<addr>
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x60]
               	fmov	d1, #1.50000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #2.50000000
               	bl	<addr>
               	cmp	x0, #0x128
               	b.ne	<addr>
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	mov	x0, sp
               	mov	x1, #0x400000000000     // =70368744177664
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2a               // =42
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
