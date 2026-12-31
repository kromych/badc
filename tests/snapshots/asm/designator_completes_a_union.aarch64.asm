
designator_completes_a_union.aarch64:	file format elf64-littleaarch64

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
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	d1, [x0]
               	fmov	d0, #2.50000000
               	fcmp	d1, d0
               	b.ne	<addr>
               	ldr	x0, [x0, #0x8]
               	cmp	x0, #0x4
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ret
               	ldrsw	x0, [x3]
               	cmp	w0, #0x1
               	b.ne	<addr>
               	ldrsw	x0, [x3, #0x4]
               	cmp	w0, #0x2
               	b.ne	<addr>
               	ldrsw	x0, [x3, #0x8]
               	cmp	w0, #0x3
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	b	<addr>
               	ldr	x0, [x1]
               	cmp	x0, #0x6
               	b.ne	<addr>
               	ldr	x0, [x1, #0x8]
               	cmp	x0, #0x7
               	b.ne	<addr>
               	ldrsw	x0, [x1, #0x10]
               	cmp	w0, #0x8
               	b.ne	<addr>
               	ldr	x0, [x1, #0x18]
               	cmp	x0, #0x9
               	b.ne	<addr>
               	ldrsw	x0, [x1, #0x20]
               	cmp	w0, #0xa
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	b	<addr>
               	adrp	x0, <page>
               	ldr	d1, [x0]
               	fcmp	d1, d0
               	b.ne	<addr>
               	adrp	x0, <page>
               	ldr	d1, [x0, #0x10]
               	fcmp	d1, d0
               	cset	x0, ne
               	add	x0, x0, x0, lsl #2
               	lsl	x0, x0, #2
               	ret
               	mov	x0, #0xb                // =11
               	ret
