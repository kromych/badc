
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
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x30
               	str	wzr, [sp, #0x28]
               	mov	x7, sp
               	str	xzr, [sp]
               	mov	x0, #-0x4000000000000000 // =-4611686018427387904
               	str	x0, [sp, #0x8]
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	add	x7, sp, #0x10
               	mov	x0, sp
               	mov	x1, #0x4000000000000000 // =4611686018427387904
               	stp	xzr, x1, [sp]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	fmov	s0, #8.00000000
               	add	x0, sp, #0x28
               	bl	<addr>
               	fmov	s1, #0.50000000
               	fcmp	s0, s1
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x28]
               	cmp	w0, #0x4
               	b.ne	<addr>
               	fmov	s0, #0.50000000
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	fmov	s1, #2.00000000
               	fcmp	s0, s1
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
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
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
