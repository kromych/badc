
sysv_x87_unions.aarch64:	file format elf64-littleaarch64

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

<make_u2>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x0, sp
               	mov	x1, #0x400000000000     // =70368744177664
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp]
               	mov	x16, x0
               	ldr	q0, [x16]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<make_u1>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x0, sp
               	mov	x1, #0xc00000000000     // =211106232532992
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp]
               	mov	x16, x0
               	ldr	q0, [x16]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<make_s1>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x0, sp
               	mov	x1, #0x200000000000     // =35184372088832
               	movk	x1, #0x4001, lsl #48
               	stp	xzr, x1, [sp]
               	mov	x16, x0
               	ldr	q0, [x16]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<take_u2>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	str	q0, [sp]
               	mov	x7, sp
               	add	x0, sp, #0x10
               	mov	x1, #0x400000000000     // =70368744177664
               	movk	x1, #0x4002, lsl #48
               	stp	xzr, x1, [sp, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	mov	x0, #0x3                // =3
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	add	x7, sp, #0x10
               	add	x0, sp, #0x20
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x0, sp, #0x30
               	mov	x16, x0
               	ldr	q0, [x16]
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret

<take_s1>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x50
               	str	q0, [sp]
               	mov	x0, #0x2bc              // =700
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	mov	x7, sp
               	add	x0, sp, #0x20
               	mov	x1, #0x400000000000     // =70368744177664
               	movk	x1, #0x4002, lsl #48
               	stp	xzr, x1, [sp, #0x20]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x7, sp, #0x30
               	add	x0, sp, #0x10
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	mov	x0, #0x3                // =3
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x7, sp, #0x30
               	add	x0, sp, #0x20
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x0, sp, #0x40
               	mov	x16, x0
               	ldr	q0, [x16]
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret

<swap_m1>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	str	x0, [sp]
               	str	x1, [sp, #0x8]
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	add	x7, sp, #0x20
               	mov	x0, sp
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	ldr	x0, [sp, #0x30]
               	str	x0, [sp, #0x10]
               	ldr	x0, [sp, #0x38]
               	str	x0, [sp, #0x18]
               	add	x0, sp, #0x10
               	mov	x16, x0
               	ldr	x1, [x16, #0x8]
               	ldr	x0, [x16]
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret

<via_u2>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	blr	x0
               	str	q0, [sp]
               	mov	x0, sp
               	mov	x16, x0
               	ldr	q0, [x16]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<via_s1>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	blr	x0
               	str	q0, [sp]
               	mov	x0, sp
               	mov	x16, x0
               	ldr	q0, [x16]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x50
               	mov	x0, #0x3fff800000000000 // =4611545280939032576
               	stp	xzr, x0, [sp]
               	mov	x0, #0x400000000000     // =70368744177664
               	movk	x0, #0x4000, lsl #48
               	stp	xzr, x0, [sp, #0x10]
               	mov	x1, #0x3ffe000000000000 // =4611123068473966592
               	stp	xzr, x1, [sp, #0x20]
               	add	x7, sp, #0x30
               	stp	xzr, x0, [sp, #0x30]
               	add	x1, sp, #0x40
               	stp	xzr, x0, [sp, #0x40]
               	ldr	q0, [x7]
               	ldr	q1, [x1]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x7, sp, #0x30
               	add	x0, sp, #0x40
               	mov	x1, #0x400000000000     // =70368744177664
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp, #0x40]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x7, sp, #0x30
               	add	x0, sp, #0x40
               	mov	x1, #0x200000000000     // =35184372088832
               	movk	x1, #0x4001, lsl #48
               	stp	xzr, x1, [sp, #0x40]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x7, sp, #0x30
               	add	x0, sp, #0x40
               	mov	x1, #0xc00000000000     // =211106232532992
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp, #0x40]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x7, sp
               	ldr	q0, [x7]
               	mov	x0, #0x3                // =3
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x7, sp, #0x30
               	add	x0, sp, #0x40
               	mov	x1, #0x200000000000     // =35184372088832
               	movk	x1, #0x4003, lsl #48
               	stp	xzr, x1, [sp, #0x40]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x10
               	ldr	q0, [x7]
               	mov	x0, #0x7                // =7
               	mov	x1, #0x3                // =3
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x7, sp, #0x30
               	add	x0, sp, #0x40
               	mov	x1, #0x6c0000000000     // =118747255799808
               	movk	x1, #0x4008, lsl #48
               	stp	xzr, x1, [sp, #0x40]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x20
               	mov	x2, #0x2                // =2
               	ldr	x1, [x0, #0x8]
               	ldr	x0, [x0]
               	bl	<addr>
               	str	x0, [sp, #0x30]
               	str	x1, [sp, #0x38]
               	add	x7, sp, #0x30
               	add	x0, sp, #0x40
               	mov	x1, #0x400000000000     // =70368744177664
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp, #0x40]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
