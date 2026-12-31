
aarch64_nan_operands_rank_signaling_and_addend_first.aarch64:	file format elf64-littleaarch64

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
               	str	x20, [sp, #-0x60]!
               	stp	x29, x30, [sp, #0x50]
               	add	x29, sp, #0x50
               	mov	x20, #0x0               // =0
               	adrp	x16, <page>
               	ldr	d0, [x16]
               	str	d0, [sp, #0x10]
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x8]
               	str	d0, [sp, #0x18]
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x10]
               	str	d0, [sp, #0x20]
               	fmov	d0, #1.00000000
               	str	d0, [sp, #0x28]
               	str	x20, [sp, #0x30]
               	mov	x16, #0x7ff0000000000000 // =9218868437227405312
               	fmov	d0, x16
               	str	d0, [sp, #0x38]
               	ldr	d0, [sp, #0x10]
               	ldr	d1, [sp, #0x18]
               	fadd	d0, d0, d1
               	fmov	x0, d0
               	mov	x17, #0x2               // =2
               	movk	x17, #0x7ff8, lsl #48
               	cmp	x0, x17
               	b.ne	<addr>
               	ldr	d0, [sp, #0x10]
               	ldr	d1, [sp, #0x18]
               	fmul	d0, d0, d1
               	fmov	x0, d0
               	mov	x17, #0x2               // =2
               	movk	x17, #0x7ff8, lsl #48
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x20, #0x1               // =1
               	ldr	d0, [sp, #0x10]
               	ldr	d1, [sp, #0x20]
               	fsub	d0, d0, d1
               	fmov	x0, d0
               	mov	x17, #0x1               // =1
               	movk	x17, #0x7ff8, lsl #48
               	cmp	x0, x17
               	b.ne	<addr>
               	ldr	d0, [sp, #0x20]
               	ldr	d1, [sp, #0x10]
               	fdiv	d0, d0, d1
               	fmov	x0, d0
               	mov	x17, #0x3               // =3
               	movk	x17, #0x7ff8, lsl #48
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x20, #0x1               // =1
               	mov	x0, #0x1                // =1
               	movk	x0, #0x7fc0, lsl #16
               	bl	<addr>
               	str	s0, [sp, #0x40]
               	mov	x0, #0x2                // =2
               	movk	x0, #0xff80, lsl #16
               	bl	<addr>
               	str	s0, [sp, #0x48]
               	ldr	s0, [sp, #0x40]
               	ldr	s1, [sp, #0x48]
               	fadd	s0, s0, s1
               	bl	<addr>
               	mov	x17, #0x2               // =2
               	movk	x17, #0xffc0, lsl #16
               	cmp	w0, w17
               	b.ne	<addr>
               	ldr	s0, [sp, #0x48]
               	ldr	s1, [sp, #0x40]
               	fmul	s0, s0, s1
               	bl	<addr>
               	mov	x17, #0x2               // =2
               	movk	x17, #0xffc0, lsl #16
               	cmp	w0, w17
               	b.eq	<addr>
               	orr	x20, x20, #0x2
               	ldr	d0, [sp, #0x10]
               	ldr	d1, [sp, #0x28]
               	ldr	d2, [sp, #0x20]
               	fmadd	d0, d0, d1, d2
               	fmov	x0, d0
               	mov	x17, #0x3               // =3
               	movk	x17, #0x7ff8, lsl #48
               	cmp	x0, x17
               	b.ne	<addr>
               	ldr	d0, [sp, #0x10]
               	ldr	d1, [sp, #0x18]
               	ldr	d2, [sp, #0x20]
               	fmadd	d0, d0, d1, d2
               	fmov	x0, d0
               	mov	x17, #0x2               // =2
               	movk	x17, #0x7ff8, lsl #48
               	cmp	x0, x17
               	b.eq	<addr>
               	orr	x20, x20, #0x4
               	ldr	d0, [sp, #0x28]
               	ldr	d1, [sp, #0x10]
               	ldr	d2, [sp, #0x18]
               	fmadd	d0, d0, d1, d2
               	fmov	x0, d0
               	mov	x17, #0x2               // =2
               	movk	x17, #0x7ff8, lsl #48
               	cmp	x0, x17
               	b.ne	<addr>
               	ldr	d0, [sp, #0x10]
               	ldr	d1, [sp, #0x20]
               	ldr	d2, [sp, #0x28]
               	fmadd	d0, d0, d1, d2
               	fmov	x0, d0
               	mov	x17, #0x1               // =1
               	movk	x17, #0x7ff8, lsl #48
               	cmp	x0, x17
               	b.eq	<addr>
               	orr	x20, x20, #0x4
               	ldr	d0, [sp, #0x38]
               	ldr	d1, [sp, #0x30]
               	ldr	d2, [sp, #0x20]
               	fmadd	d0, d0, d1, d2
               	fmov	x0, d0
               	mov	x17, #0x7ff8000000000000 // =9221120237041090560
               	cmp	x0, x17
               	b.ne	<addr>
               	ldr	d0, [sp, #0x30]
               	ldr	d1, [sp, #0x38]
               	ldr	d2, [sp, #0x10]
               	fmadd	d0, d0, d1, d2
               	fmov	x0, d0
               	mov	x17, #0x7ff8000000000000 // =9221120237041090560
               	cmp	x0, x17
               	b.eq	<addr>
               	orr	x20, x20, #0x8
               	mov	x0, x20
               	ldp	x29, x30, [sp, #0x50]
               	ldr	x20, [sp], #0x60
               	ret
