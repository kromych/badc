
signaling_nan_constants_convert_as_the_hardware_does.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x70
               	mov	x16, #0x7ff4000000000000 // =9219994337134247936
               	fmov	d0, x16
               	str	d0, [sp, #0x50]
               	str	d0, [sp, #0x58]
               	adrp	x16, <addr>
               	ldr	s0, [x16, #0x30]
               	str	s0, [sp, #0x60]
               	adrp	x16, <addr>
               	ldr	d0, [x16, #0x28]
               	str	d0, [sp, #0x68]
               	mov	x0, #0x400000000000     // =70368744177664
               	movk	x0, #0x7fff, lsl #48
               	mov	x7, sp
               	stp	xzr, x0, [sp]
               	ldr	d0, [sp, #0x50]
               	fcvt	s0, d0
               	str	s0, [sp, #0x10]
               	ldr	d0, [sp, #0x58]
               	fcvt	s0, d0
               	str	s0, [sp, #0x18]
               	ldr	s0, [sp, #0x60]
               	fcvt	d0, s0
               	str	d0, [sp, #0x20]
               	ldr	q0, [x7]
               	bl	<addr>
               	str	d0, [sp, #0x28]
               	ldr	d0, [sp, #0x68]
               	bl	<addr>
               	str	q0, [sp]
               	ldp	x0, x1, [sp]
               	add	x2, sp, #0x30
               	stp	xzr, xzr, [x2]
               	add	x2, sp, #0x40
               	stp	x0, x1, [sp, #0x30]
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	add	x0, sp, #0x10
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x0, sp, #0x18
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x20
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x8                // =8
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x30
               	add	x1, sp, #0x40
               	mov	x2, #0x10               // =16
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x28
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x8                // =8
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
