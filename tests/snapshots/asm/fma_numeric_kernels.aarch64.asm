
fma_numeric_kernels.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x90
               	fmov	d0, #1.00000000
               	fmov	d1, #2.00000000
               	fmov	d3, #3.00000000
               	fmov	d4, #4.00000000
               	fmov	d5, #5.00000000
               	fmadd	d2, d5, d1, d4
               	fmadd	d2, d2, d1, d3
               	fmadd	d2, d2, d1, d1
               	fmadd	d2, d2, d1, d0
               	adrp	x16, <page>
               	ldr	d6, [x16]
               	fsub	d2, d2, d6
               	mov	x1, #0x0                // =0
               	fmov	d17, x1
               	fcmpe	d2, d17
               	b.pl	<addr>
               	fneg	d2, d2
               	adrp	x16, <page>
               	ldr	d6, [x16, #0x8]
               	fcmpe	d2, d6
               	b.mi	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d17, x1
               	fmadd	d2, d5, d17, d4
               	fmov	d17, x1
               	fmadd	d2, d2, d17, d3
               	fmov	d17, x1
               	fmadd	d1, d2, d17, d1
               	fmov	d17, x1
               	fmadd	d1, d1, d17, d0
               	fsub	d1, d1, d0
               	fmov	d17, x1
               	fcmpe	d1, d17
               	b.pl	<addr>
               	fneg	d1, d1
               	fcmpe	d1, d6
               	b.mi	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x5, #0x18               // =24
               	mov	x6, sp
               	add	x7, sp, #0x48
               	mov	x0, x1
               	mul	x4, x0, x5
               	add	x2, x6, x4
               	add	x3, x0, x0, lsl #1
               	add	x8, x3, #0x1
               	scvtf	d1, x8
               	str	d1, [x2]
               	add	x4, x7, x4
               	cmp	w0, #0x0
               	fmov	d16, x1
               	fcsel	d1, d16, d0, ne
               	str	d1, [x4]
               	add	x8, x3, #0x2
               	scvtf	d1, x8
               	str	d1, [x2, #0x8]
               	cmp	w0, #0x1
               	fmov	d17, x1
               	fcsel	d1, d0, d17, eq
               	str	d1, [x4, #0x8]
               	add	x3, x3, #0x3
               	scvtf	d1, x3
               	str	d1, [x2, #0x10]
               	cmp	w0, #0x2
               	fmov	d17, x1
               	fcsel	d1, d0, d17, eq
               	str	d1, [x4, #0x10]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	mov	x1, #0x0                // =0
               	mov	x3, #0x18               // =24
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x8]
               	ldr	d2, [sp, #0x48]
               	ldr	d3, [sp, #0x60]
               	ldr	d4, [sp, #0x78]
               	ldr	d5, [sp, #0x50]
               	ldr	d6, [sp, #0x68]
               	ldr	d7, [sp, #0x80]
               	ldr	d19, [sp, #0x58]
               	ldr	d20, [sp, #0x70]
               	ldr	d21, [sp, #0x88]
               	mov	x4, sp
               	mov	x2, x1
               	madd	x0, x2, x3, x4
               	ldr	d0, [x0]
               	fmov	d18, x1
               	fmadd	d22, d0, d2, d18
               	ldr	d23, [x0, #0x8]
               	fmadd	d22, d23, d3, d22
               	ldr	d23, [x0, #0x10]
               	fmadd	d22, d23, d4, d22
               	fsub	d0, d22, d0
               	fmov	d17, x1
               	fcmpe	d0, d17
               	b.pl	<addr>
               	fneg	d0, d0
               	fcmpe	d0, d1
               	b.pl	<addr>
               	ldr	d0, [x0]
               	fmov	d18, x1
               	fmadd	d22, d0, d5, d18
               	ldr	d0, [x0, #0x8]
               	fmadd	d22, d0, d6, d22
               	ldr	d23, [x0, #0x10]
               	fmadd	d22, d23, d7, d22
               	fsub	d0, d22, d0
               	fmov	d17, x1
               	fcmpe	d0, d17
               	b.pl	<addr>
               	fneg	d0, d0
               	fcmpe	d0, d1
               	b.pl	<addr>
               	ldr	d0, [x0]
               	fmov	d18, x1
               	fmadd	d0, d0, d19, d18
               	ldr	d22, [x0, #0x8]
               	fmadd	d22, d22, d20, d0
               	ldr	d0, [x0, #0x10]
               	fmadd	d22, d0, d21, d22
               	fsub	d0, d22, d0
               	fmov	d17, x1
               	fcmpe	d0, d17
               	b.pl	<addr>
               	fneg	d0, d0
               	fcmpe	d0, d1
               	b.pl	<addr>
               	add	x2, x2, #0x1
               	cmp	w2, #0x3
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldp	d1, d0, [sp, #0x10]
               	fmov	d18, x0
               	fmadd	d1, d0, d1, d18
               	ldp	d2, d0, [sp, #0x20]
               	fmadd	d1, d2, d0, d1
               	ldr	d2, [sp, #0x40]
               	fmadd	d0, d0, d2, d1
               	mov	x16, #0x4058000000000000 // =4636455816377925632
               	fmov	d1, x16
               	fsub	d0, d0, d1
               	fmov	d17, x0
               	fcmpe	d0, d17
               	b.pl	<addr>
               	fneg	d0, d0
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x8]
               	fcmpe	d0, d1
               	b.mi	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
