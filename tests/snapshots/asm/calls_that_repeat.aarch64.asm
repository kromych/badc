
calls_that_repeat.aarch64:	file format elf64-littleaarch64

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

<counted>:
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	add	x0, x1, #0x29
               	ret

<seen>:
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x20]
               	add	x0, x0, #0x29
               	ret

<real>:
               	fmov	d1, #1.00000000
               	fnmsub	d0, d0, d0, d1
               	fnmsub	d0, d0, d0, d1
               	fnmsub	d0, d0, d0, d1
               	fnmsub	d0, d0, d0, d1
               	ret

<twice>:
               	mov	x0, #0x6                // =6
               	adrp	x1, <page>
               	str	w0, [x1, #0x20]
               	mov	x0, #0x0                // =0
               	ret

<with_effects>:
               	stp	x20, x21, [sp, #-0x30]!
               	str	x22, [sp, #0x10]
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	mov	x20, x0
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	mov	x21, x0
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	mov	x22, x0
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	add	x1, x21, x21, lsl #1
               	add	x1, x20, x1
               	add	x2, x22, x22, lsl #2
               	add	x1, x1, x2
               	mov	x2, #0x7                // =7
               	madd	x0, x0, x2, x1
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x30
               	ret

<reals>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	mov	x0, #0x4                // =4
               	bl	<addr>
               	fmov	d1, #2.00000000
               	fmadd	d0, d0, d1, d0
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x0, #0x6                // =6
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	cmp	w1, #0x6
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	str	wzr, [x0, #0x20]
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	cmp	w0, #0x2ac
               	b.ne	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x20]
               	cmp	w0, #0x2
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #1.50000000
               	bl	<addr>
               	str	d0, [sp, #0x8]
               	fmov	d0, #1.50000000
               	mov	x0, #0x4                // =4
               	bl	<addr>
               	fmov	d1, #3.00000000
               	fmul	d0, d1, d0
               	ldr	d16, [sp, #0x8]
               	fcmp	d16, d0
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
