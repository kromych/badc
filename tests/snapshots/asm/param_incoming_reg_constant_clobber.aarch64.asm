
param_incoming_reg_constant_clobber.aarch64:	file format elf64-littleaarch64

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

<func_1>:
               	adrp	x1, <page>
               	adrp	x2, <page>
               	ldrsw	x0, [x1, #0x40]
               	cmp	w0, #0x5
               	b.gt	<addr>
               	ldrsw	x0, [x2, #0x44]
               	cbnz	x0, <addr>
               	ldrsw	x0, [x1, #0x40]
               	add	x0, x0, #0x1
               	str	w0, [x1, #0x40]
               	ldrsw	x0, [x1, #0x40]
               	cmp	w0, #0x5
               	b.le	<addr>
               	mov	x0, #0x0                // =0
               	ret

<func_17>:
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ret

<main>:
               	adrp	x1, <page>
               	adrp	x2, <page>
               	ldrsw	x0, [x1, #0x40]
               	cmp	w0, #0x5
               	b.gt	<addr>
               	ldrsw	x0, [x2, #0x44]
               	cbnz	x0, <addr>
               	ldrsw	x0, [x1, #0x40]
               	add	x0, x0, #0x1
               	str	w0, [x1, #0x40]
               	ldrsw	x0, [x1, #0x40]
               	cmp	w0, #0x5
               	b.le	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x48]
               	cbnz	w0, <addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x40]
               	cmp	w0, #0x6
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	ret
               	mov	x0, #0x1                // =1
               	b	<addr>
