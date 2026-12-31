
fp_volatile_bank_across_calls.aarch64:	file format elf64-littleaarch64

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

<spread>:
               	fmov	d2, #1.00000000
               	fadd	d5, d0, d2
               	fmov	d2, #2.00000000
               	fadd	d6, d0, d2
               	fmov	d2, #3.00000000
               	fadd	d7, d0, d2
               	fmov	d3, #4.00000000
               	fadd	d19, d0, d3
               	fmov	d3, #5.00000000
               	fadd	d20, d1, d3
               	fmov	d4, #6.00000000
               	fadd	d21, d1, d4
               	fmov	d4, #7.00000000
               	fadd	d22, d1, d4
               	fmov	d23, #8.00000000
               	fadd	d23, d1, d23
               	fmul	d24, d0, d1
               	fsub	d25, d0, d1
               	fmul	d2, d0, d2
               	fmul	d3, d1, d3
               	fadd	d26, d0, d1
               	fsub	d27, d1, d0
               	fmul	d0, d0, d4
               	fmov	d4, #9.00000000
               	fmul	d1, d1, d4
               	fmul	d4, d7, d19
               	fmadd	d4, d5, d6, d4
               	fmadd	d4, d20, d21, d4
               	fmadd	d4, d22, d23, d4
               	fmadd	d4, d24, d25, d4
               	fmadd	d2, d2, d3, d4
               	fmadd	d2, d26, d27, d2
               	fmadd	d0, d0, d1, d2
               	ret

<across>:
               	stp	d8, d9, [sp, #-0x90]!
               	stp	d10, d11, [sp, #0x10]
               	stp	d12, d13, [sp, #0x20]
               	stp	d14, d15, [sp, #0x30]
               	stp	x29, x30, [sp, #0x80]
               	add	x29, sp, #0x80
               	fmov	d8, d0
               	fmov	d9, d1
               	fmov	d0, #2.00000000
               	fmul	d10, d8, d0
               	fmov	d1, #3.00000000
               	fmul	d11, d8, d1
               	fmov	d2, #5.00000000
               	fmul	d12, d8, d2
               	fmov	d3, #7.00000000
               	fmul	d13, d8, d3
               	fmul	d14, d9, d0
               	fmul	d15, d9, d1
               	fmul	d16, d9, d2
               	str	d16, [sp, #0x78]
               	fmul	d16, d9, d3
               	str	d16, [sp, #0x70]
               	fadd	d16, d8, d9
               	str	d16, [sp, #0x68]
               	fsub	d16, d8, d9
               	str	d16, [sp, #0x60]
               	fmul	d16, d8, d9
               	str	d16, [sp, #0x58]
               	fmov	d0, #11.00000000
               	fadd	d16, d8, d0
               	str	d16, [sp, #0x50]
               	fmov	d0, d8
               	fmov	d1, d9
               	bl	<addr>
               	str	d0, [sp, #0x48]
               	fmov	d0, d9
               	fmov	d1, d8
               	bl	<addr>
               	ldr	d16, [sp, #0x48]
               	fadd	d0, d16, d0
               	fadd	d0, d0, d10
               	fmov	d1, #2.00000000
               	fmadd	d0, d11, d1, d0
               	fmov	d1, #3.00000000
               	fmadd	d0, d12, d1, d0
               	fmov	d1, #4.00000000
               	fmadd	d0, d13, d1, d0
               	fmov	d1, #5.00000000
               	fmadd	d0, d14, d1, d0
               	fmov	d1, #6.00000000
               	fmadd	d0, d15, d1, d0
               	fmov	d1, #7.00000000
               	ldr	d16, [sp, #0x78]
               	fmadd	d0, d16, d1, d0
               	fmov	d1, #8.00000000
               	ldr	d16, [sp, #0x70]
               	fmadd	d0, d16, d1, d0
               	fmov	d1, #9.00000000
               	ldr	d16, [sp, #0x68]
               	fmadd	d0, d16, d1, d0
               	fmov	d1, #10.00000000
               	ldr	d16, [sp, #0x60]
               	fmadd	d0, d16, d1, d0
               	fmov	d1, #11.00000000
               	ldr	d16, [sp, #0x58]
               	fmadd	d0, d16, d1, d0
               	fmov	d1, #12.00000000
               	ldr	d16, [sp, #0x50]
               	fmadd	d0, d16, d1, d0
               	ldp	x29, x30, [sp, #0x80]
               	ldp	d14, d15, [sp, #0x30]
               	ldp	d12, d13, [sp, #0x20]
               	ldp	d10, d11, [sp, #0x10]
               	ldp	d8, d9, [sp], #0x90
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	fmov	d0, #3.00000000
               	fmov	d1, #5.00000000
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	d1, [x16]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x0                // =0
               	lsl	x0, x0, #1
               	add	x0, x0, #0x1
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #3.00000000
               	fmov	d1, #5.00000000
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x8]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x0                // =0
               	lsl	x0, x0, #1
               	add	x0, x0, #0x2
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #-4.00000000
               	fmov	d1, #9.00000000
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x10]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	fmov	d0, #-4.00000000
               	fmov	d1, #9.00000000
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x18]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x20]
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x28]
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x30]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	b	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x20]
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x28]
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x38]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	b	<addr>
               	movi	d0, #0000000000000000
               	fmov	d1, #1.00000000
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x40]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	b	<addr>
               	movi	d0, #0000000000000000
               	fmov	d1, #1.00000000
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x48]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	b	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp], #0x10
               	ret
