
builtin_return_address_levels.aarch64:	file format elf64-littleaarch64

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

<f3>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	adrp	x0, <page>
               	ldr	x30, [x29, #0x8]
               	xpaclri
               	mov	x1, x30
               	str	x1, [x0, #0x30]
               	adrp	x0, <page>
               	ldr	x30, [x29, #0x8]
               	xpaclri
               	mov	x1, x30
               	str	x1, [x0, #0x38]
               	adrp	x0, <page>
               	add	x1, x29, #0x0
               	ldr	x1, [x1]
               	ldr	x30, [x1, #0x8]
               	xpaclri
               	mov	x1, x30
               	str	x1, [x0, #0x40]
               	adrp	x0, <page>
               	add	x1, x29, #0x0
               	ldr	x1, [x1]
               	ldr	x1, [x1]
               	ldr	x30, [x1, #0x8]
               	xpaclri
               	mov	x1, x30
               	str	x1, [x0, #0x48]
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp], #0x10
               	ret

<f2>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	adrp	x0, <page>
               	ldr	x30, [x29, #0x8]
               	xpaclri
               	mov	x1, x30
               	str	x1, [x0, #0x28]
               	adrp	x0, <page>
               	adr	x1, <addr>
               	str	x1, [x0, #0x70]
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	adrp	x1, <page>
               	str	w0, [x1, #0x80]
               	adrp	x0, <page>
               	adr	x1, <addr>
               	str	x1, [x0, #0x78]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x80]
               	add	x0, x0, #0x1
               	ldp	x29, x30, [sp], #0x10
               	ret

<f1>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	adrp	x0, <page>
               	ldr	x30, [x29, #0x8]
               	xpaclri
               	mov	x1, x30
               	str	x1, [x0, #0x20]
               	adrp	x0, <page>
               	adr	x1, <addr>
               	str	x1, [x0, #0x60]
               	bl	<addr>
               	adrp	x1, <page>
               	str	w0, [x1, #0x80]
               	adrp	x0, <page>
               	adr	x1, <addr>
               	str	x1, [x0, #0x68]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x80]
               	add	x0, x0, #0x1
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	adrp	x0, <page>
               	adr	x1, <addr>
               	str	x1, [x0, #0x50]
               	bl	<addr>
               	adrp	x1, <page>
               	str	w0, [x1, #0x80]
               	adrp	x1, <page>
               	adr	x2, <addr>
               	str	x2, [x1, #0x58]
               	cmp	w0, #0x3
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x3, <page>
               	ldr	x0, [x3, #0x38]
               	adrp	x2, <page>
               	ldr	x2, [x2, <lo12>]
               	cmp	x0, x2
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x2, <page>
               	ldr	x4, [x2, #0x40]
               	adrp	x5, <page>
               	ldr	x5, [x5, <lo12>]
               	cmp	x4, x5
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x4, <page>
               	ldr	x5, [x4, #0x48]
               	adrp	x6, <page>
               	ldr	x6, [x6, <lo12>]
               	cmp	x5, x6
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x5, <page>
               	ldr	x5, [x5, <lo12>]
               	adrp	x6, <page>
               	ldr	x6, [x6, <lo12>]
               	cmp	x5, x0
               	b.hs	<addr>
               	cmp	x0, x6
               	b.ls	<addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [x2, #0x40]
               	adrp	x5, <page>
               	ldr	x5, [x5, <lo12>]
               	adrp	x6, <page>
               	ldr	x6, [x6, <lo12>]
               	cmp	x5, x0
               	b.hs	<addr>
               	cmp	x0, x6
               	b.ls	<addr>
               	mov	x0, #0x6                // =6
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [x4, #0x48]
               	adrp	x5, <page>
               	ldr	x5, [x5, <lo12>]
               	ldr	x1, [x1, #0x58]
               	cmp	x5, x0
               	b.hs	<addr>
               	cmp	x0, x1
               	b.ls	<addr>
               	mov	x0, #0x7                // =7
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [x3, #0x38]
               	ldr	x1, [x2, #0x40]
               	cmp	x0, x1
               	b.eq	<addr>
               	ldr	x2, [x4, #0x48]
               	cmp	x1, x2
               	b.eq	<addr>
               	cmp	x0, x2
               	b.ne	<addr>
               	mov	x0, #0x8                // =8
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp], #0x10
               	ret
