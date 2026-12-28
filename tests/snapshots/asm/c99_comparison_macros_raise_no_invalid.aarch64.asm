
c99_comparison_macros_raise_no_invalid.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x40
               	mov	x16, #0x7ff8000000000000 // =9221120237041090560
               	fmov	d0, x16
               	str	d0, [sp, #0x8]
               	fmov	d0, #1.00000000
               	str	d0, [sp, #0x10]
               	fmov	d0, #2.00000000
               	str	d0, [sp, #0x18]
               	mov	x16, #0x7ff0000000000000 // =9218868437227405312
               	fmov	d0, x16
               	str	d0, [sp, #0x20]
               	fmov	s0, #1.00000000
               	str	s0, [sp, #0x28]
               	mov	x16, #0x4b800000        // =1266679808
               	fmov	s0, w16
               	str	s0, [sp, #0x30]
               	mov	x0, #0x1                // =1
               	movk	x0, #0x100, lsl #16
               	str	w0, [sp, #0x38]
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	ldr	d0, [sp, #0x8]
               	ldr	d1, [sp, #0x10]
               	fcmp	d0, d1
               	b.gt	<addr>
               	ldr	d0, [sp, #0x8]
               	ldr	d1, [sp, #0x10]
               	fcmp	d0, d1
               	b.ge	<addr>
               	ldr	d0, [sp, #0x8]
               	ldr	d1, [sp, #0x10]
               	fcmp	d0, d1
               	b.mi	<addr>
               	ldr	d0, [sp, #0x10]
               	ldr	d1, [sp, #0x8]
               	fcmp	d0, d1
               	b.ls	<addr>
               	ldr	d0, [sp, #0x8]
               	ldr	d1, [sp, #0x10]
               	fcmp	d0, d1
               	b.mi	<addr>
               	b.gt	<addr>
               	ldr	d0, [sp, #0x10]
               	ldr	d1, [sp, #0x8]
               	fcmp	d0, d1
               	b.vs	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	d0, [sp, #0x10]
               	ldr	d1, [sp, #0x8]
               	fcmp	d0, d1
               	b.gt	<addr>
               	ldr	d0, [sp, #0x8]
               	ldr	d1, [sp, #0x8]
               	fcmp	d0, d1
               	b.mi	<addr>
               	ldr	d0, [sp, #0x8]
               	ldr	d1, [sp, #0x8]
               	fcmp	d0, d1
               	b.mi	<addr>
               	b.gt	<addr>
               	ldr	d0, [sp, #0x8]
               	ldr	d1, [sp, #0x8]
               	fcmp	d0, d1
               	b.vs	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	d0, [sp, #0x18]
               	ldr	d1, [sp, #0x10]
               	fcmp	d0, d1
               	b.le	<addr>
               	ldr	d0, [sp, #0x10]
               	ldr	d1, [sp, #0x10]
               	fcmp	d0, d1
               	b.lt	<addr>
               	ldr	d0, [sp, #0x10]
               	ldr	d1, [sp, #0x18]
               	fcmp	d0, d1
               	b.pl	<addr>
               	ldr	d0, [sp, #0x18]
               	ldr	d1, [sp, #0x18]
               	fcmp	d0, d1
               	b.hi	<addr>
               	ldr	d0, [sp, #0x10]
               	ldr	d1, [sp, #0x18]
               	fcmp	d0, d1
               	b.eq	<addr>
               	b.vs	<addr>
               	ldr	d0, [sp, #0x10]
               	ldr	d1, [sp, #0x10]
               	fcmp	d0, d1
               	b.mi	<addr>
               	b.gt	<addr>
               	ldr	d0, [sp, #0x10]
               	ldr	d1, [sp, #0x18]
               	fcmp	d0, d1
               	b.vc	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #2.00000000
               	ldr	d1, [sp, #0x10]
               	fcmp	d0, d1
               	b.le	<addr>
               	ldr	s0, [sp, #0x28]
               	fcvt	d0, s0
               	ldr	d1, [sp, #0x18]
               	fcmp	d0, d1
               	b.pl	<addr>
               	ldr	s0, [sp, #0x28]
               	fcvt	d0, s0
               	ldr	d1, [sp, #0x10]
               	fcmp	d0, d1
               	b.eq	<addr>
               	b.vs	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x0, [sp, #0x38]
               	scvtf	s0, x0
               	ldr	s1, [sp, #0x30]
               	fcmp	s0, s1
               	b.mi	<addr>
               	b.gt	<addr>
               	ldrsw	x0, [sp, #0x38]
               	scvtf	s0, x0
               	ldr	s1, [sp, #0x30]
               	fcmp	s0, s1
               	b.ls	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	mov	x1, #0x4                // =4
               	str	w1, [x0, #0x20]
               	ldr	d0, [sp, #0x20]
               	ldr	d1, [sp, #0x10]
               	fcmp	d0, d1
               	b.le	<addr>
               	ldr	d0, [sp, #0x20]
               	ldr	d1, [sp, #0x20]
               	fneg	d1, d1
               	fcmp	d0, d1
               	b.vs	<addr>
               	ldr	d0, [sp, #0x20]
               	fneg	d0, d0
               	ldr	d1, [sp, #0x20]
               	fcmp	d0, d1
               	b.mi	<addr>
               	b.gt	<addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x0
               	mov	x16, #0x9               // =9
               	csel	x0, x16, xzr, ne
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
