
tgmath_selects_by_argument_type.aarch64:	file format elf64-littleaarch64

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
               	str	d8, [sp, #-0x50]!
               	stp	x29, x30, [sp, #0x40]
               	add	x29, sp, #0x40
               	fmov	s0, #2.00000000
               	str	wzr, [sp, #0x38]
               	bl	<addr>
               	fmov	d8, d0
               	fmov	d0, #2.00000000
               	bl	<addr>
               	fcvt	s0, d0
               	fcmp	s8, s0
               	b.ne	<addr>
               	add	x7, sp, #0x10
               	str	xzr, [sp, #0x10]
               	mov	x0, #-0x4000000000000000 // =-4611686018427387904
               	str	x0, [sp, #0x18]
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	add	x7, sp, #0x20
               	add	x0, sp, #0x10
               	mov	x1, #0x4000000000000000 // =4611686018427387904
               	stp	xzr, x1, [sp, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	fmov	d0, #2.00000000
               	fmov	d1, #3.00000000
               	bl	<addr>
               	fmov	d1, #8.00000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	ldp	x29, x30, [sp, #0x40]
               	ldr	d8, [sp], #0x50
               	ret
               	fmov	s0, #8.00000000
               	add	x0, sp, #0x38
               	bl	<addr>
               	fmov	s1, #0.50000000
               	fcmp	s0, s1
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x38]
               	cmp	w0, #0x4
               	b.ne	<addr>
               	fmov	s0, #0.50000000
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	fmov	s1, #2.00000000
               	fcmp	s0, s1
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	ldp	x29, x30, [sp, #0x40]
               	ldr	d8, [sp], #0x50
               	ret
               	fmov	s0, #2.50000000
               	bl	<addr>
               	cmp	x0, #0x3
               	b.ne	<addr>
               	fmov	d0, #8.00000000
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x3
               	b.ne	<addr>
               	adrp	x16, <page>
               	ldr	s0, [x16]
               	bl	<addr>
               	fmov	s1, #-1.00000000
               	fcmp	s0, s1
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	ldp	x29, x30, [sp, #0x40]
               	ldr	d8, [sp], #0x50
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x40]
               	ldr	d8, [sp], #0x50
               	ret
