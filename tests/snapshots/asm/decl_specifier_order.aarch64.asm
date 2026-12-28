
decl_specifier_order.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x30
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xc]
               	cmp	w0, #0x3
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x10]
               	adrp	x1, <page>
               	ldr	w1, [x1, #0x14]
               	add	x0, x0, x1
               	add	x0, x0, #0x2
               	cmp	w0, #0xc
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldr	w0, [x0, #0x18]
               	cmp	w0, #0x0
               	b.hi	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrb	w0, [x0, #0x28]
               	cmp	w0, #0x64
               	b.gt	<addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldr	w0, [x0, #0x2c]
               	cmp	w0, #0x4
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x30]
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x34]
               	add	x0, x0, x1
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldar	w1, [x1]
               	add	x0, x0, x1
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldar	w1, [x1]
               	add	x0, x0, x1
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldar	w1, [x1]
               	add	x0, x0, x1
               	cmp	w0, #0x14
               	b.eq	<addr>
               	mov	x0, #0x10               // =16
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldrsw	x0, [x0]
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x44]
               	add	x0, x0, x1
               	cmp	w0, #0x8
               	b.eq	<addr>
               	mov	x0, #0x11               // =17
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	str	w0, [sp, #0x18]
               	str	w0, [sp]
               	ldrsw	x0, [sp, #0x18]
               	add	x0, x0, #0x2
               	mov	x1, sp
               	ldar	w1, [x1]
               	add	x0, x0, x1
               	cmp	w0, #0x4
               	b.eq	<addr>
               	mov	x0, #0x14               // =20
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x4                // =4
               	str	w0, [sp, #0x8]
               	str	w0, [sp, #0x10]
               	str	w0, [sp, #0x20]
               	str	w0, [sp, #0x28]
               	ldrsw	x0, [sp, #0x8]
               	ldrsw	x1, [sp, #0x10]
               	add	x0, x0, x1
               	add	x1, sp, #0x20
               	ldar	w1, [x1]
               	add	x0, x0, x1
               	add	x1, sp, #0x28
               	ldar	w1, [x1]
               	add	x0, x0, x1
               	add	x0, x0, #0x4
               	cmp	w0, #0x14
               	b.eq	<addr>
               	mov	x0, #0x15               // =21
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
