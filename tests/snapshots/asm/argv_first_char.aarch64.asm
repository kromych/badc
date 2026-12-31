
argv_first_char.aarch64:	file format elf64-littleaarch64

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
               	cmp	w0, #0x2
               	b.ge	<addr>
               	mov	x0, #0x0                // =0
               	ret
               	ldr	x0, [x1, #0x8]
               	ldrb	w0, [x0]
               	ret
