
rounding_to_an_integral_value_quiets_a_signaling_nan.aarch64:	file format elf64-littleaarch64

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

<u2f>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x0, #0x567              // =1383
               	movk	x0, #0x7f80, lsl #16
               	str	w0, [sp, #0x8]
               	ldr	s0, [sp, #0x8]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<f2u>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	s0, [sp, #0x8]
               	ldr	w0, [sp, #0x8]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	str	x20, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	adrp	x16, <page>
               	ldr	d0, [x16]
               	str	d0, [sp, #0x10]
               	mov	x0, #0x567              // =1383
               	movk	x0, #0x7f80, lsl #16
               	bl	<addr>
               	str	s0, [sp, #0x18]
               	mov	x0, #0x567              // =1383
               	movk	x0, #0xfff8, lsl #48
               	ldr	d0, [sp, #0x10]
               	frintm	d0, d0
               	fmov	x1, d0
               	cmp	x1, x0
               	b.ne	<addr>
               	ldr	s0, [sp, #0x18]
               	frintm	s0, s0
               	bl	<addr>
               	mov	x1, #0x567              // =1383
               	movk	x1, #0x7fc0, lsl #16
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x20, #0x1               // =1
               	ldr	d0, [sp, #0x10]
               	frintp	d0, d0
               	fmov	x0, d0
               	mov	x1, #0x567              // =1383
               	movk	x1, #0xfff8, lsl #48
               	cmp	x0, x1
               	b.ne	<addr>
               	ldr	s0, [sp, #0x18]
               	frintp	s0, s0
               	bl	<addr>
               	mov	x1, #0x567              // =1383
               	movk	x1, #0x7fc0, lsl #16
               	cmp	w0, w1
               	b.eq	<addr>
               	orr	x20, x20, #0x2
               	ldr	d0, [sp, #0x10]
               	frintz	d0, d0
               	fmov	x0, d0
               	mov	x1, #0x567              // =1383
               	movk	x1, #0xfff8, lsl #48
               	cmp	x0, x1
               	b.ne	<addr>
               	ldr	s0, [sp, #0x18]
               	frintz	s0, s0
               	bl	<addr>
               	mov	x1, #0x567              // =1383
               	movk	x1, #0x7fc0, lsl #16
               	cmp	w0, w1
               	b.eq	<addr>
               	orr	x20, x20, #0x4
               	mov	x0, x20
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret
               	mov	x20, #0x0               // =0
               	b	<addr>
