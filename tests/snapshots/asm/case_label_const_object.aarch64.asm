
case_label_const_object.aarch64:	file format elf64-littleaarch64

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
               	mov	x0, #0x9                // =9
               	adrp	x1, <page>
               	str	w0, [x1, #0x20]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xc]
               	cmp	w0, #0x3e8
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	ret
               	mov	x0, #0xa                // =10
               	ret
