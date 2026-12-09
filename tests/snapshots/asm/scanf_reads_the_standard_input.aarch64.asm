
scanf_reads_the_standard_input.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1

<main>:
               	str	x20, [sp, #-0x50]!
               	stp	x29, x30, [sp, #0x40]
               	add	x29, sp, #0x40
               	str	wzr, [sp, #0x18]
               	str	wzr, [sp, #0x20]
               	str	xzr, [sp, #0x28]
               	add	x0, sp, #0x30
               	stp	xzr, xzr, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0x18
               	add	x2, sp, #0x20
               	bl	<addr>
               	mov	x20, x0
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x2, sp, #0x28
               	add	x3, sp, #0x30
               	bl	<addr>
               	mov	x4, x0
               	ldrsw	x2, [sp, #0x18]
               	ldrsw	x3, [sp, #0x20]
               	ldr	d0, [sp, #0x28]
               	mov	x1, x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x5, sp, #0x30
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0x18
               	bl	<addr>
               	mov	x1, x0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	bl	<addr>
               	mov	x20, x0
               	mov	x0, #0x6                // =6
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	mov	x1, x0
               	ldr	x2, [x20]
               	ldr	x3, [x20, #0x8]
               	ldrb	w4, [x20, #0x51]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x6                // =6
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	cmp	x0, #0x0
               	cset	x1, eq
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x40]
               	ldr	x20, [sp], #0x50
               	ret
