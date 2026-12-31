
builtin_types_compatible_fn_typedef.aarch64:	file format elf64-littleaarch64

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

<probe>:
               	mov	x0, #0x3f               // =63
               	ret

<main>:
               	mov	x0, #0x0                // =0
               	ret
