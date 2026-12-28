
mul_add_wide_result.aarch64:	file format elf64-littleaarch64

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

<macc>:
               	add	x0, x0, x1
               	sxtw	x0, w0
               	madd	x0, x0, x2, x3
               	ret

<macc_sub>:
               	sxtw	x0, w0
               	msub	x0, x0, x1, x2
               	ret

<main>:
               	mov	x0, #0x2a               // =42
               	ret
