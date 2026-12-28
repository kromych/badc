
helpers_that_constructors_call.aarch64:	file format elf64-littleaarch64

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

<add>:
               	cmp	w0, #0xa
               	b.ne	<addr>
               	adrp	x1, <page>
               	ldrsw	x2, [x1, #0x44]
               	orr	x2, x2, #0x1
               	str	w2, [x1, #0x44]
               	adrp	x1, <page>
               	ldrsw	x2, [x1, #0x40]
               	add	x0, x2, x0
               	str	w0, [x1, #0x40]
               	ret

<first>:
               	mov	x0, #0xa                // =10
               	b	<addr>

<again>:
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x48]
               	add	x1, x1, #0x15
               	str	w1, [x0, #0x48]
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	mov	x0, #0x14               // =20
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x48]
               	add	x1, x1, #0xc8
               	add	x1, x1, #0x15
               	str	w1, [x0, #0x48]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x44]
               	cmp	w0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x40]
               	cmp	w0, #0x1e
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp], #0x10
               	ret
               	cmp	w1, #0xf2
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp], #0x10
               	ret
