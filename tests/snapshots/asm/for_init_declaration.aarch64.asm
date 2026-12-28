
for_init_declaration.aarch64:	file format elf64-littleaarch64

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
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	mov	x2, #0x1                // =1
               	movk	x2, #0x2, lsl #32
               	mov	x3, #0x4                // =4
               	str	x2, [x0]
               	add	x2, x0, #0xc
               	str	w3, [x0, #0x8]
               	cmp	x0, x2
               	b.hs	<addr>
               	ldrsw	x3, [x0]
               	add	x1, x1, x3
               	add	x0, x0, #0x4
               	cmp	x0, x2
               	b.lo	<addr>
               	cmp	w1, #0x7
               	b.eq	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	mov	x2, #0x1                // =1
               	movk	x2, #0x2, lsl #32
               	mov	x3, #0x4                // =4
               	str	x2, [x0]
               	add	x2, x0, #0xc
               	str	w3, [x0, #0x8]
               	cmp	x0, x2
               	b.hs	<addr>
               	ldrsw	x3, [x0]
               	add	x1, x1, x3
               	add	x0, x0, #0x4
               	cmp	x0, x2
               	b.lo	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp], #0x10
               	ret
