
data_reloc_one_past_end.aarch64:	file format elf64-littleaarch64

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
               	mov	x1, #0x0                // =0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x2, x0, #0x20
               	cmp	x0, x2
               	b.eq	<addr>
               	ldr	x3, [x0]
               	add	x1, x1, x3
               	add	x0, x0, #0x8
               	cmp	x0, x2
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, #0x18]
               	add	x0, x1, x0
               	ret
