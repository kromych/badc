
inline_multi_block_only_caller.aarch64:	file format elf64-littleaarch64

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

<run>:
               	mov	x2, #0x64               // =100
               	madd	x2, x0, x2, x1
               	add	x0, x0, x0
               	add	x0, x2, x0
               	add	x0, x0, x1
               	ret

<main>:
               	mov	x0, #0x2a               // =42
               	ret
