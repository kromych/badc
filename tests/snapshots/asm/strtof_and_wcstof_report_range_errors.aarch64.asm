
strtof_and_wcstof_report_range_errors.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x50
               	stp	xzr, xzr, [sp, #0x30]
               	stp	xzr, xzr, [sp, #0x40]
               	bl	<addr>
               	str	wzr, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0x40
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	s1, [x0, #0x10]
               	fcmp	s0, s1
               	b.ne	<addr>
               	ldr	x0, [sp, #0x40]
               	ldrb	w0, [x0]
               	cbnz	w0, <addr>
               	bl	<addr>
               	ldrsw	x0, [x0]
               	cmp	w0, #0x22
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	add	x0, x0, #0x1
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	bl	<addr>
               	str	wzr, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0x48
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	s1, [x0, #0x10]
               	fcmp	s0, s1
               	b.ne	<addr>
               	ldr	x0, [sp, #0x48]
               	ldr	w0, [x0]
               	cbnz	w0, <addr>
               	bl	<addr>
               	ldrsw	x0, [x0]
               	cmp	w0, #0x22
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	b	<addr>
               	stp	xzr, xzr, [sp, #0x40]
               	bl	<addr>
               	str	wzr, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0x40
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	s1, [x0, #0x28]
               	fcmp	s0, s1
               	b.ne	<addr>
               	ldr	x0, [sp, #0x40]
               	ldrb	w0, [x0]
               	cbnz	w0, <addr>
               	bl	<addr>
               	ldrsw	x0, [x0]
               	cmp	w0, #0x22
               	cset	x0, eq
               	cmp	w0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	bl	<addr>
               	str	wzr, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0x48
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	s1, [x0, #0x28]
               	fcmp	s0, s1
               	b.ne	<addr>
               	ldr	x0, [sp, #0x48]
               	ldr	w0, [x0]
               	cbnz	w0, <addr>
               	bl	<addr>
               	ldrsw	x0, [x0]
               	cmp	w0, #0x22
               	cset	x0, eq
               	cmp	w0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	stp	xzr, xzr, [sp, #0x40]
               	bl	<addr>
               	str	wzr, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0x40
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	s1, [x0, #0x40]
               	fcmp	s0, s1
               	b.ne	<addr>
               	ldr	x0, [sp, #0x40]
               	ldrb	w0, [x0]
               	cbnz	w0, <addr>
               	bl	<addr>
               	ldrsw	x0, [x0]
               	cmp	w0, #0x22
               	cset	x0, eq
               	cmp	w0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	b	<addr>
               	bl	<addr>
               	str	wzr, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0x48
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	s1, [x0, #0x40]
               	fcmp	s0, s1
               	b.ne	<addr>
               	ldr	x0, [sp, #0x48]
               	ldr	w0, [x0]
               	cbnz	w0, <addr>
               	bl	<addr>
               	ldrsw	x0, [x0]
               	cmp	w0, #0x22
               	cset	x0, eq
               	cmp	w0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	b	<addr>
               	stp	xzr, xzr, [sp, #0x40]
               	bl	<addr>
               	str	wzr, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0x40
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	s1, [x0, #0x58]
               	fcmp	s0, s1
               	b.ne	<addr>
               	ldr	x0, [sp, #0x40]
               	ldrb	w0, [x0]
               	cbnz	w0, <addr>
               	bl	<addr>
               	ldrsw	x0, [x0]
               	cmp	w0, #0x22
               	cset	x0, eq
               	cmp	w0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	b	<addr>
               	bl	<addr>
               	str	wzr, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0x48
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	s1, [x0, #0x58]
               	fcmp	s0, s1
               	b.ne	<addr>
               	ldr	x0, [sp, #0x48]
               	ldr	w0, [x0]
               	cbnz	w0, <addr>
               	bl	<addr>
               	ldrsw	x0, [x0]
               	cmp	w0, #0x22
               	cset	x0, eq
               	cmp	w0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	b	<addr>
               	stp	xzr, xzr, [sp, #0x40]
               	bl	<addr>
               	str	wzr, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0x40
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	s1, [x0, #0x70]
               	fcmp	s0, s1
               	b.ne	<addr>
               	ldr	x0, [sp, #0x40]
               	ldrb	w0, [x0]
               	cbnz	w0, <addr>
               	bl	<addr>
               	ldrsw	x0, [x0]
               	cmp	w0, #0x22
               	b.ne	<addr>
               	mov	x0, #0x4                // =4
               	b	<addr>
               	bl	<addr>
               	str	wzr, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0x48
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	s1, [x0, #0x70]
               	fcmp	s0, s1
               	b.ne	<addr>
               	ldr	x0, [sp, #0x48]
               	ldr	w0, [x0]
               	cbnz	w0, <addr>
               	bl	<addr>
               	ldrsw	x0, [x0]
               	cmp	w0, #0x22
               	b.ne	<addr>
               	mov	x0, #0x4                // =4
               	b	<addr>
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	str	w1, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	str	d0, [sp, #0x28]
               	bl	<addr>
               	ldr	d0, [sp, #0x28]
               	ldrsw	x0, [x0]
               	cmp	w0, #0x22
               	b.ne	<addr>
               	movi	d1, #0000000000000000
               	fcmpe	s0, s1
               	b.le	<addr>
               	mov	x16, #0x800000          // =8388608
               	fmov	s1, w16
               	fcmpe	s0, s1
               	b.mi	<addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0x30
               	bl	<addr>
               	str	q0, [sp]
               	mov	x7, sp
               	add	x0, sp, #0x10
               	mov	x1, #0x800000000000     // =140737488355328
               	movk	x1, #0x3ffd, lsl #48
               	stp	xzr, x1, [sp, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	ldr	x0, [sp, #0x30]
               	ldrb	w0, [x0]
               	cmp	w0, #0x7a
               	b.eq	<addr>
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0x38
               	bl	<addr>
               	str	q0, [sp]
               	mov	x7, sp
               	add	x0, sp, #0x10
               	mov	x1, #0x400000000000     // =70368744177664
               	movk	x1, #0xc000, lsl #48
               	stp	xzr, x1, [sp, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	ldr	x0, [sp, #0x38]
               	ldr	w0, [x0]
               	cbz	x0, <addr>
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x4                // =4
               	b	<addr>
               	mov	x0, #0x4                // =4
               	b	<addr>
               	mov	x0, #0x3                // =3
               	b	<addr>
               	mov	x0, #0x3                // =3
               	b	<addr>
               	mov	x0, #0x2                // =2
               	b	<addr>
               	mov	x0, #0x2                // =2
               	b	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x0, #0x0                // =0
               	b	<addr>
               	mov	x0, #0x0                // =0
               	b	<addr>
