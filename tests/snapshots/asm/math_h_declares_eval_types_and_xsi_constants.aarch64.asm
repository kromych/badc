
math_h_declares_eval_types_and_xsi_constants.aarch64:	file format elf64-littleaarch64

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
               	mov	x16, #0x3cb0000000000000 // =4372995238176751616
               	fmov	d0, x16
               	fabs	d0, d0
               	adrp	x16, <page>
               	ldr	d1, [x16]
               	fcmpe	d0, d1
               	b.gt	<addr>
               	movi	d0, #0000000000000000
               	fabs	d0, d0
               	adrp	x16, <page>
               	ldr	d1, [x16]
               	fcmpe	d0, d1
               	b.gt	<addr>
               	movi	d0, #0000000000000000
               	fabs	d0, d0
               	adrp	x16, <page>
               	ldr	d1, [x16]
               	fcmpe	d0, d1
               	b.gt	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x8]
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x10]
               	fsqrt	d1, d1
               	fmov	d2, #2.00000000
               	fnmsub	d0, d0, d1, d2
               	fabs	d0, d0
               	adrp	x16, <page>
               	ldr	d1, [x16]
               	fcmpe	d0, d1
               	b.gt	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x18]
               	bl	<addr>
               	fmov	d1, #1.00000000
               	fsub	d0, d0, d1
               	fabs	d0, d0
               	adrp	x16, <page>
               	ldr	d1, [x16]
               	fcmpe	d0, d1
               	b.le	<addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp], #0x10
               	ret
