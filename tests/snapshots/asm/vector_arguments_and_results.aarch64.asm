
vector_arguments_and_results.aarch64:	file format elf64-littleaarch64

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

<add>:
               	add	v0.4s, v0.4s, v1.4s
               	ret

<fma4>:
               	fmul	v0.4s, v0.4s, v1.4s
               	fadd	v0.4s, v0.4s, v2.4s
               	ret

<neg>:
               	neg	v0.4h, v0.4h
               	ret

<swap>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	mov	x1, sp
               	str	q0, [sp]
               	str	q1, [sp, #0x10]
               	add	x0, sp, #0x20
               	str	q1, [x0]
               	add	x0, x0, #0x10
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	q0, [sp, #0x20]
               	ldr	q1, [sp, #0x30]
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret

<spin>:
               	stp	x20, x21, [sp, #-0x40]!
               	stp	x29, x30, [sp, #0x30]
               	add	x29, sp, #0x30
               	mov	x21, x0
               	str	q0, [sp, #0x10]
               	str	q1, [sp, #0x20]
               	mov	x20, #0x0               // =0
               	cmp	w20, w21
               	b.ge	<addr>
               	add	x7, sp, #0x10
               	add	x0, sp, #0x20
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	add	x20, x20, #0x1
               	cmp	w20, w21
               	b.lt	<addr>
               	ldr	q0, [sp, #0x10]
               	ldp	x29, x30, [sp, #0x30]
               	ldp	x20, x21, [sp], #0x40
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x50
               	mov	x7, sp
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x7]
               	add	x0, sp, #0x10
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	smov	x0, v0.s[0]
               	cmp	x0, #0xb
               	b.ne	<addr>
               	smov	x0, v0.s[1]
               	cmp	x0, #0x16
               	b.ne	<addr>
               	smov	x0, v0.s[2]
               	cmp	x0, #0x21
               	b.ne	<addr>
               	smov	x0, v0.s[3]
               	cmn	x0, #0x24
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x30
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x7]
               	mov	x0, sp
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x10
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	ldr	q2, [x1]
               	bl	<addr>
               	fmov	s1, s0
               	fmov	s2, #2.50000000
               	fcmp	s1, s2
               	b.ne	<addr>
               	mov	s0, v0.s[3]
               	fmov	s1, #8.50000000
               	fcmp	s0, s1
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x48
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x16, [x0]
               	str	x16, [x7]
               	ldr	d0, [x7]
               	bl	<addr>
               	smov	x0, v0.h[0]
               	cmn	x0, #0x1
               	b.ne	<addr>
               	smov	x0, v0.h[1]
               	cmp	x0, #0x2
               	b.ne	<addr>
               	smov	x0, v0.h[3]
               	cmp	x0, #0x4
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x10
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x7]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x7, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x7, #0x10]
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	str	q1, [sp, #0x20]
               	fmov	s2, #5.00000000
               	fcmp	s0, s2
               	b.ne	<addr>
               	mov	s0, v1.s[3]
               	fmov	s1, #4.00000000
               	fcmp	s0, s1
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x7, sp
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x7]
               	add	x0, sp, #0x10
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	mov	x0, #0x5                // =5
               	bl	<addr>
               	smov	x0, v0.s[0]
               	cmp	x0, #0x5
               	b.ne	<addr>
               	smov	x0, v0.s[3]
               	cmp	x0, #0x8
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
