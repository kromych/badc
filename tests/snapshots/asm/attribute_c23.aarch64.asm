
attribute_c23.aarch64:	file format elf64-littleaarch64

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

<classify>:
               	mov	x1, #0x0                // =0
               	cmp	w0, #0x2
               	b.lt	<addr>
               	cmp	w0, #0x2
               	b.eq	<addr>
               	mov	x0, #-0x1               // =-1
               	ret
               	add	x0, x1, #0x1
               	b	<addr>
               	cmp	w0, #0x1
               	b.ne	<addr>
               	mov	x1, #0xa                // =10
               	b	<addr>

<main>:
               	mov	x0, #0x0                // =0
               	ret

<die>:
               	b	<addr>
