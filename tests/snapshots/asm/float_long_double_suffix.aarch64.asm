
float_long_double_suffix.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1

<main>:
               	str	d8, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	add	x7, sp, #0x10
               	mov	x0, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x0, [sp, #0x10]
               	ldr	q0, [x7]
               	bl	<addr>
               	fmov	d8, d0
               	add	x7, sp, #0x10
               	mov	x0, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x0, [sp, #0x10]
               	ldr	q0, [x7]
               	bl	<addr>
               	fmov	d1, #1.00000000
               	fcmp	d1, d8
               	b.eq	<addr>
               	mov	x0, #0xc                // =12
               	ldp	x29, x30, [sp, #0x20]
               	ldr	d8, [sp], #0x30
               	ret
               	fmov	d1, #1.00000000
               	fcmp	d1, d0
               	b.eq	<addr>
               	mov	x0, #0xd                // =13
               	ldp	x29, x30, [sp, #0x20]
               	ldr	d8, [sp], #0x30
               	ret
               	add	x7, sp, #0x10
               	mov	x0, #0xeb000000         // =3942645760
               	movk	x0, #0xbf08, lsl #32
               	movk	x0, #0x4020, lsl #48
               	stp	xzr, x0, [sp, #0x10]
               	ldr	q0, [x7]
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	d1, [x16]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0xf                // =15
               	ldp	x29, x30, [sp, #0x20]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x20]
               	ldr	d8, [sp], #0x30
               	ret
