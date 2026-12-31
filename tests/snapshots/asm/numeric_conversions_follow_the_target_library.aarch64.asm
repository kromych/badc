
numeric_conversions_follow_the_target_library.aarch64:	file format elf64-littleaarch64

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
               	stp	d8, d9, [sp, #-0x70]!
               	stp	x20, x21, [sp, #0x10]
               	str	x22, [sp, #0x20]
               	stp	x29, x30, [sp, #0x60]
               	add	x29, sp, #0x60
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0x58
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	mov	x1, x0
               	ldr	x0, [sp, #0x58]
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	sub	x2, x0, x2
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	bl	<addr>
               	str	wzr, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0x58
               	mov	x2, #0xa                // =10
               	bl	<addr>
               	mov	x20, x0
               	ldr	x0, [sp, #0x58]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	sub	x21, x0, x1
               	bl	<addr>
               	ldrsw	x3, [x0]
               	mov	x1, x20
               	mov	x2, x21
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	str	w1, [x0]
               	mov	x2, x1
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	bl	<addr>
               	ldrsw	x2, [x0]
               	mov	x1, x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	str	w1, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x2, #0xa                // =10
               	bl	<addr>
               	mov	x20, x0
               	bl	<addr>
               	ldrsw	x2, [x0]
               	mov	x1, x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	str	w1, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x2, #0xa                // =10
               	bl	<addr>
               	mov	x20, x0
               	bl	<addr>
               	ldrsw	x2, [x0]
               	mov	x1, x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	str	w1, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x2, #0xa                // =10
               	bl	<addr>
               	mov	x20, x0
               	bl	<addr>
               	ldrsw	x2, [x0]
               	mov	x1, x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	str	w1, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x2, #0x24               // =36
               	bl	<addr>
               	mov	x20, x0
               	bl	<addr>
               	ldrsw	x2, [x0]
               	mov	x1, x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x21, x0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x22, x0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x4, x0
               	mov	x1, x20
               	mov	x3, x22
               	mov	x2, x21
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	bl	<addr>
               	str	wzr, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0x58
               	mov	x2, #0x25               // =37
               	bl	<addr>
               	mov	x20, x0
               	bl	<addr>
               	ldrsw	x2, [x0]
               	mov	x1, x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0x58
               	bl	<addr>
               	fmov	d1, d0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	fmov	d8, d0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	fmov	d1, d0
               	fmov	d0, d8
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	fcvt	d8, s0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	fcvt	d1, s0
               	fmov	d0, d8
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	ldr	x0, [sp, #0x40]
               	str	x0, [sp, #0x30]
               	ldr	x0, [sp, #0x48]
               	str	x0, [sp, #0x38]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x30
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	str	w1, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	fmov	d8, d0
               	bl	<addr>
               	ldrsw	x1, [x0]
               	fmov	d0, d8
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	str	w1, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	fmov	d8, d0
               	bl	<addr>
               	ldrsw	x1, [x0]
               	fmov	d0, d8
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	str	w1, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	fmov	d8, d0
               	bl	<addr>
               	ldrsw	x1, [x0]
               	fmov	d0, d8
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	fmov	d8, d0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	fmov	d9, d0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	fmov	d2, d0
               	fmov	d0, d8
               	fmov	d1, d9
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x400000           // =4194304
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	fmov	d8, d0
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	fmov	d0, d8
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0x58
               	bl	<addr>
               	ldr	x0, [sp, #0x58]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	sub	x1, x0, x1
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x60]
               	ldr	x22, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp], #0x70
               	ret
