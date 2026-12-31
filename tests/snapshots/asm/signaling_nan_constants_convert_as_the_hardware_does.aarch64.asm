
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
               	stp	d8, d9, [sp, #-0x60]!
               	stp	x29, x30, [sp, #0x50]
               	add	x29, sp, #0x50
               	mov	x16, #0x7ff4000000000000 // =9219994337134247936
               	fmov	d0, x16
               	str	d0, [sp, #0x30]
               	str	d0, [sp, #0x38]
               	adrp	x16, <page>
               	ldr	s0, [x16, #0x8]
               	str	s0, [sp, #0x40]
               	adrp	x16, <page>
               	ldr	d0, [x16]
               	str	d0, [sp, #0x48]
               	mov	x0, #0x400000000000     // =70368744177664
               	movk	x0, #0x7fff, lsl #48
               	add	x7, sp, #0x10
               	stp	xzr, x0, [sp, #0x10]
               	ldr	d0, [sp, #0x30]
               	fcvt	s0, d0
               	str	s0, [sp, #0x20]
               	ldr	d0, [sp, #0x38]
               	fcvt	s0, d0
               	str	s0, [sp, #0x28]
               	ldr	s0, [sp, #0x40]
               	fcvt	d8, s0
               	ldr	q0, [x7]
               	bl	<addr>
               	fmov	d9, d0
               	ldr	d0, [sp, #0x48]
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	ldp	x1, x2, [sp, #0x10]
               	ldr	w0, [sp, #0x20]
               	mov	x17, #0x7fe00000        // =2145386496
               	cmp	w0, w17
               	b.ne	<addr>
               	ldr	w0, [sp, #0x28]
               	mov	x17, #0x7fe00000        // =2145386496
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x50]
               	ldp	d8, d9, [sp], #0x60
               	ret
               	fmov	x0, d8
               	mov	x17, #0xa0000000        // =2684354560
               	movk	x17, #0x7ff8, lsl #48
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0x50]
               	ldp	d8, d9, [sp], #0x60
               	ret
               	eor	x0, x1, #0x3000000000000000
               	eor	x1, x2, #0x7fff800000000000
               	orr	x0, x0, x1
               	cbz	x0, <addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp, #0x50]
               	ldp	d8, d9, [sp], #0x60
               	ret
               	fmov	x0, d9
               	mov	x17, #0x7ffc000000000000 // =9222246136947933184
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp, #0x50]
               	ldp	d8, d9, [sp], #0x60
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x50]
               	ldp	d8, d9, [sp], #0x60
               	ret
