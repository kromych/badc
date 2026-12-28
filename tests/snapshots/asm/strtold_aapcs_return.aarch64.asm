
strtold_aapcs_return.aarch64:	file format elf64-littleaarch64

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
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	ldr	x0, [sp, #0x20]
               	str	x0, [sp]
               	ldr	x0, [sp, #0x28]
               	str	x0, [sp, #0x8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	ldr	x0, [sp, #0x20]
               	str	x0, [sp, #0x10]
               	ldr	x0, [sp, #0x28]
               	str	x0, [sp, #0x18]
               	mov	x7, sp
               	ldr	q0, [x7]
               	bl	<addr>
               	mov	x16, #0x41f0000000000000 // =4751297606875873280
               	fmov	d1, x16
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x10
               	ldr	q0, [x7]
               	bl	<addr>
               	mov	x16, #0x43f0000000000000 // =4895412794951729152
               	fmov	d1, x16
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	add	x7, sp, #0x10
               	ldr	x0, [sp, #0x20]
               	str	x0, [sp, #0x10]
               	ldr	x0, [sp, #0x28]
               	str	x0, [sp, #0x18]
               	ldr	q0, [x7]
               	bl	<addr>
               	mov	x16, #-0x3f70000000000000 // =-4571153621781053440
               	fmov	d1, x16
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x7, sp
               	ldr	q0, [x7]
               	bl	<addr>
               	add	x0, sp, #0x30
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	cmp	w0, #0x0
               	b.gt	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x30]
               	cmp	w0, #0x34
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
