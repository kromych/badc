
math_calls_with_constant_arguments.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x250
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x168]
               	str	d0, [sp, #0x8]
               	adrp	x16, <page>
               	ldr	s0, [x16, #0x360]
               	str	s0, [sp, #0x10]
               	ldr	d0, [sp, #0x8]
               	bl	<addr>
               	fmov	d1, d0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x170]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3cd0000000000000 // =4382002437431492608
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x170]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldr	s0, [sp, #0x10]
               	bl	<addr>
               	fcvt	d1, s0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x178]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3ea0000000000000 // =4512606826625236992
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x178]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	fmov	d0, #2.50000000
               	str	d0, [sp, #0x18]
               	fmov	s0, #2.50000000
               	str	s0, [sp, #0x20]
               	ldr	d0, [sp, #0x18]
               	bl	<addr>
               	fmov	d1, d0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x180]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3cd0000000000000 // =4382002437431492608
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x180]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldr	s0, [sp, #0x20]
               	bl	<addr>
               	fcvt	d1, s0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x188]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3ea0000000000000 // =4512606826625236992
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x188]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x190]
               	str	d0, [sp, #0x28]
               	adrp	x16, <page>
               	ldr	s0, [x16, #0x364]
               	str	s0, [sp, #0x30]
               	ldr	d0, [sp, #0x28]
               	bl	<addr>
               	fmov	d1, d0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x198]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3cd0000000000000 // =4382002437431492608
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x198]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldr	s0, [sp, #0x30]
               	bl	<addr>
               	fcvt	d1, s0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x1a0]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3ea0000000000000 // =4512606826625236992
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x1a0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	fmov	d0, #1.25000000
               	str	d0, [sp, #0x38]
               	fmov	s0, #1.25000000
               	str	s0, [sp, #0x40]
               	ldr	d0, [sp, #0x38]
               	bl	<addr>
               	fmov	d1, d0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x1a8]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3cd0000000000000 // =4382002437431492608
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x1a8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldr	s0, [sp, #0x40]
               	bl	<addr>
               	fcvt	d1, s0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x1b0]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3ea0000000000000 // =4512606826625236992
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x1b0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	fmov	d0, #3.00000000
               	str	d0, [sp, #0x48]
               	fmov	s0, #3.00000000
               	str	s0, [sp, #0x50]
               	ldr	d0, [sp, #0x48]
               	bl	<addr>
               	fmov	d1, d0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x1b8]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3cd0000000000000 // =4382002437431492608
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x1b8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldr	s0, [sp, #0x50]
               	bl	<addr>
               	fcvt	d1, s0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x1c0]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3ea0000000000000 // =4512606826625236992
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x1c0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	fmov	d0, #0.50000000
               	str	d0, [sp, #0x58]
               	fmov	s0, #0.50000000
               	str	s0, [sp, #0x60]
               	ldr	d0, [sp, #0x58]
               	bl	<addr>
               	fmov	d1, d0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x1c8]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3cd0000000000000 // =4382002437431492608
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x1c8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldr	s0, [sp, #0x60]
               	bl	<addr>
               	fcvt	d1, s0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x1d0]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3ea0000000000000 // =4512606826625236992
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x1d0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	fmov	d0, #10.00000000
               	str	d0, [sp, #0x68]
               	fmov	s0, #10.00000000
               	str	s0, [sp, #0x70]
               	ldr	d0, [sp, #0x68]
               	bl	<addr>
               	fmov	d1, d0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x1d8]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3cd0000000000000 // =4382002437431492608
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x1d8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldr	s0, [sp, #0x70]
               	bl	<addr>
               	fcvt	d1, s0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x1e0]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3ea0000000000000 // =4512606826625236992
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x1e0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	fmov	d0, #2.00000000
               	str	d0, [sp, #0x78]
               	fmov	s0, #2.00000000
               	str	s0, [sp, #0x80]
               	ldr	d0, [sp, #0x78]
               	bl	<addr>
               	fmov	d1, d0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x1e8]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3cd0000000000000 // =4382002437431492608
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x1e8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldr	s0, [sp, #0x80]
               	bl	<addr>
               	fcvt	d1, s0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x1f0]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3ea0000000000000 // =4512606826625236992
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x1f0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	fmov	d0, #-1.50000000
               	str	d0, [sp, #0x88]
               	fmov	s0, #-1.50000000
               	str	s0, [sp, #0x90]
               	ldr	d0, [sp, #0x88]
               	bl	<addr>
               	fmov	d1, d0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x1f8]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3cd0000000000000 // =4382002437431492608
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x1f8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldr	s0, [sp, #0x90]
               	bl	<addr>
               	fcvt	d1, s0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x200]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3ea0000000000000 // =4512606826625236992
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x200]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x208]
               	str	d0, [sp, #0x98]
               	adrp	x16, <page>
               	ldr	s0, [x16, #0x368]
               	str	s0, [sp, #0xa0]
               	ldr	d0, [sp, #0x98]
               	bl	<addr>
               	fmov	d1, d0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x210]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3cd0000000000000 // =4382002437431492608
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x210]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldr	s0, [sp, #0xa0]
               	bl	<addr>
               	fcvt	d1, s0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x218]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3ea0000000000000 // =4512606826625236992
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x218]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x220]
               	str	d0, [sp, #0xa8]
               	adrp	x16, <page>
               	ldr	s0, [x16, #0x36c]
               	str	s0, [sp, #0xb0]
               	ldr	d0, [sp, #0xa8]
               	bl	<addr>
               	fmov	d1, d0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x228]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3cd0000000000000 // =4382002437431492608
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x228]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldr	s0, [sp, #0xb0]
               	bl	<addr>
               	fcvt	d1, s0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x230]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3ea0000000000000 // =4512606826625236992
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x230]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	fmov	d0, #3.50000000
               	str	d0, [sp, #0xb8]
               	fmov	s0, #3.50000000
               	str	s0, [sp, #0xc0]
               	ldr	d0, [sp, #0xb8]
               	bl	<addr>
               	fmov	d1, d0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x238]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3cd0000000000000 // =4382002437431492608
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x238]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldr	s0, [sp, #0xc0]
               	bl	<addr>
               	fcvt	d1, s0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x240]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3ea0000000000000 // =4512606826625236992
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x240]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x168]
               	str	d0, [sp, #0xc8]
               	adrp	x16, <page>
               	ldr	s0, [x16, #0x360]
               	str	s0, [sp, #0xd0]
               	ldr	d0, [sp, #0xc8]
               	bl	<addr>
               	fmov	d1, d0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x248]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3cd0000000000000 // =4382002437431492608
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x248]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldr	s0, [sp, #0xd0]
               	bl	<addr>
               	fcvt	d1, s0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x250]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3ea0000000000000 // =4512606826625236992
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x250]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x258]
               	str	d0, [sp, #0xd8]
               	adrp	x16, <page>
               	ldr	s0, [x16, #0x370]
               	str	s0, [sp, #0xe0]
               	ldr	d0, [sp, #0xd8]
               	bl	<addr>
               	fmov	d1, d0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x260]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3cd0000000000000 // =4382002437431492608
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x260]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldr	s0, [sp, #0xe0]
               	bl	<addr>
               	fcvt	d1, s0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x268]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3ea0000000000000 // =4512606826625236992
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x268]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	fmov	d0, #7.00000000
               	str	d0, [sp, #0xe8]
               	fmov	s0, #7.00000000
               	str	s0, [sp, #0xf0]
               	ldr	d0, [sp, #0xe8]
               	bl	<addr>
               	fmov	d1, d0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x270]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3cd0000000000000 // =4382002437431492608
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x270]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldr	s0, [sp, #0xf0]
               	bl	<addr>
               	fcvt	d1, s0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x278]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3ea0000000000000 // =4512606826625236992
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x278]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	fmov	d0, #3.00000000
               	str	d0, [sp, #0xf8]
               	fmov	s0, #3.00000000
               	str	s0, [sp, #0x100]
               	ldr	d0, [sp, #0xf8]
               	bl	<addr>
               	fmov	d1, d0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x280]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3cd0000000000000 // =4382002437431492608
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x280]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldr	s0, [sp, #0x100]
               	bl	<addr>
               	fcvt	d1, s0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x288]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3ea0000000000000 // =4512606826625236992
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x288]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x290]
               	str	d0, [sp, #0x108]
               	adrp	x16, <page>
               	ldr	s0, [x16, #0x374]
               	str	s0, [sp, #0x110]
               	ldr	d0, [sp, #0x108]
               	bl	<addr>
               	fmov	d1, d0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x298]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3cd0000000000000 // =4382002437431492608
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x298]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldr	s0, [sp, #0x110]
               	bl	<addr>
               	fcvt	d1, s0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x2a0]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3ea0000000000000 // =4512606826625236992
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x2a0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	fmov	d0, #5.00000000
               	str	d0, [sp, #0x118]
               	fmov	s0, #5.00000000
               	str	s0, [sp, #0x120]
               	ldr	d0, [sp, #0x118]
               	bl	<addr>
               	fmov	d1, d0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x2a8]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3cd0000000000000 // =4382002437431492608
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x2a8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldr	s0, [sp, #0x120]
               	bl	<addr>
               	fcvt	d1, s0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x2b0]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3ea0000000000000 // =4512606826625236992
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x2b0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	fmov	d0, #1.00000000
               	str	d0, [sp, #0x128]
               	fmov	s0, #1.00000000
               	str	s0, [sp, #0x130]
               	ldr	d0, [sp, #0x128]
               	bl	<addr>
               	fmov	d1, d0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x2b8]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3cd0000000000000 // =4382002437431492608
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x2b8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldr	s0, [sp, #0x130]
               	bl	<addr>
               	fcvt	d1, s0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x2c0]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3ea0000000000000 // =4512606826625236992
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x2c0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	fmov	d0, #0.50000000
               	str	d0, [sp, #0x138]
               	fmov	s0, #0.50000000
               	str	s0, [sp, #0x140]
               	ldr	d0, [sp, #0x138]
               	bl	<addr>
               	fmov	d1, d0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x2c8]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3cd0000000000000 // =4382002437431492608
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x2c8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldr	s0, [sp, #0x140]
               	bl	<addr>
               	fcvt	d1, s0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x2d0]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3ea0000000000000 // =4512606826625236992
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x2d0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	fmov	d0, #2.00000000
               	str	d0, [sp, #0x148]
               	fmov	s0, #2.00000000
               	str	s0, [sp, #0x150]
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x2d8]
               	ldr	d1, [sp, #0x148]
               	fsqrt	d1, d1
               	fsub	d2, d0, d1
               	fabs	d2, d2
               	mov	x16, #0x3cd0000000000000 // =4382002437431492608
               	fmov	d3, x16
               	fabs	d4, d1
               	fmul	d3, d3, d4
               	fcmpe	d2, d3
               	b.ls	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x2e0]
               	ldr	s1, [sp, #0x150]
               	fsqrt	s1, s1
               	fcvt	d1, s1
               	fsub	d2, d0, d1
               	fabs	d2, d2
               	mov	x16, #0x3ea0000000000000 // =4512606826625236992
               	fmov	d3, x16
               	fabs	d4, d1
               	fmul	d3, d3, d4
               	fcmpe	d2, d3
               	b.ls	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x2e8]
               	str	d0, [sp, #0x158]
               	adrp	x16, <page>
               	ldr	s0, [x16, #0x378]
               	str	s0, [sp, #0x160]
               	ldr	d0, [sp, #0x158]
               	bl	<addr>
               	fmov	d1, d0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x2f0]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3cd0000000000000 // =4382002437431492608
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x2f0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldr	s0, [sp, #0x160]
               	bl	<addr>
               	fcvt	d1, s0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x2f8]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3ea0000000000000 // =4512606826625236992
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x2f8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x300]
               	str	d0, [sp, #0x168]
               	adrp	x16, <page>
               	ldr	s0, [x16, #0x37c]
               	str	s0, [sp, #0x170]
               	ldr	d0, [sp, #0x168]
               	bl	<addr>
               	fmov	d1, d0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x308]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3cd0000000000000 // =4382002437431492608
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x308]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldr	s0, [sp, #0x170]
               	bl	<addr>
               	fcvt	d1, s0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x310]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3ea0000000000000 // =4512606826625236992
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x310]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	fmov	d0, #4.50000000
               	str	d0, [sp, #0x178]
               	fmov	s0, #4.50000000
               	str	s0, [sp, #0x180]
               	ldr	d0, [sp, #0x178]
               	bl	<addr>
               	fmov	d1, d0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x318]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3cd0000000000000 // =4382002437431492608
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x318]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldr	s0, [sp, #0x180]
               	bl	<addr>
               	fcvt	d1, s0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x320]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3ea0000000000000 // =4512606826625236992
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x320]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	fmov	d0, #-2.50000000
               	str	d0, [sp, #0x188]
               	fmov	s0, #-2.50000000
               	str	s0, [sp, #0x190]
               	fmov	d0, #-3.00000000
               	ldr	d1, [sp, #0x188]
               	frintm	d1, d1
               	fsub	d2, d0, d1
               	fabs	d2, d2
               	mov	x16, #0x3cd0000000000000 // =4382002437431492608
               	fmov	d3, x16
               	fabs	d4, d1
               	fmul	d3, d3, d4
               	fcmpe	d2, d3
               	b.ls	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	fmov	d0, #-3.00000000
               	ldr	s1, [sp, #0x190]
               	frintm	s1, s1
               	fcvt	d1, s1
               	fsub	d2, d0, d1
               	fabs	d2, d2
               	mov	x16, #0x3ea0000000000000 // =4512606826625236992
               	fmov	d3, x16
               	fabs	d4, d1
               	fmul	d3, d3, d4
               	fcmpe	d2, d3
               	b.ls	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	fmov	d0, #-2.50000000
               	str	d0, [sp, #0x198]
               	fmov	s0, #-2.50000000
               	str	s0, [sp, #0x1a0]
               	fmov	d0, #-2.00000000
               	ldr	d1, [sp, #0x198]
               	frintp	d1, d1
               	fsub	d2, d0, d1
               	fabs	d2, d2
               	mov	x16, #0x3cd0000000000000 // =4382002437431492608
               	fmov	d3, x16
               	fabs	d4, d1
               	fmul	d3, d3, d4
               	fcmpe	d2, d3
               	b.ls	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	fmov	d0, #-2.00000000
               	ldr	s1, [sp, #0x1a0]
               	frintp	s1, s1
               	fcvt	d1, s1
               	fsub	d2, d0, d1
               	fabs	d2, d2
               	mov	x16, #0x3ea0000000000000 // =4512606826625236992
               	fmov	d3, x16
               	fabs	d4, d1
               	fmul	d3, d3, d4
               	fcmpe	d2, d3
               	b.ls	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	fmov	d0, #-2.50000000
               	str	d0, [sp, #0x1a8]
               	fmov	s0, #-2.50000000
               	str	s0, [sp, #0x1b0]
               	fmov	d0, #-2.00000000
               	ldr	d1, [sp, #0x1a8]
               	frintz	d1, d1
               	fsub	d2, d0, d1
               	fabs	d2, d2
               	mov	x16, #0x3cd0000000000000 // =4382002437431492608
               	fmov	d3, x16
               	fabs	d4, d1
               	fmul	d3, d3, d4
               	fcmpe	d2, d3
               	b.ls	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	fmov	d0, #-2.00000000
               	ldr	s1, [sp, #0x1b0]
               	frintz	s1, s1
               	fcvt	d1, s1
               	fsub	d2, d0, d1
               	fabs	d2, d2
               	mov	x16, #0x3ea0000000000000 // =4512606826625236992
               	fmov	d3, x16
               	fabs	d4, d1
               	fmul	d3, d3, d4
               	fcmpe	d2, d3
               	b.ls	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	fmov	d0, #-2.50000000
               	str	d0, [sp, #0x1b8]
               	fmov	s0, #-2.50000000
               	str	s0, [sp, #0x1c0]
               	fmov	d0, #2.50000000
               	ldr	d1, [sp, #0x1b8]
               	fabs	d1, d1
               	fsub	d2, d0, d1
               	fabs	d2, d2
               	mov	x16, #0x3cd0000000000000 // =4382002437431492608
               	fmov	d3, x16
               	fabs	d4, d1
               	fmul	d3, d3, d4
               	fcmpe	d2, d3
               	b.ls	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	fmov	d0, #2.50000000
               	ldr	s1, [sp, #0x1c0]
               	fabs	s1, s1
               	fcvt	d1, s1
               	fsub	d2, d0, d1
               	fabs	d2, d2
               	mov	x16, #0x3ea0000000000000 // =4512606826625236992
               	fmov	d3, x16
               	fabs	d4, d1
               	fmul	d3, d3, d4
               	fcmpe	d2, d3
               	b.ls	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	fmov	d0, #3.25000000
               	str	d0, [sp, #0x1c8]
               	fmov	d0, #2.50000000
               	str	d0, [sp, #0x1d0]
               	fmov	s0, #3.25000000
               	str	s0, [sp, #0x1d8]
               	fmov	s0, #2.50000000
               	str	s0, [sp, #0x1e0]
               	ldr	d0, [sp, #0x1c8]
               	ldr	d1, [sp, #0x1d0]
               	bl	<addr>
               	fmov	d1, d0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x328]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3cd0000000000000 // =4382002437431492608
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x328]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldr	s0, [sp, #0x1d8]
               	ldr	s1, [sp, #0x1e0]
               	bl	<addr>
               	fcvt	d1, s0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x330]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3ea0000000000000 // =4512606826625236992
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x330]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	fmov	d0, #-1.00000000
               	str	d0, [sp, #0x1e8]
               	fmov	d0, #-2.00000000
               	str	d0, [sp, #0x1f0]
               	fmov	s0, #-1.00000000
               	str	s0, [sp, #0x1f8]
               	fmov	s0, #-2.00000000
               	str	s0, [sp, #0x200]
               	ldr	d0, [sp, #0x1e8]
               	ldr	d1, [sp, #0x1f0]
               	bl	<addr>
               	fmov	d1, d0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x338]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3cd0000000000000 // =4382002437431492608
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x338]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldr	s0, [sp, #0x1f8]
               	ldr	s1, [sp, #0x200]
               	bl	<addr>
               	fcvt	d1, s0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x340]
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	mov	x16, #0x3ea0000000000000 // =4512606826625236992
               	fmov	d2, x16
               	fabs	d3, d1
               	fmul	d2, d2, d3
               	fcmpe	d0, d2
               	b.ls	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x340]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #-0x8000000000000000 // =-9223372036854775808
               	fmov	d0, x16
               	bl	<addr>
               	fmov	x0, d0
               	lsr	x0, x0, #63
               	cbz	w0, <addr>
               	movi	d0, #0000000000000000
               	bl	<addr>
               	fmov	x0, d0
               	lsr	x0, x0, #63
               	cbnz	w0, <addr>
               	fmov	d0, #-1.00000000
               	bl	<addr>
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	b.ls	<addr>
               	fmov	d0, #2.00000000
               	bl	<addr>
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	b.ls	<addr>
               	fmov	d0, #-8.00000000
               	fmov	d1, #0.50000000
               	bl	<addr>
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	b.hi	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	movi	d0, #0000000000000000
               	bl	<addr>
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	b.ne	<addr>
               	movi	d0, #0000000000000000
               	fmov	d1, #-1.00000000
               	bl	<addr>
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	b.ne	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x348]
               	bl	<addr>
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	b.ne	<addr>
               	mov	x16, #0x42c80000        // =1120403456
               	fmov	s0, w16
               	bl	<addr>
               	str	s0, [sp]
               	ldr	w0, [sp]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x350]
               	bl	<addr>
               	movi	d1, #0000000000000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	fmov	d0, #2.00000000
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x358]
               	bl	<addr>
               	movi	d1, #0000000000000000
               	fcmpe	d0, d1
               	b.ls	<addr>
               	mov	x16, #0x7ff0000000000000 // =9218868437227405312
               	fmov	d0, x16
               	bl	<addr>
               	fmov	d1, #1.50000000
               	fcmpe	d0, d1
               	b.pl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x20]
               	add	sp, sp, #0x250
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	b	<addr>
