
attribute_section_placement.aarch64:	file format elf64-littleaarch64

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
               	ldrsw	x0, [x0, #0x10]
               	cbz	w0, <addr>
               	mov	x0, #0x1                // =1
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xc]
               	add	x0, x0, #0x7
               	sub	x0, x0, #0x2a
               	ret
		...

<boot>:
               	mov	x0, #0x7                // =7
               	ret
