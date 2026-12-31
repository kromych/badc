
typeof_redeclaration_after_multidim_array.aarch64:	file format elf64-littleaarch64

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
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x0, #0x7                // =7
               	str	x0, [x1, #0x7f8]
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x6, #0x8                // =8
               	mov	x0, #0x9                // =9
               	str	x0, [x2, #0xf8]
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	mov	x0, #0x5                // =5
               	str	w0, [x3, #0x2c]
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x5, #0x6                // =6
               	str	w5, [x4, #0x10]
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	str	w6, [x7, #0x10]
               	ldr	x1, [x1, #0x7f8]
               	cmp	x1, #0x7
               	b.ne	<addr>
               	ldr	x1, [x2, #0xf8]
               	cmp	x1, #0x9
               	b.ne	<addr>
               	ldrsw	x1, [x3, #0x2c]
               	cmp	w1, #0x5
               	b.eq	<addr>
               	ret
               	ldrsw	x0, [x4, #0x10]
               	cmp	w0, #0x6
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	ret
               	mov	x0, x5
               	ret
