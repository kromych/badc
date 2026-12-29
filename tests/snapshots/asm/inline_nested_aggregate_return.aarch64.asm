
inline_nested_aggregate_return.aarch64:	file format elf64-littleaarch64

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

<make_pair>:
               	add	x1, x0, x0, lsl #1
               	add	x1, x1, #0x1
               	adrp	x2, <page>
               	ldrsw	x3, [x2, #0x20]
               	add	x3, x3, #0x1
               	str	w3, [x2, #0x20]
               	ret

<main>:
               	str	x20, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	mov	x0, #0x4                // =4
               	bl	<addr>
               	adrp	x2, <page>
               	ldrsw	x3, [x2, #0x20]
               	add	x3, x3, #0x1
               	str	w3, [x2, #0x20]
               	add	x0, x0, x1
               	add	x0, x0, #0x4
               	add	x0, x0, #0x5
               	add	x0, x0, #0x6
               	add	x0, x0, #0x7
               	add	x0, x0, #0x8
               	add	x0, x0, #0x9
               	cmp	x0, #0x38
               	mov	x16, #0x1               // =1
               	csel	x20, x16, xzr, ne
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	adrp	x2, <page>
               	ldrsw	x3, [x2, #0x20]
               	add	x3, x3, #0x1
               	str	w3, [x2, #0x20]
               	add	x0, x0, x1
               	add	x0, x0, #0x1
               	add	x0, x0, #0x2
               	add	x0, x0, #0x3
               	add	x0, x0, #0x4
               	add	x0, x0, #0x5
               	orr	x1, x20, #0x2
               	cmp	x0, #0x10
               	csel	x20, x1, x20, ne
               	mov	x0, #0x4                // =4
               	bl	<addr>
               	add	x2, x0, #0x5
               	adrp	x0, <page>
               	ldrsw	x3, [x0, #0x20]
               	add	x3, x3, #0x1
               	str	w3, [x0, #0x20]
               	add	x0, x1, x2
               	orr	x1, x20, #0x4
               	cmp	x0, #0x16
               	csel	x20, x1, x20, ne
               	mov	x0, #0x5                // =5
               	bl	<addr>
               	add	x2, x0, #0x5
               	adrp	x0, <page>
               	ldrsw	x3, [x0, #0x20]
               	add	x3, x3, #0x1
               	str	w3, [x0, #0x20]
               	add	x0, x1, x2
               	orr	x1, x20, #0x8
               	cmp	x0, #0x1a
               	csel	x20, x1, x20, ne
               	mov	x0, #0x5                // =5
               	bl	<addr>
               	add	x0, x1, x0, lsl #1
               	orr	x1, x20, #0x10
               	cmp	x0, #0x1a
               	csel	x0, x1, x20, ne
               	adrp	x1, <page>
               	ldrsw	x2, [x1, #0x20]
               	add	x2, x2, #0x1
               	str	w2, [x1, #0x20]
               	orr	x1, x0, #0x80
               	cmp	w2, #0xa
               	csel	x0, x1, x0, ne
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
